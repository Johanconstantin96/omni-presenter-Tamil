use crate::core::i18n::Language;
use crate::core::slides::SlideDeck;
use crate::core::state::ControlPanelState;
use crate::ui::theme::AppTheme;
use eframe::egui::{self, Color32, FontId, Margin, RichText, Stroke, StrokeKind, Vec2};
use egui_phosphor::regular::{
    IMAGE_SQUARE, BROADCAST, MONITOR, PENCIL_SIMPLE, PLUS, SNOWFLAKE,
    CHECK, EYE, EYE_SLASH, GEAR, MAGNIFYING_GLASS, PALETTE, PLAY, STAR,
    TELEVISION_SIMPLE, TRASH, X,
};

pub(crate) const BTN_H: f32 = 26.0;
const BTN_PAD: f32 = 10.0;
const BTN_GAP: f32 = 6.0;
const ICON_W: f32 = 15.0;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Tone {
    Neutral,
    Accent,
    Warning,
    Danger,
}

fn text_width(ui: &egui::Ui, text: &str, size: f32) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), FontId::proportional(size), Color32::WHITE)
        .size()
        .x
}

fn tone_colors(tokens: &AppTheme, tone: Tone) -> (Color32, Color32) {
    match tone {
        Tone::Neutral => (tokens.text_secondary, tokens.border_default),
        Tone::Accent => (tokens.accent, tokens.accent.linear_multiply(0.45)),
        Tone::Warning => (
            tokens.status_warning_fg,
            tokens.status_warning_fg.linear_multiply(0.45),
        ),
        Tone::Danger => (
            tokens.status_danger,
            tokens.status_danger.linear_multiply(0.4),
        ),
    }
}

/// A pill-shaped button matching the ones used across the rest of the interface.
pub(crate) fn dock_button(
    ui: &mut egui::Ui,
    tokens: &AppTheme,
    icon: Option<&str>,
    label: &str,
    tone: Tone,
    active: bool,
) -> egui::Response {
    let size = 12.0;
    let label_w = if label.is_empty() {
        0.0
    } else {
        text_width(ui, label, size)
    };
    let icon_w = if icon.is_some() { ICON_W } else { 0.0 };
    let gap = if icon.is_some() && !label.is_empty() {
        BTN_GAP
    } else {
        0.0
    };
    let width = BTN_PAD * 2.0 + icon_w + gap + label_w;

    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, BTN_H), egui::Sense::click());
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let hover = ui
        .ctx()
        .animate_bool(response.id.with("hover"), response.hovered());
    let (fg, border) = tone_colors(tokens, tone);
    let bg = if active {
        tokens.accent_soft
    } else {
        tokens.bg_pill.lerp_to_gamma(tokens.bg_pill_active, hover)
    };
    ui.painter().rect_filled(rect, tokens.radius_md, bg);
    ui.painter().rect_stroke(
        rect,
        tokens.radius_md,
        Stroke::new(1.0, if active { tokens.accent } else { border }),
        StrokeKind::Inside,
    );

    let fg = if active { tokens.accent } else { fg };
    let mut x = rect.min.x + BTN_PAD;
    if let Some(icon) = icon {
        ui.painter().text(
            egui::pos2(x + ICON_W * 0.5, rect.center().y),
            egui::Align2::CENTER_CENTER,
            icon,
            FontId::proportional(13.0),
            fg,
        );
        x += ICON_W + gap;
    }
    if !label.is_empty() {
        ui.painter().text(
            egui::pos2(x, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::proportional(size),
            fg,
        );
    }
    response
}

/// Segmented "Texto / Fundo" toggle controlling the slide-card preview rendering.
pub(crate) fn preview_mode_control(
    ui: &mut egui::Ui,
    tokens: &AppTheme,
    language: Language,
    with_bg: &mut bool,
) -> bool {
    let options = [
        (language.text("control-text-mode"), false),
        (language.text("control-background-mode"), true),
    ];
    let widths: Vec<f32> = options
        .iter()
        .map(|(label, _)| text_width(ui, label, 11.5) + 24.0)
        .collect();
    let total_w: f32 = widths.iter().sum();

    let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, BTN_H), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, tokens.radius_md, tokens.bg_pill);
    ui.painter().rect_stroke(
        rect,
        tokens.radius_md,
        Stroke::new(1.0, tokens.border_default),
        StrokeKind::Inside,
    );

    let mut changed = false;
    let mut x = rect.min.x;
    for (index, (label, value)) in options.iter().enumerate() {
        let seg_rect =
            egui::Rect::from_min_size(egui::pos2(x, rect.min.y), Vec2::new(widths[index], BTN_H));
        let response = ui.interact(
            seg_rect,
            ui.make_persistent_id(("dock_preview_mode", index)),
            egui::Sense::click(),
        );
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let selected = *with_bg == *value;
        if response.clicked() && !selected {
            *with_bg = *value;
            changed = true;
        }
        if selected {
            let inner = seg_rect.shrink(2.0);
            ui.painter()
                .rect_filled(inner, tokens.radius_sm, tokens.bg_panel);
            ui.painter().rect_stroke(
                inner,
                tokens.radius_sm,
                Stroke::new(1.0, tokens.accent),
                StrokeKind::Inside,
            );
        }
        ui.painter().text(
            seg_rect.center(),
            egui::Align2::CENTER_CENTER,
            *label,
            FontId::proportional(11.5),
            if selected {
                tokens.accent
            } else {
                tokens.text_secondary
            },
        );
        x += widths[index];
    }
    changed
}

#[allow(dead_code)]
pub(crate) fn live_theme_control(
    ui: &mut egui::Ui,
    tokens: &AppTheme,
    language: Language,
    state: &mut ControlPanelState,
    slide_deck: Option<&mut SlideDeck>,
) {
    let current_theme = state.live_theme();
    let current_id = current_theme.id.clone();
    let localized_name = current_theme.display_name(language);
    let label = format!("{}: {}", language.text("control-live-theme"), localized_name);

    let popup_id = ui.make_persistent_id("dock_live_theme_popup");
    let is_open = egui::Popup::is_id_open(ui.ctx(), popup_id);

    let response = dock_button(
        ui,
        tokens,
        Some(PALETTE),
        &label,
        if is_open { Tone::Accent } else { Tone::Neutral },
        is_open,
    )
    .on_hover_text(language.text("control-change-live-theme"));

    let mut selected_theme = None;
    let mut delete_theme: Option<usize> = None;
    let mut add_background = false;
    let mut edit_current = false;
    egui::Popup::menu(&response)
        .id(popup_id)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let popup_w = 276.0;
            ui.set_width(popup_w);
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);

            let search_id = popup_id.with("theme_search");
            let mut search = ui.data_mut(|d| d.get_temp::<String>(search_id).unwrap_or_default());
            ui.horizontal(|ui| {
                ui.label(RichText::new(MAGNIFYING_GLASS).size(12.0).color(tokens.text_muted));
                ui.add(
                    egui::TextEdit::singleline(&mut search)
                        .hint_text(language.text("design-search-theme"))
                        .desired_width(f32::INFINITY)
                        .margin(egui::vec2(6.0, 4.0)),
                );
                if !search.is_empty() && ui.small_button(X).clicked() {
                    search.clear();
                }
            });
            let search_query = search.trim().to_lowercase();
            ui.data_mut(|d| d.insert_temp(search_id, search));

            ui.add_space(2.0);

            let filtered_themes: Vec<(usize, &crate::core::models::PresentationTheme)> = state
                .themes
                .iter()
                .enumerate()
                .filter(|(_, theme)| {
                    if search_query.is_empty() {
                        true
                    } else {
                        let localized = theme.display_name(language).to_lowercase();
                        let original = theme.name.to_lowercase();
                        localized.contains(&search_query) || original.contains(&search_query)
                    }
                })
                .collect();

            if filtered_themes.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(14.0);
                    ui.label(
                        RichText::new(language.text("design-no-themes-found"))
                            .size(11.0)
                            .color(tokens.text_muted),
                    );
                    ui.add_space(14.0);
                });
            }

            egui::ScrollArea::vertical()
                .id_salt("dock_theme_scroll")
                .max_height(300.0)
                .show(ui, |ui| {
                    let card_w = 124.0;
                    let aspect = state.presentation_aspect_ratio.clamp(1.0, 2.5);
                    let card_h = (card_w / aspect).round().clamp(55.0, 80.0);
                    let columns = 2;

                    egui::Grid::new("dock_live_theme_grid")
                        .spacing(egui::vec2(6.0, 6.0))
                        .show(ui, |ui| {
                            for (col_idx, (idx, theme)) in filtered_themes.into_iter().enumerate() {
                                let is_selected = theme.id == current_id;
                                let theme_name = theme.display_name(language);

                                let (rect, resp) = ui.allocate_exact_size(
                                    egui::vec2(card_w, card_h),
                                    egui::Sense::click(),
                                );

                                crate::render::paint_theme_bg(ui.painter(), rect, theme, tokens.radius_md);

                                let name_bar_h = 20.0;
                                let text_area = egui::Rect::from_min_max(
                                    rect.min,
                                    egui::pos2(rect.max.x, rect.max.y - name_bar_h),
                                );
                                if text_area.height() >= 16.0 {
                                    crate::render::render_theme_lyrics(
                                        ui.painter(),
                                        text_area,
                                        theme,
                                        "Aa",
                                    );
                                }

                                let name_bar = egui::Rect::from_min_max(
                                    egui::pos2(rect.min.x, rect.max.y - name_bar_h),
                                    rect.max,
                                );
                                ui.painter().rect_filled(
                                    name_bar,
                                    egui::CornerRadius {
                                        nw: 0,
                                        ne: 0,
                                        sw: tokens.radius_md.round() as u8,
                                        se: tokens.radius_md.round() as u8,
                                    },
                                    Color32::from_black_alpha(160),
                                );

                                let clipped_painter = ui.painter().with_clip_rect(name_bar);
                                clipped_painter.text(
                                    name_bar.center(),
                                    egui::Align2::CENTER_CENTER,
                                    &theme_name,
                                    egui::FontId::proportional(9.5),
                                    Color32::WHITE,
                                );

                                if theme.is_favorite {
                                    let star_pos = egui::pos2(rect.min.x + 10.0, rect.min.y + 10.0);
                                    ui.painter().circle_filled(
                                        star_pos,
                                        6.5,
                                        Color32::from_black_alpha(110),
                                    );
                                    ui.painter().text(
                                        star_pos,
                                        egui::Align2::CENTER_CENTER,
                                        STAR,
                                        egui::FontId::proportional(9.5),
                                        Color32::from_rgb(253, 224, 71),
                                    );
                                }

                                let stroke = if is_selected {
                                    Some(Stroke::new(2.0, tokens.accent))
                                } else if resp.hovered() {
                                    Some(Stroke::new(1.5, tokens.border_active))
                                } else {
                                    Some(Stroke::new(1.0, tokens.border_subtle.linear_multiply(0.4)))
                                };
                                if let Some(stroke) = stroke {
                                    ui.painter().rect_stroke(
                                        rect,
                                        tokens.radius_md,
                                        stroke,
                                        StrokeKind::Inside,
                                    );
                                }

                                if is_selected {
                                    let check_pos = egui::pos2(rect.max.x - 10.0, rect.min.y + 10.0);
                                    ui.painter().circle_filled(check_pos, 7.5, tokens.accent);
                                    ui.painter().text(
                                        check_pos,
                                        egui::Align2::CENTER_CENTER,
                                        CHECK,
                                        egui::FontId::proportional(9.0),
                                        tokens.text_on_accent,
                                    );
                                }

                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                let resp = resp.on_hover_text(&theme_name);

                                // Thuthi: Papierkorb oben links beim Überfahren → Design löschen.
                                let trash_rect = egui::Rect::from_center_size(
                                    egui::pos2(rect.min.x + 11.0, rect.min.y + 11.0),
                                    egui::vec2(18.0, 18.0),
                                );
                                let trash_hit = ui.rect_contains_pointer(trash_rect);
                                if resp.hovered() || trash_hit {
                                    ui.painter().circle_filled(
                                        trash_rect.center(),
                                        9.0,
                                        if trash_hit { tokens.status_danger } else { egui::Color32::from_black_alpha(170) },
                                    );
                                    ui.painter().text(
                                        trash_rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        TRASH,
                                        egui::FontId::proportional(11.0),
                                        egui::Color32::WHITE,
                                    );
                                }
                                if resp.clicked() && trash_hit {
                                    delete_theme = Some(idx);
                                    egui::Popup::close_id(ui.ctx(), popup_id);
                                } else if resp.clicked() {
                                    selected_theme = Some(idx);
                                    egui::Popup::close_id(ui.ctx(), popup_id);
                                }

                                if (col_idx + 1) % columns == 0 {
                                    ui.end_row();
                                }
                            }
                        });
                });

            ui.separator();
            let add = ui
                .add_sized(
                    egui::vec2(ui.available_width(), 28.0),
                    egui::Button::new(
                        RichText::new(format!("{PLUS}  Eigenen Hintergrund hinzufügen…")).size(12.0),
                    ),
                )
                .on_hover_text("Bild (JPG/PNG) oder Video (MP4) auswählen – daraus wird ein neues Design, Videos laufen in Endlosschleife");
            if add.clicked() {
                add_background = true;
                egui::Popup::close_id(ui.ctx(), popup_id);
            }
            let edit = ui.add_sized(
                egui::vec2(ui.available_width(), 26.0),
                egui::Button::new(RichText::new(format!("{PENCIL_SIMPLE}  Aktuelles Design bearbeiten")).size(12.0)),
            );
            if edit.clicked() {
                edit_current = true;
                egui::Popup::close_id(ui.ctx(), popup_id);
            }
        });

    if add_background
        && let Some(path) = rfd::FileDialog::new()
            .set_title("Hintergrund auswählen (Bild oder Video)")
            .add_filter("Bilder und Videos", &["jpg", "jpeg", "png", "webp", "bmp", "mp4", "webm", "mov", "mkv"])
            .add_filter("Bilder", &["jpg", "jpeg", "png", "webp", "bmp"])
            .add_filter("Videos", &["mp4", "webm", "mov", "mkv"])
            .pick_file()
        && let Err(error) = state.open_create_theme_from_image(&path)
    {
        state.notify(format!("Hintergrund konnte nicht kopiert werden: {error}"));
    }
    if edit_current
        && let Some(index) = state.themes.iter().position(|t| t.id == current_id)
    {
        state.open_edit_theme(index);
    }

    if let Some(idx) = delete_theme
        && let Some(theme) = state.themes.get(idx)
    {
        if state.themes.len() <= 1 {
            state.notify("Das letzte Design kann nicht gelöscht werden.");
        } else {
            let name = theme.name.clone();
            state.confirm_dialog = Some(crate::core::state::ConfirmDialogState::new(
                "Design löschen",
                format!("Design „{name}“ löschen? Ein eigenes Hintergrundbild wird mit entfernt, wenn kein anderes Design es nutzt."),
                crate::core::state::ConfirmAction::DeleteTheme { id: theme.id.clone(), name },
            ));
        }
    }

    if let Some(idx) = selected_theme {
        state.selected_theme_index = idx;
        state.apply_theme_to_live();
        if let Some(deck) = slide_deck.as_deref() {
            let title = deck.title().to_string();
            state.remember_item_design(&title, deck.is_bible());
        }
        if let Some(deck) = slide_deck {
            if let Some(scene) = &mut deck.live_design
                && !scene.overlay
                && scene.background_mode == "theme"
            {
                scene.theme_id = Some(state.live_theme_id.clone());
            }
        }
    }
}

mod slide_card;
mod timer;
mod transport;

pub(crate) use slide_card::render_slide_card;
pub(crate) use timer::presentation_timer_badge;
pub(crate) use transport::transport_controls;
#[cfg(test)]
pub(crate) use transport::jump_input;

pub fn render_presentation_dock(
    ui: &mut egui::Ui,
    state: &mut ControlPanelState,
    slide_deck: &mut SlideDeck,
    is_presentation_open: &mut bool,
    is_preview_modal_open: &mut bool,
) {
    if *is_presentation_open {
        if state.presentation_started_at.is_none() {
            state.presentation_started_at = Some(std::time::Instant::now());
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
    } else {
        state.presentation_started_at = None;
    }

    let tokens = state.theme.clone();
    let language = state.settings.language;
    let _live_theme = crate::services::media::live_theme(state, slide_deck);
    let total_live = slide_deck.total_live_slides();
    let current_live = slide_deck.live_index();

    // Header: title on the left, preview mode + actions on the right.
    ui.horizontal(|ui| {
        let (chip_rect, _) = ui.allocate_exact_size(Vec2::new(24.0, 24.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(chip_rect, tokens.radius_sm, tokens.accent_soft);
        ui.painter().text(
            chip_rect.center(),
            egui::Align2::CENTER_CENTER,
            TELEVISION_SIMPLE,
            FontId::proportional(14.0),
            tokens.accent,
        );
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(slide_deck.live_title())
                .strong()
                .size(13.0)
                .color(tokens.text_primary),
        );
        if slide_deck.live_design.is_some() {
            ui.label(
                egui::RichText::new(language.text("control-dynamic-design"))
                    .size(11.5)
                    .color(tokens.text_muted),
            );
        } else if total_live > 0 {
            let separator = language.text("control-of");
            let has_title = state.settings.projection.lyrics.show_title_slide;
            let label = if slide_deck.is_live_song() && has_title {
                if current_live == 0 {
                    language.text("control-title-slide").to_string()
                } else if slide_deck.live_slide_text().trim().is_empty() && current_live + 1 == total_live {
                    language.text("control-blank-slide").to_string()
                } else {
                    let total_strophes = if slide_deck.live_slides().last().map(|s| s.trim().is_empty()).unwrap_or(false) {
                        total_live.saturating_sub(2)
                    } else {
                        total_live.saturating_sub(1)
                    };
                    format!(
                        "{} {separator} {}",
                        current_live,
                        total_strophes
                    )
                }
            } else if slide_deck.live_slide_text().trim().is_empty() && current_live + 1 == total_live {
                language.text("control-blank-slide").to_string()
            } else {
                format!("{} {separator} {}", current_live + 1, total_live)
            };
            ui.label(
                egui::RichText::new(label)
                    .size(11.5)
                    .color(tokens.text_muted),
            );
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if slide_deck.live_overlay.is_some()
                && tokens
                    .icon_button(
                        ui,
                        X,
                        language.text("control-remove-overlay"),
                        false,
                        Vec2::splat(BTN_H),
                    )
                    .clicked()
            {
                slide_deck.live_overlay = None;
            }
            if dock_button(
                ui,
                &tokens,
                Some(EYE_SLASH),
                language.text("control-hide-panel"),
                Tone::Neutral,
                false,
            )
            .on_hover_text(language.text("control-hide-dock"))
            .clicked()
            {
                state.show_presentation_dock = false;
            }

            let _ = is_preview_modal_open;
            ui.add_space(10.0);
            presentation_timer_badge(
                ui,
                &tokens,
                language,
                &mut state.presentation_started_at,
                &mut state.presentation_timer_seconds_mode,
            );
        });
    });

    ui.add_space(4.0);

    // Compute dynamic card dimensions based strictly on remaining vertical space in the dock.
    let aspect = state.presentation_aspect_ratio.clamp(0.5, 3.5);
    let current_y = ui.cursor().min.y;
    let bottom_y = ui.max_rect().bottom();
    // Transport controls height is 32px, plus reserve 4px gap above it = 36px.
    let transport_reserve = 36.0;
    let available_for_carousel = (bottom_y - current_y - transport_reserve).max(30.0);
    // Inside the carousel, a card badge is 18px and scrollbar can take up to 12px = 30px.
    let card_h = (available_for_carousel - 30.0).clamp(20.0, 320.0).floor();
    let card_w = (card_h * aspect).floor().clamp(40.0, 500.0);

    // Horizontal carousel of slide cards.
    if let Some(scene) = &slide_deck.live_design {
        let h = card_h;
        let w = (h * aspect).floor();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), egui::Sense::hover());
        let animate = !state.settings.operator().reduce_motion;
        crate::render::design::paint_themed_with_transition(
            ui.painter(), rect, scene, &state.themes, egui::Id::NULL.with("dock_live_design_transition"), animate,
        );
    } else if total_live == 0 {
        ui.vertical_centered(|ui| {
            let pad = (available_for_carousel * 0.5 - 12.0).max(4.0);
            ui.add_space(pad);
            ui.label(
                egui::RichText::new(language.text("control-no-slides"))
                    .color(tokens.text_secondary),
            );
        });
    } else {
        let dock_scroll_id = ui.make_persistent_id("dock_carousel_scroll_state");
        let current_slide_key = (
            slide_deck.live_title().to_string(),
            slide_deck.live_artist().to_string(),
            total_live,
            current_live,
            card_w as i32,
        );

        let scroll_frames: u8 = ui.ctx().data_mut(|d| {
            let prev_key =
                d.get_temp::<(String, String, usize, usize, i32)>(dock_scroll_id.with("key"));
            let mut frames = d
                .get_temp::<u8>(dock_scroll_id.with("frames"))
                .unwrap_or(0);
            if prev_key.as_ref() != Some(&current_slide_key) {
                d.insert_temp(dock_scroll_id.with("key"), current_slide_key);
                frames = 2;
            }
            frames
        });

        let should_scroll = scroll_frames > 0;
        if should_scroll {
            ui.ctx().data_mut(|d| {
                d.insert_temp(dock_scroll_id.with("frames"), scroll_frames.saturating_sub(1));
            });
            ui.ctx().request_repaint();
        }

        let _ = (should_scroll, card_w);
        // Aradhanai: Folien als gut lesbare Textkarten (wie die Liste in VideoPsalm).
        // Alle Folien im Raster, bei Bedarf senkrecht scrollbar; ein Klick zeigt
        // genau diese Folie live, ohne Zwischenfolien.
        let slides = slide_deck.live_slides().to_vec();
        let n = slides.len().max(1);
        let gap = 6.0;
        let avail_w = ui.available_width().max(100.0);
        let min_card_w = 190.0;
        let cols = ((avail_w + gap) / (min_card_w + gap)).floor().clamp(1.0, n as f32) as usize;
        let grid_card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).floor();
        let current_idx = slide_deck.live_index();
        let mut clicked_index = None;
        egui::ScrollArea::vertical()
            .id_salt("dock_text_cards_scroll")
            .auto_shrink([false, true])
            .max_height(available_for_carousel)
            .show(ui, |ui| {
                for row_start in (0..slides.len()).step_by(cols) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for index in row_start..(row_start + cols).min(slides.len()) {
                            let clicked = text_slide_card(
                                ui,
                                &tokens,
                                &slides[index],
                                index,
                                index == current_idx,
                                grid_card_w,
                            );
                            if clicked {
                                clicked_index = Some(index);
                            }
                        }
                    });
                    ui.add_space(gap);
                }
            });
        if let Some(index) = clicked_index {
            slide_deck.select_live_slide(index);
            if !*is_presentation_open {
                *is_presentation_open = true;
                state.presentation_started_at = Some(std::time::Instant::now());
            }
            crate::services::media::sync_live_media_playback(state, slide_deck, *is_presentation_open);
        }
    }

    // Space before the transport bar so it sits pinned neatly at the bottom:
    let remaining_before_transport = (ui.max_rect().bottom() - ui.cursor().min.y - 32.0).max(0.0);
    if remaining_before_transport > 0.0 {
        ui.add_space(remaining_before_transport);
    }

    // Transport bar: config + progress on the left, navigation + jump in the middle,
    // hide/presentation controls on the right.
    ui.horizontal(|ui| {
        let full_w = ui.available_width();
        let row_start_x = ui.cursor().min.x;
        let center_x = row_start_x + full_w * 0.5;

        if tokens
            .icon_button(
                ui,
                GEAR,
                language.text("control-settings-presentation"),
                false,
                Vec2::splat(BTN_H),
            )
            .clicked()
        {
            state.show_presentation_settings_modal = true;
        }

        // Progress bar
        let progress = slide_deck.progress();
        let bar_size = Vec2::new(110.0, 6.0);
        let (bar_rect, _) = ui.allocate_exact_size(bar_size, egui::Sense::hover());
        ui.painter()
            .rect_filled(bar_rect, 3.0, tokens.bg_pill_active);
        if progress > 0.0 {
            let fill_w = (bar_size.x * progress).clamp(6.0, bar_size.x);
            let fill_rect = egui::Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, bar_size.y));
            ui.painter().rect_filled(fill_rect, 3.0, tokens.accent);
        }

        // Center grouped navigation controls.
        let nav_id = ui.make_persistent_id("dock_nav_controls_width");
        let nav_w = ui
            .ctx()
            .data_mut(|d| d.get_temp::<f32>(nav_id))
            .unwrap_or(162.0);
        let target_x = center_x - nav_w * 0.5;
        let space_before = (target_x - ui.cursor().min.x).max(8.0);
        ui.add_space(space_before);

        // Grouped navigation controls.
        let nav_res = egui::Frame::new()
            .fill(tokens.bg_pill)
            .corner_radius(tokens.radius_md)
            .inner_margin(Margin::symmetric(4, 3))
            .show(ui, |ui| {
                transport_controls(ui, &tokens, slide_deck, state, is_presentation_open);
            });

        let actual_w = nav_res.response.rect.width();
        if actual_w > 0.0 && (actual_w - nav_w).abs() > 0.5 {
            ui.ctx().data_mut(|d| d.insert_temp(nav_id, actual_w));
        }

        // Right side: blackout toggle and presentation open/close.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (presentation_label, presentation_tone, presentation_icon) =
                if *is_presentation_open {
                    (language.text("control-close-presentation"), Tone::Danger, X)
                } else {
                    (language.text("control-open-presentation"), Tone::Accent, PLAY)
                };
            if dock_button(
                ui,
                &tokens,
                Some(presentation_icon),
                presentation_label,
                presentation_tone,
                false,
            )
            .clicked()
            {
                *is_presentation_open = !*is_presentation_open;
                if *is_presentation_open {
                    state.presentation_started_at = Some(std::time::Instant::now());
                    if let Some(media) = &mut state.active_player_media {
                        if media.kind == crate::core::state::PlayerMediaKind::Video
                            && slide_deck.live_media.as_ref().map(|m| &m.path) == Some(&media.path)
                        {
                            media.is_projecting = true;
                            if media.is_playing {
                                let pos = media.video_position();
                                let _ = state.audio_player.play_video_stream(
                                    media.title.clone(),
                                    media.path.clone(),
                                    pos,
                                );
                            }
                        }
                    }
                } else {
                    state.presentation_started_at = None;
                    if let Some(media) = &mut state.active_player_media {
                        if media.is_projecting {
                            media.is_projecting = false;
                            if media.is_playing {
                                media.is_playing = false;
                                media.video_paused_at = Some(media.video_position());
                                crate::services::video::stop(ui.ctx(), &media.path);
                            }
                        }
                    }
                    state.audio_player.pause();
                }
            }

            let hidden = slide_deck.is_content_hidden();
            if dock_button(
                ui,
                &tokens,
                Some(if hidden { EYE } else { EYE_SLASH }),
                if hidden {
                    language.text("control-show-screen")
                } else {
                    language.text("control-hide-screen")
                },
                if hidden { Tone::Warning } else { Tone::Neutral },
                hidden,
            )
            .on_hover_text(language.text("control-hide-screen-hint"))
            .clicked()
            {
                slide_deck.toggle_hide_content();
            }

        });
    });
    ui.expand_to_include_rect(ui.max_rect());
}

/// Lesbare Textkarte einer Folie: Nummer, Strophen-Label und der Text in
/// normaler Schriftgröße. Aktive Folie farbig umrandet.
fn text_slide_card(
    ui: &mut egui::Ui,
    tokens: &AppTheme,
    content: &str,
    index: usize,
    active: bool,
    width: f32,
) -> bool {
    let label = crate::core::markup::extract_strophe_tag(content);
    let body = crate::core::markup::strip_strophe_tag(content);
    let body = crate::core::markup::strip_comments(&crate::core::markup::strip_directive_commands(&body));
    let body = crate::core::markup::strip(&body);
    let lines: Vec<String> = body
        .lines()
        .map(|l| l.trim_matches(|c: char| c.is_whitespace() || c == '\u{200D}').to_string())
        .collect();
    let empty = lines.iter().all(|l| l.is_empty());

    let fill = if active { tokens.accent_soft } else { tokens.bg_card };
    let stroke = if active {
        Stroke::new(2.0, tokens.accent)
    } else {
        Stroke::new(1.0, tokens.border_default)
    };
    let frame = egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(8.0)
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(width - 16.0);
            ui.set_min_height(40.0);
            // Senkrecht stapeln (die Zeile drumherum ist waagrecht).
            ui.vertical(|ui| {
            ui.set_width(width - 16.0);
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{}", index + 1))
                        .size(11.0)
                        .strong()
                        .color(if active { tokens.accent } else { tokens.text_muted }),
                );
                if let Some(tag) = &label {
                    ui.label(RichText::new(tag).size(12.0).color(tokens.text_muted));
                }
            });
            if empty {
                ui.label(RichText::new("—").size(14.0).color(tokens.text_muted));
            }
            for line in &lines {
                if line.is_empty() {
                    ui.add_space(3.0);
                } else {
                    ui.add(
                        egui::Label::new(RichText::new(line).size(12.0).color(tokens.text_primary))
                            .wrap()
                            .selectable(false),
                    );
                }
            }
            });
        });
    let mut response = ui
        .interact(frame.response.rect, ui.make_persistent_id(("dock_text_card", index)), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    // Zusätzlich direkt über die Zeigerposition prüfen, damit der Klick sicher ankommt.
    let rect = frame.response.rect;
    let clicked_here = ui.input(|i| {
        i.pointer.primary_clicked() && i.pointer.interact_pos().is_some_and(|p| rect.contains(p))
    }) && ui.clip_rect().contains(ui.input(|i| i.pointer.interact_pos()).unwrap_or_default());
    let _ = &mut response;
    response.clicked() || clicked_here
}

/// Kleine Symbol-Knöpfe oben rechts: Text ausblenden (Hintergrund + Logo
/// bleiben), Logo, Einfrieren und Ausgänge je Bildschirm.
pub(crate) fn live_icon_controls(
    ui: &mut egui::Ui,
    state: &mut ControlPanelState,
    slide_deck: &mut SlideDeck,
) {
    use crate::core::preferences::AppSettings;
    let tokens = state.theme.clone();
    let language = state.settings.language;
    let size = Vec2::new(28.0, 26.0);

    // Rechts-nach-links-Layout: zuerst gezeichnet = ganz rechts.
    // 1) Ausgänge
    let paused_any = !state.settings.paused_outputs.is_empty();
    let outputs_btn = tokens.icon_button(ui, BROADCAST, language.text("control-outputs-hint"), paused_any, size);
    // 2) Einfrieren
    let frozen = state.frozen_output.is_some();
    if tokens
        .icon_button(ui, SNOWFLAKE, language.text("control-freeze-hint"), frozen, size)
        .clicked()
    {
        crate::services::media::toggle_freeze(state, slide_deck);
    }
    // 3) Logo
    let logo_btn = tokens.icon_button(ui, IMAGE_SQUARE, language.text("control-logo-hint"), state.settings.logo_visible, size);
    let pick_new = logo_btn.secondary_clicked();
    if logo_btn.clicked() || pick_new {
        if pick_new || state.settings.resolved_logo_path().is_none() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Bild", &["png", "jpg", "jpeg"])
                .pick_file()
            {
                let stored = crate::core::preferences::store_app_file(&path, "Medien")
                    .unwrap_or_else(|_| path.to_string_lossy().to_string());
                state.settings.logo_path = stored;
                state.settings.logo_visible = true;
            }
        } else {
            state.settings.logo_visible = !state.settings.logo_visible;
        }
    }
    // 4) Nur Hintergrund (Text weg, Logo bleibt)
    // (Design-Auswahl folgt nach den Symbolen, siehe unten)
    let hidden = slide_deck.is_content_hidden();
    if tokens
        .icon_button(ui, if hidden { EYE } else { EYE_SLASH }, language.text("control-hide-screen-hint"), hidden, size)
        .clicked()
    {
        slide_deck.toggle_hide_content();
    }

    // 5) Design-Auswahl (aufklappbar, statt dauerhaftem Designs-Bereich)
    ui.add_space(4.0);
    live_theme_control(ui, &tokens, language, state, Some(slide_deck));

    // Ausgänge-Menü
    let mut entries: Vec<(String, String)> = Vec::new();
    for (name, display) in &state.detected_monitors {
        if state.settings.physical_monitor_enabled(name) {
            let label = if display.is_empty() { name.clone() } else { display.clone() };
            entries.push((AppSettings::monitor_output_key(name), format!("{} {label}", MONITOR)));
        }
    }
    for screen in state.settings.screens.iter().filter(|s| s.enabled) {
        entries.push((AppSettings::screen_output_key(&screen.id), format!("{} {}", BROADCAST, screen.name)));
    }
    let popup_id = ui.make_persistent_id("top_output_switches");
    if outputs_btn.clicked() {
        ui.ctx().data_mut(|d| {
            let open = d.get_temp::<bool>(popup_id).unwrap_or(false);
            d.insert_temp(popup_id, !open);
        });
    }
    let open = ui.ctx().data(|d| d.get_temp::<bool>(popup_id)).unwrap_or(false);
    if !open {
        return;
    }
    let area = egui::Area::new(popup_id.with("area"))
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::RIGHT_TOP)
        .fixed_pos(egui::pos2(outputs_btn.rect.right(), outputs_btn.rect.bottom() + 6.0))
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(tokens.bg_card)
                .stroke(Stroke::new(1.0, tokens.border_default))
                .corner_radius(8.0)
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_min_width(240.0);
                    ui.label(RichText::new(language.text("control-outputs-title")).strong());
                    ui.add_space(4.0);
                    if entries.is_empty() {
                        ui.label(RichText::new(language.text("control-outputs-none")).color(tokens.text_secondary));
                    }
                    for (key, name) in &entries {
                        let mut on = !state.settings.output_paused(key);
                        if ui.checkbox(&mut on, name.as_str()).changed() {
                            state.settings.toggle_output_paused(key);
                        }
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui.button(language.text("control-outputs-all-on")).clicked() {
                            state.settings.paused_outputs.clear();
                        }
                        if ui.button(language.text("control-outputs-all-off")).clicked() {
                            state.settings.paused_outputs = entries.iter().map(|(k, _)| k.clone()).collect();
                        }
                    });
                });
        });
    let clicked_outside = ui.input(|i| i.pointer.primary_clicked())
        && ui
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|p| !area.response.rect.contains(p) && !outputs_btn.rect.contains(p));
    if clicked_outside {
        ui.ctx().data_mut(|d| d.insert_temp(popup_id, false));
    }
}

#[cfg(test)]
mod tests;
