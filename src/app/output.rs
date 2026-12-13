use crate::ui::AppTheme;
use crate::ui::presentation::{PresentationAction, PresentationContent, PresentationView};
use eframe::egui;

use super::PresentationApp;

impl PresentationApp {
    pub(super) fn restart_browser_server(&mut self) {
        self.web_control
            .set_auth(self.control_state.chat.service.clone());
        self.browser_server = None;
        self.control_state.settings_ui.server_running = false;
        self.control_state.settings_ui.discovery_url.clear();
        self.control_state.settings_ui.discovery_chat_url.clear();
        self.control_state.settings_ui.discovery_error.clear();
        let has_screens = self.control_state.settings.screens.iter().any(|s| s.enabled);
        if self.control_state.settings.server_enabled || has_screens || self.control_state.settings.chat_enabled {
            let chat = if self.control_state.settings.chat_enabled {
                self.control_state.chat.service.clone()
            } else {
                None
            };
            match crate::services::web::BrowserServer::start_with_control(
                &self.control_state.settings,
                chat,
                Some(self.web_control.clone()),
            ) {
                Ok(server) => {
                    self.control_state.chat.https_error = server.chat_https_error.clone();
                    self.control_state.settings_ui.discovery_url =
                        server.discovery_url.clone().unwrap_or_default();
                    self.control_state.settings_ui.discovery_chat_url =
                        server.discovery_chat_url.clone().unwrap_or_default();
                    self.control_state.settings_ui.discovery_error =
                        server.discovery_error.clone().unwrap_or_default();
                    self.browser_server = Some(server);
                    self.control_state.settings_ui.server_running = true;
                    self.control_state.settings_ui.server_status = self
                        .control_state
                        .settings
                        .language
                        .format(
                            "services-server-running-port",
                            &[("port", &self.control_state.settings.server_port.to_string())],
                        );
                }
                Err(error) => {
                    self.control_state.chat.error = error.clone();
                    self.control_state.settings_ui.server_status = error;
                }
            }
        } else {
            self.control_state.settings_ui.server_status = self
                .control_state
                .settings
                .language
                .text("services-server-disabled")
                .into();
        }
    }

    /// Moves the live presentation viewport to the newly selected monitor.
    pub(super) fn move_presentation_to_monitor(&mut self, ctx: &egui::Context, new_index: usize) {
        self.selected_monitor_index = new_index;
        self.update_presentation_aspect_ratio();

        // Each physical viewport is keyed by monitor identity and owns its
        // geometry. Changing the reference must not move another live output.
        ctx.request_repaint();
    }

    /// Pre-warms slide rendering and theme textures so transitions are instant.
    pub(super) fn prewarm(&mut self, ctx: &egui::Context) {
        if self.slide_deck.live_design.is_some() {
            return;
        }
        let live_theme = crate::services::media::live_theme(&self.control_state, &self.slide_deck);
        let prewarm_key = format!(
            "{}:{}:{}",
            self.slide_deck.live_title(),
            live_theme.id,
            self.is_presentation_open
        );
        if self.last_prewarmed_key == prewarm_key {
            return;
        }
        self.last_prewarmed_key = prewarm_key;
        if live_theme.bg_type == "image" && !live_theme.bg_image_path.is_empty() {
            crate::render::get_or_load_texture(ctx, &live_theme.bg_image_path);
        }
        let target_font_size = live_theme.font_size;
        crate::render::prewarm_slides_in_egui(
            ctx,
            &live_theme,
            self.slide_deck.live_slides(),
            target_font_size,
        );
    }

    /// Renders the physical presentation viewport when a presentation is live.
    pub(super) fn draw_presentation_viewport(&mut self, ctx: &egui::Context) {
        let settings = self.control_state.settings.clone();
        // Eingefroren: Ausgänge zeigen den gespeicherten Stand statt des aktuellen.
        let frozen = self.control_state.frozen_output.clone();
        let out_deck: &crate::core::slides::SlideDeck =
            frozen.as_ref().map(|f| &f.0).unwrap_or(&self.slide_deck);
        let live_theme = match &frozen {
            Some(f) => f.1.clone(),
            None => crate::services::media::live_theme(&self.control_state, &self.slide_deck),
        };
        let transparent = if let Some(service_bg) = &settings.service().wallpaper {
            matches!(service_bg, crate::core::preferences::PhysicalBackground::Transparent)
        } else {
            matches!(
                settings.physical_background,
                crate::core::preferences::PhysicalBackground::Transparent
            ) && settings
                .monitor_backgrounds
                .values()
                .all(|bg| matches!(bg, crate::core::preferences::PhysicalBackground::Transparent))
        };
        let active = self.is_presentation_open
            && settings.physical_output_enabled
            && (!transparent
                || self.physical_transition.visible()
                || crate::ui::presentation_assets::ready(
                    ctx,
                    &live_theme,
                    out_deck.live_design.as_ref(),
                    out_deck.live_overlay.as_ref(),
                    &self.control_state.themes,
                ));
        let duration = if settings.operator().reduce_motion {
            0
        } else {
            settings.physical_transition_ms
        };
        let opacity =
            self.physical_transition
                .update(active, ctx.input(|input| input.time), duration);
        if self.physical_transition.moving() {
            ctx.request_repaint();
        }
        if !settings.physical_output_enabled
            || !(active || opacity > 0.0 || settings.persistent_physical_output)
            || !settings.first_run_completed
            || self.control_state.show_setup_wizard
            || (settings.suspend_projection_while_configuring
                && (self.control_state.settings_ui.open
                    || self.control_state.show_library_projection_modal
                    || self.control_state.show_presentation_settings_modal))
        {
            return;
        }
        let targets: Vec<_> = self
            .monitors
            .iter()
            .filter(|m| settings.physical_monitor_enabled(&m.name))
            .cloned()
            .collect();

        let is_hidden = out_deck.is_content_hidden();
        let projected_text = out_deck.projected_text().to_owned();
        let clean_text = crate::core::slides::strip_comments(&projected_text).to_string();

        let design = out_deck.live_design.clone();
        let overlay = out_deck.live_overlay.clone();
        // Thuthi: Bibelfolien nie als Liedtext filtern (auch in gemischten Agenda-Blöcken).
        let is_song = out_deck.is_live_song() && !crate::core::slides::slide_is_bible(&projected_text);
        let live_title = out_deck.live_title().to_owned();
        let live_artist = out_deck.live_artist().to_owned();
        let live_index = out_deck.live_index();
        let wallpaper_designs = out_deck.designs.clone();
        let logo_path = if settings.logo_visible { settings.resolved_logo_path() } else { None };
        let next_slide_raw = out_deck.live_slides().get(live_index + 1).cloned();
        let next_playlist_title = self
            .neighbour_playlist_index(true)
            .and_then(|i| self.control_state.playlist.get(i))
            .map(|item| item.title.clone());
        for target_monitor in &targets {
            let monitor_bg = settings.wallpaper_for_monitor(&target_monitor.name);
            let wallpaper_design = match monitor_bg {
                crate::core::preferences::PhysicalBackground::Design { id } => wallpaper_designs
                    .iter()
                    .find(|d| d.id == *id)
                    .cloned(),
                _ => None,
            };
            let aspect = if settings.service().aspect_ratio > 0.0 {
                settings.service().aspect_ratio
            } else {
                target_monitor.resolution.0 as f32 / target_monitor.resolution.1.max(1) as f32
            };
            let mut nav_action = false;
            let chroma = settings.is_chroma_monitor(&target_monitor.name);
            let chroma_theme = chroma.then(|| crate::core::preferences::chroma_theme(&live_theme));
            // Thuthi: Ränder dieses Ausgangs – der Textkasten wird in den freien Bereich gelegt.
            let margins = settings.margins_for_monitor(&target_monitor.name);
            let margined_theme = (margins != [0.0; 4]).then(|| {
                let mut t = chroma_theme.clone().unwrap_or_else(|| live_theme.clone());
                let [top, right, bottom, left] = margins;
                let w = (1.0 - left - right).max(0.1);
                let h = (1.0 - top - bottom).max(0.1);
                t.box_x = left + t.box_x * w;
                t.box_y = top + t.box_y * h;
                t.box_w *= w;
                t.box_h *= h;
                t
            });
            let monitor_text = if is_song {
                crate::core::lyric_filter::apply(
                    &clean_text,
                    settings.lyric_filter_for_monitor(&target_monitor.name),
                )
            } else if settings.lyric_filter_for_monitor(&target_monitor.name)
                == crate::core::lyric_filter::LyricFilter::TamilOnly
            {
                // Thuthi: „Nur Tamil-Schrift“ gilt auch für Bibel und Texte (z. B. OBS).
                crate::core::lyric_filter::apply(&clean_text, crate::core::lyric_filter::LyricFilter::TamilOnly)
            } else {
                // Thuthi: Bibel zweisprachig auf allen Ausgängen (Saal, Stageview, Livestream).
                clean_text.to_string()
            };
            let stage_info = settings.is_stage_info_monitor(&target_monitor.name).then(|| {
                ctx.request_repaint_after(std::time::Duration::from_secs(1));
                crate::ui::presentation::StageInfo {
                    margins,
                    clock: chrono::Local::now().format("%H:%M").to_string(),
                    next_line: next_line_for_stage(
                        next_slide_raw.as_deref(),
                        is_song,
                        &settings,
                        &target_monitor.name,
                        next_playlist_title.as_deref(),
                    ),
                }
            });
            PresentationView::show(
                ctx,
                PresentationContent {
                    text: &monitor_text,
                    hidden: is_hidden
                        || settings.output_paused(
                            &crate::core::preferences::AppSettings::monitor_output_key(&target_monitor.name),
                        ),
                    theme: margined_theme
                        .as_ref()
                        .or(chroma_theme.as_ref())
                        .unwrap_or(&live_theme),
                    design: if chroma { None } else { design.as_ref() },
                    overlay: if chroma { None } else { overlay.as_ref() },
                    themes: &self.control_state.themes,
                    aspect,
                    active,
                    opacity,
                    wallpaper_design: if chroma { None } else { wallpaper_design.as_ref() },
                    title: &live_title,
                    artist: &live_artist,
                    slide_index: live_index,
                    is_song,
                    stage_info,
                    logo: logo_path.as_deref().filter(|_| {
                        !settings.output_paused(
                            &crate::core::preferences::AppSettings::monitor_output_key(&target_monitor.name),
                        )
                    }),
                },
                Some(target_monitor),
                &self.control_state.settings,
                !self.control_state.settings.operator().reduce_motion,
                &mut self.is_presentation_open,
                |action| match action {
                    PresentationAction::ToggleHide => {
                        self.slide_deck.toggle_hide_content();
                        true
                    }
                    PresentationAction::NextSlide => {
                        nav_action = true;
                        self.slide_deck.next_slide()
                    }
                    PresentationAction::PrevSlide => {
                        nav_action = true;
                        self.slide_deck.prev_slide();
                        true
                    }
                    PresentationAction::FirstSlide => {
                        nav_action = true;
                        self.slide_deck.first_slide();
                        true
                    }
                    PresentationAction::LastSlide => {
                        nav_action = true;
                        self.slide_deck.last_slide();
                        true
                    }
                    PresentationAction::Search => {
                        self.global_search.open = false;
                        self.global_search.toggle();
                        ctx.send_viewport_cmd_to(
                            egui::ViewportId::ROOT,
                            egui::ViewportCommand::Focus,
                        );
                        true
                    }
                },
            );
            if nav_action {
                crate::services::media::sync_live_media_playback(
                    &mut self.control_state,
                    &self.slide_deck,
                    self.is_presentation_open,
                );
            }
        }
    }

    /// Publishes the current state to the web viewer, if the server is running.
    pub(super) fn publish_browser(&mut self, ctx: &egui::Context) {
        if let Some(server) = &mut self.browser_server {
            server.refresh_discovery();
            self.control_state.settings_ui.discovery_url =
                server.discovery_url.clone().unwrap_or_default();
            self.control_state.settings_ui.discovery_chat_url =
                server.discovery_chat_url.clone().unwrap_or_default();
            self.control_state.settings_ui.discovery_error =
                server.discovery_error.clone().unwrap_or_default();
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        let Some(server) = &mut self.browser_server else {
            return;
        };
        let output_theme = if self.is_presentation_open {
            crate::services::media::live_theme(&self.control_state, &self.slide_deck)
        } else {
            self.control_state
                .themes
                .iter()
                .find(|t| t.id == self.control_state.settings.service().idle_theme_id)
                .unwrap_or(self.control_state.live_theme()).clone()
        };
        let mut output_settings = self.control_state.settings.clone();
        output_settings.service_mut().aspect_ratio = self.control_state.presentation_aspect_ratio;
        let frozen = self.control_state.frozen_output.clone();
        let (out_deck, output_theme) = match &frozen {
            Some(f) if self.is_presentation_open => (&f.0, f.1.clone()),
            _ => (&self.slide_deck, output_theme),
        };
        server.publish(
            &output_settings,
            out_deck,
            &output_theme,
            self.is_presentation_open,
            &self.control_state.themes,
        );
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }

    /// Floating bottom-center toast notification.
    pub(super) fn draw_toast(&mut self, ctx: &egui::Context, theme: &AppTheme) {
        let Some((message, since)) = self.control_state.toast.clone() else {
            return;
        };
        let elapsed = since.elapsed().as_secs_f32();
        if elapsed >= 3.5 {
            self.control_state.toast = None;
            return;
        }

        let fade_in = (elapsed / 0.18).clamp(0.0, 1.0);
        let fade_out = ((3.5 - elapsed) / 0.35).clamp(0.0, 1.0);
        let alpha = fade_in * fade_out;
        let y_anim = -28.0 + (1.0 - fade_in) * 10.0;

        let max_w = (ctx.content_rect().width() - 48.0).clamp(240.0, 560.0);
        let mut dismiss = false;

        egui::Area::new(egui::Id::unique("app_toast"))
            .order(egui::Order::Tooltip)
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, y_anim])
            .show(ctx, |ui| {
                ui.set_max_width(max_w);
                let bg = theme.bg_card.linear_multiply(alpha);
                let border = theme.border_default.linear_multiply(alpha);
                let text_col = theme.text_primary.linear_multiply(alpha);
                let accent_col = theme.accent.linear_multiply(alpha);
                let muted_col = theme.text_muted.linear_multiply(alpha);

                let frame_resp = egui::Frame::new()
                    .fill(bg)
                    .stroke(egui::Stroke::new(1.0, border))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(14, 9))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 4],
                        blur: 16,
                        spread: 0,
                        color: egui::Color32::from_black_alpha((35.0 * alpha) as u8),
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(8.0, 0.0);
                            ui.label(
                                egui::RichText::new(egui_phosphor::regular::INFO)
                                    .size(15.0)
                                    .color(accent_col),
                            );
                            let text = self.control_state.settings.language.message(&message);
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(text)
                                        .size(12.0)
                                        .color(text_col),
                                )
                                .wrap_mode(egui::TextWrapMode::Wrap),
                            );
                            let close_resp = ui.add(
                                egui::Label::new(
                                    egui::RichText::new(egui_phosphor::regular::X)
                                        .size(12.0)
                                        .color(muted_col),
                                )
                                .sense(egui::Sense::click()),
                            );
                            if close_resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                dismiss = true;
                            }
                        });
                    });

                if frame_resp.response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    dismiss = true;
                }
            });

        if dismiss {
            self.control_state.toast = None;
        }

        ctx.request_repaint_after(std::time::Duration::from_millis(30));
    }
}

/// Erste Zeile der nächsten Folie (gefiltert wie der Ausgang selbst). Am Liedende: das nächste
/// Lied im Ablaufplan.
pub(super) fn next_line_for_stage(
    next_slide: Option<&str>,
    is_song: bool,
    settings: &crate::core::preferences::AppSettings,
    monitor_name: &str,
    next_playlist_title: Option<&str>,
) -> Option<String> {
    let _ = (is_song, settings, monitor_name);
    if let Some(next) = next_slide {
        // Thuthi: erste Zeile in Tamil UND erste Zeile in Umschrift/Deutsch (zweizeilig).
        let clean = crate::core::slides::strip_comments(next).to_string();
        let lines: Vec<String> = clean
            .lines()
            .map(|l| l.trim().trim_start_matches('\u{200D}').trim())
            .filter(|l| {
                !l.is_empty()
                    && !l.starts_with('#')
                    && !l.starts_with("//")
                    && !crate::core::lyric_filter::is_spacer_line(l)
            })
            .map(|l| l.trim_start_matches('*').trim_end_matches('*').to_string())
            .collect();
        let tamil = lines.iter().find(|l| crate::core::lyric_filter::is_tamil_line(l));
        let latin = lines.iter().find(|l| !crate::core::lyric_filter::is_tamil_line(l));
        let out: Vec<&str> = [tamil, latin].into_iter().flatten().map(String::as_str).collect();
        if !out.is_empty() {
            return Some(out.join("\n"));
        }
    }
    next_playlist_title.map(|title| format!("Nächstes: {title}"))
}
