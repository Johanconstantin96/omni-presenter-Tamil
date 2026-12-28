use crate::core::layout::ContainerKind;
use crate::core::state::{PlayerMediaKind, SidebarPage};
use crate::services::monitor::{find_recommended_presentation_monitor, get_unique_monitors};
use crate::ui::AppTheme;
use eframe::egui;

use super::PresentationApp;

impl PresentationApp {
    /// Applies appearance/style, syncs monitors and returns the frame context
    /// together with whether a modal was open at the start of the frame.
    pub(super) fn begin_frame(
        &mut self,
        ui: &mut egui::Ui,
        frame: &mut eframe::Frame,
    ) -> (egui::Context, bool) {
        ui.style_mut().interaction.selectable_labels = false;

        let ctx = ui.ctx().clone();
        let mut ipc_paths = Vec::new();
        if let Some(rx) = &self.ipc_receiver {
            while let Ok(path) = rx.try_recv() {
                ipc_paths.push(path);
            }
        }
        for path in ipc_paths {
            self.process_incoming_import(&path);
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        // Thuthi: Gottesdienstbeginn für den Countdown aus den Einstellungen übernehmen.
        if let Some(minutes) = crate::core::preferences::parse_clock_time(&self.control_state.settings.service_start_time) {
            crate::core::design::SERVICE_START_MINUTES.store(minutes, std::sync::atomic::Ordering::Relaxed);
        }
        // Thuthi: echtes Feuerwerk-Video für den Silvester-Countdown (Datei mit „Feuerwerk“/„Firework“).
        if let Ok(mut slot) = crate::render::design::festive::FIREWORK_VIDEO.lock() {
            *slot = self
                .control_state
                .media_items
                .iter()
                .find(|m| {
                    let name = format!("{} {}", m.title, m.file_path).to_lowercase();
                    name.contains("feuerwerk") || name.contains("firework")
                })
                .map(|m| m.file_path.clone());
        }
        if let Ok(mut slot) = crate::render::design::festive::SILVESTER_BACKGROUND.lock() {
            *slot = self
                .control_state
                .media_items
                .iter()
                .find(|m| format!("{} {}", m.title, m.file_path).to_lowercase().contains("silvester"))
                .map(|m| m.file_path.clone());
        }
        // Thuthi: Logo pro Element (z. B. beim Intro aus, bei Liedern an).
        self.control_state.sync_logo_for_live(&self.slide_deck);
        // Thuthi: Design pro Element (Agenda-Eintrag), Standard Schwarz.
        self.control_state
            .sync_item_design(self.slide_deck.title(), self.slide_deck.raw_text(), self.slide_deck.is_bible());
        let pending = std::mem::take(&mut self.control_state.pending_file_imports);
        for path in pending {
            self.process_incoming_import(&path);
        }
        crate::ui::i18n::install(&ctx, self.control_state.settings.language);
        self.apply_appearance(&ctx);
        // Thuthi: immer dunkel.
        let dark = true;
        *ui.style_mut() = (*ctx.style_of(if dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        }))
        .clone();
        self.sync_monitors(frame);

        // When presentation starts, automatically ensure presentation dock is shown and track start time
        if self.is_presentation_open && !self.was_presentation_open {
            self.control_state.show_presentation_dock =
                self.control_state.settings.operator().show_dock;
            self.control_state.presentation_started_at = Some(std::time::Instant::now());
        } else if !self.is_presentation_open && self.was_presentation_open {
            self.control_state.presentation_started_at = None;
        }
        self.was_presentation_open = self.is_presentation_open;
        self.update_presentation_aspect_ratio();

        // If a video was projecting, but presentation was closed or another slide/item was projected,
        // synchronize the player state and stop video playback so it doesn't continue running in the background.
        if let Some(media) = &mut self.control_state.active_player_media {
            if media.kind == PlayerMediaKind::Video && media.is_projecting {
                let is_still_projecting = self.is_presentation_open
                    && self.slide_deck.live_media.as_ref().map(|m| &m.path) == Some(&media.path);
                if !is_still_projecting {
                    media.is_projecting = false;
                    if media.is_playing {
                        media.is_playing = false;
                        media.video_paused_at = Some(media.video_position());
                        crate::services::video::stop(&ctx, &media.path);
                    }
                    self.control_state.audio_player.pause();
                }
            }
        }

        let modal_was_open = self.control_state.settings_ui.open
            || self.control_state.media_conversion_prompt.is_some()
            || self.control_state.song_editor.open
            || self.control_state.theme_editor.open
            || self.control_state.strophe_editor.open
            || self.control_state.show_create_folder_modal
            || self.control_state.show_presentation_settings_modal
            || self.control_state.show_library_projection_modal
            || self.is_preview_modal_open
            || self.control_state.bible.show_import
            || self.control_state.bible.show_settings
            || self.control_state.chat.show_channels
            || self.control_state.chat.show_bible
            || self.control_state.chat.show_songs
            || self.control_state.chat.show_access
            || self.control_state.confirm_dialog.is_some();
        (ctx, modal_was_open)
    }

    pub(super) fn apply_appearance(&mut self, ctx: &egui::Context) {
        ctx.options_mut(|options| options.zoom_with_keyboard = false);
        let saved_operator = self.control_state.settings.operator().clone();

        // Theme and appearance mode are previewed from draft if settings modal is open;
        // scale and reduce_motion remain strictly from saved settings so adjusting the slider doesn't resize the UI live.
        let (resolved, dark) = if self.control_state.settings_ui.open {
            let draft = self
                .control_state
                .settings_ui
                .draft
                .as_ref()
                .unwrap_or(&self.control_state.settings);
            AppTheme::resolve(draft, ctx)
        } else {
            let (theme, dark) = AppTheme::resolve(&self.control_state.settings, ctx);
            self.control_state.settings.operator_mut().dark_mode = dark;
            (theme, dark)
        };

        ctx.send_viewport_cmd(egui::ViewportCommand::Title(
            self.control_state
                .settings
                .language
                .text("app-title")
                .into(),
        ));
        ctx.set_zoom_factor(saved_operator.scale as f32 / 100.0);
        let appearance = (dark, saved_operator.scale, saved_operator.reduce_motion);
        let theme_mode = if self.control_state.settings_ui.open {
            self.control_state
                .settings_ui
                .draft
                .as_ref()
                .map(|d| d.operator().theme_mode)
                .unwrap_or(saved_operator.theme_mode)
        } else {
            saved_operator.theme_mode
        };
        // Thuthi: immer dunkel, unabhängig von der Windows-Einstellung.
        let _ = (theme_mode, dark);
        ctx.set_theme(egui::ThemePreference::Dark);
        if self.applied_appearance == Some(appearance) && self.control_state.theme == resolved {
            return;
        }
        self.applied_appearance = Some(appearance);
        self.control_state.theme = resolved;
        let mut visuals = if dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        self.control_state.theme.apply_to_visuals(&mut visuals);
        let selected_theme = if dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        ctx.set_visuals(visuals);
        ctx.set_zoom_factor(saved_operator.scale as f32 / 100.0);
        ctx.style_mut_of(selected_theme, |style| {
            style.animation_time = if saved_operator.reduce_motion { 0.0 } else { 0.14 };
            style.interaction.selectable_labels = false;
            style.spacing.button_padding = egui::vec2(10.0, 6.0);
            style.spacing.item_spacing = egui::vec2(8.0, 7.0);
        });
    }

    pub(super) fn update_presentation_aspect_ratio(&mut self) {
        let configured = self.control_state.settings.service().aspect_ratio;
        if configured > 0.0 {
            self.control_state.presentation_aspect_ratio = configured;
            return;
        }
        let aspect = self
            .monitors
            .iter()
            .find(|m| m.winit_index == self.selected_monitor_index)
            .or_else(|| self.monitors.get(self.selected_monitor_index))
            .or_else(|| self.monitors.first())
            .map(|m| {
                if m.resolution.0 > 0 && m.resolution.1 > 0 {
                    m.resolution.0 as f32 / m.resolution.1 as f32
                } else {
                    16.0 / 9.0
                }
            })
            .unwrap_or(16.0 / 9.0);

        self.control_state.presentation_aspect_ratio = aspect;
    }

    pub(super) fn sync_monitors(&mut self, frame: &mut eframe::Frame) {
        // Querying display monitors via winit/X11 IPC is heavy and blocks the UI thread.
        // Only query on first startup or when the user opens the Settings modal.
        if !self.is_initialized
            || self.last_monitor_sync.elapsed().as_secs() >= 2
        {
            self.last_monitor_sync = std::time::Instant::now();
            if let Some(winit_window) = frame.winit_window() {
                let unique_monitors = get_unique_monitors(winit_window);

                self.monitors = unique_monitors;

                if !self.is_initialized && !self.monitors.is_empty() {
                    self.is_initialized = true;
                    let current_name = winit_window
                        .current_monitor()
                        .and_then(|m| m.name())
                        .or_else(|| {
                            crate::services::monitor::detect_primary_monitor_from_window(
                                winit_window,
                            )
                        })
                        .unwrap_or_default();

                    // Select opposite monitor by default for presentation
                    self.selected_monitor_index =
                        find_recommended_presentation_monitor(&self.monitors, &current_name);
                    if let Some(saved) = self
                        .monitors
                        .iter()
                        .find(|m| m.name == self.control_state.settings.monitor_name)
                    {
                        self.selected_monitor_index = saved.winit_index;
                    } else if let Some(selected) = self
                        .monitors
                        .iter()
                        .find(|m| m.winit_index == self.selected_monitor_index)
                    {
                        self.control_state.settings.monitor_name = selected.name.clone();
                    }

                    // On first run, ensure the operator's workspace monitor is not hijacked
                    // as a projection screen, preventing it from covering the configuration UI.
                    if !self.control_state.settings.first_run_completed
                        && self.control_state.settings.disabled_physical_monitors.is_empty()
                    {
                        if self.monitors.len() <= 1 {
                            if !current_name.is_empty() {
                                self.control_state.settings.disabled_physical_monitors.push(current_name.clone());
                            } else if let Some(first) = self.monitors.first() {
                                self.control_state.settings.disabled_physical_monitors.push(first.name.clone());
                            }
                        } else if !current_name.is_empty() {
                            self.control_state.settings.disabled_physical_monitors.push(current_name.clone());
                        }
                    }
                }
            }
            self.update_presentation_aspect_ratio();
        }
    }

    /// Far-left vertical icon navigation bar.
    pub(super) fn draw_left_sidebar(&mut self, ui: &mut egui::Ui, theme: &AppTheme) {
        let left_panel_response = egui::Panel::left("left_icon_sidebar")
            .exact_size(56.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(theme.bg_panel)
                    .stroke(egui::Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(4, 8)),
            )
            .show(ui, |ui| {
                crate::ui::render_icon_sidebar(ui, &mut self.control_state);
            });

        let left_rect = left_panel_response.response.rect;
        ui.painter().line_segment(
            [
                egui::pos2(left_rect.max.x, left_rect.min.y),
                egui::pos2(left_rect.max.x, left_rect.max.y),
            ],
            egui::Stroke::new(1.0, theme.border_default),
        );
    }

    /// Top shortcut bar hosting quick items and the workspace options cluster.
    pub(super) fn draw_top_bar(&mut self, ui: &mut egui::Ui, theme: &AppTheme) {
        let top_panel_response = egui::Panel::top("top_bar_panel")
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(theme.bg_panel)
                    .stroke(egui::Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(14, 8)),
            )
            .show(ui, |ui| {
                crate::ui::render_top_bar(
                    ui,
                    &mut self.control_state,
                    &mut self.slide_deck,
                    &mut self.is_presentation_open,
                );
            });

        let top_rect = top_panel_response.response.rect;
        ui.painter().line_segment(
            [
                egui::pos2(top_rect.min.x, top_rect.max.y),
                egui::pos2(top_rect.max.x, top_rect.max.y),
            ],
            egui::Stroke::new(1.0, theme.border_default),
        );
    }

    /// Bottom presentation dock, visible while a presentation is active.
    pub(super) fn draw_presentation_dock(&mut self, ui: &mut egui::Ui, theme: &AppTheme) {
        if self.control_state.active_sidebar_page == SidebarPage::Design {
            return;
        }
        if !(self.is_presentation_open && self.control_state.show_presentation_dock) {
            return;
        }
        let dock_h = self.control_state.dock_height.clamp(130.0, 420.0);
        let dock_response = egui::Panel::bottom("presentation_dock")
            .resizable(true)
            .show_separator_line(false)
            .default_size(dock_h)
            .min_size(130.0)
            .max_size(420.0)
            .frame(
                egui::Frame::new()
                    .fill(theme.bg_panel)
                    .stroke(egui::Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(10, 8)),
            )
            .show(ui, |ui| {
                self.control_state.detected_monitors = self
                    .monitors
                    .iter()
                    .map(|m| (m.name.clone(), m.display_name.clone()))
                    .collect();
                crate::ui::render_presentation_dock(
                    ui,
                    &mut self.control_state,
                    &mut self.slide_deck,
                    &mut self.is_presentation_open,
                    &mut self.is_preview_modal_open,
                );
            });

        let current_h = dock_response.response.rect.height();
        if current_h >= 130.0 && (current_h - self.control_state.dock_height).abs() > 0.5 {
            self.control_state.dock_height = current_h;
            self.control_state.capture_profiles();
        }

        let dock_rect = dock_response.response.rect;
        ui.painter().line_segment(
            [
                egui::pos2(dock_rect.min.x, dock_rect.min.y),
                egui::pos2(dock_rect.max.x, dock_rect.min.y),
            ],
            egui::Stroke::new(1.0, theme.border_default),
        );
    }

    /// Central workspace, switching between the chat page and the docking layout.
    pub(super) fn draw_workspace(&mut self, ui: &mut egui::Ui, theme: &AppTheme) {
        match self.control_state.active_sidebar_page {
            SidebarPage::Design => {
                egui::CentralPanel::default()
                    .frame(egui::Frame::new().fill(theme.bg_app).inner_margin(10))
                    .show(ui, |ui| {
                        self.design_editor.render(
                            ui,
                            &mut self.control_state,
                            &mut self.slide_deck,
                            &mut self.is_presentation_open,
                            &self.db,
                        )
                    });
            }
            SidebarPage::Chat => {
                let mut rendered_leaf_rects: Vec<(ContainerKind, egui::Rect)> = Vec::new();

                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::new()
                            .fill(theme.bg_app)
                            .inner_margin(egui::Margin::ZERO),
                    )
                    .show(ui, |ui| {
                        crate::ui::render_chat_page(
                            ui,
                            &mut self.control_state,
                            &mut self.slide_deck,
                            &mut self.is_presentation_open,
                            &mut rendered_leaf_rects,
                            Some(&self.db),
                        );
                    });
                self.handle_docking(ui, &rendered_leaf_rects);
            }
            SidebarPage::Home | SidebarPage::Bible => {
                let mut rendered_leaf_rects: Vec<(ContainerKind, egui::Rect)> = Vec::new();

                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::new()
                            .fill(theme.bg_app)
                            .inner_margin(egui::Margin::ZERO),
                    )
                    .show(ui, |ui| {
                        if self.control_state.active_sidebar_page == SidebarPage::Bible {
                            crate::ui::render_bible_page(
                                ui,
                                &mut self.control_state,
                                &mut self.slide_deck,
                                &mut self.is_presentation_open,
                                &mut rendered_leaf_rects,
                                Some(&self.db),
                            );
                        } else {
                            crate::ui::render_layout(
                                ui,
                                &mut self.control_state,
                                &mut self.slide_deck,
                                &mut self.is_presentation_open,
                                &mut rendered_leaf_rects,
                                Some(&self.db),
                            );
                        }
                    });

                // Drag & drop docking handler across all visible containers
                self.handle_docking(ui, &rendered_leaf_rects);
            }
        }
    }
}
