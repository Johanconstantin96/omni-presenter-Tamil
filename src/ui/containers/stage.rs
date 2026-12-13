use crate::core::layout::ContainerKind;
use crate::core::slides::SlideDeck;
use crate::core::state::ControlPanelState;
use crate::render::paint_theme_bg;
use crate::ui::components::render_header_bar;
use eframe::egui::{self, Color32};

/// Thuthi: Lied und Interpret nicht unter Vorschau/Live anzeigen.
const SHOW_ITEM_CAPTION: bool = false;

pub fn render_stage_column(
    ui: &mut egui::Ui,
    state: &mut ControlPanelState,
    deck: &mut SlideDeck,
    presenting: &mut bool,
) {
    let theme = state.theme.clone();
    render_header_bar(ui, ContainerKind::Stage, "workspace-live-output", &theme);
    if let Some(extra) = deck.live_overlay.clone() {
        crate::ui::components::centered_horizontal(ui, "live_extra_controls", 140.0, |ui| {
            ui.label(
                egui::RichText::new(crate::ui::i18n::format(ui, "workspace-overlay", &[("name", &extra.name)]))
                    .size(10.0)
                    .color(theme.accent),
            );
            if theme
                .icon_button(
                    ui,
                    egui_phosphor::regular::X,
                    crate::ui::i18n::text(ui, "workspace-remove-overlay-without-stopping-the-presentation"),
                    false,
                    egui::Vec2::splat(22.0),
                )
                .clicked()
            {
                deck.live_overlay = None;
            }
        });
    }
    ui.add_space(2.0);

    // Thuthi: eingefroren → Live-Ausgabe zeigt denselben gespeicherten Stand wie die Ausgänge.
    let frozen = state.frozen_output.clone();
    let mut frozen_deck = frozen.as_ref().map(|f| f.0.clone());
    let deck: &mut SlideDeck = match frozen_deck.as_mut() {
        Some(frozen_deck) => frozen_deck,
        None => deck,
    };

    let live_title = deck.live_title();
    let live_artist = deck.live_artist();
    let live_subtitle = if !live_title.is_empty() && !live_artist.is_empty() {
        format!("{live_title} · {live_artist}")
    } else if !live_title.is_empty() {
        live_title.to_string()
    } else {
        live_artist.to_string()
    };
    let hidden = deck.is_content_hidden();
    // Thuthi: kein Lied-/Interpretentitel unter der Live-Ausgabe.
    let has_subtitle = SHOW_ITEM_CAPTION && !live_subtitle.is_empty() && *presenting && !hidden;
    let subtitle_reserve = if has_subtitle { 24.0 } else { 4.0 };

    let aspect = state.presentation_aspect_ratio.clamp(0.5, 3.5);
    let width = (ui.available_width() - 1.0).max(40.0);
    let avail_h = (ui.available_height() - subtitle_reserve).max(10.0);
    let height = (width / aspect).min(avail_h);
    let live_theme = match &frozen {
        Some(f) => f.1.clone(),
        None => crate::services::media::live_theme(state, deck),
    };
    let animate = !state.settings.operator().reduce_motion;
    let (slot, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let live_rect =
        egui::Rect::from_center_size(slot.center(), egui::vec2(height * aspect, height));
    if *presenting && !hidden {
        if let Some(scene) = &deck.live_design {
            if scene.background_mode == "transparent" {
                paint_stage_desktop_backdrop(ui.painter(), live_rect, theme.radius_lg, state);
            }
            crate::render::design::paint_themed_with_transition(
                ui.painter(),
                live_rect,
                scene,
                &state.themes,
                egui::Id::NULL.with("stage_live_design_transition"),
                animate,
            );
        } else {
            paint_theme_bg(ui.painter(), live_rect, &live_theme, theme.radius_lg);
            crate::services::effects::render(
                ui.painter(),
                live_rect,
                &live_theme,
                deck.live_slide_text(),
                egui::Id::NULL.with("stage_live_transition"),
                animate,
            );
        }
        if let Some(overlay) = &deck.live_overlay {
            crate::render::design::paint_with_transition(
                ui.painter(),
                live_rect,
                overlay,
                egui::Id::NULL.with("stage_live_overlay_transition"),
                animate,
            );
        }
        paint_stage_logo(ui.painter(), live_rect, state);
    } else {
        if hidden && *presenting {
            // Wie auf dem Beamer: Hintergrund (und Logo) bleiben, nur der Text ist weg.
            paint_theme_bg(ui.painter(), live_rect, &live_theme, theme.radius_lg);
            paint_stage_logo(ui.painter(), live_rect, state);
        } else if hidden {
            ui.painter()
                .rect_filled(live_rect, theme.radius_lg, Color32::BLACK);
        } else {
            let idle = state
                .themes
                .iter()
                .find(|t| t.id == state.settings.service().idle_theme_id)
                .unwrap_or(&live_theme);
            paint_theme_bg(ui.painter(), live_rect, idle, theme.radius_lg);
            ui.painter()
                .rect_filled(live_rect, theme.radius_lg, Color32::from_black_alpha(60));
        }
        crate::services::effects::render(
            ui.painter(),
            live_rect,
            &live_theme,
            "",
            egui::Id::unique("stage_live_transition"),
            false,
        );
        let label_pos = if hidden && *presenting {
            egui::pos2(live_rect.center().x, live_rect.bottom() - 14.0)
        } else {
            live_rect.center()
        };
        ui.painter().text(
            label_pos,
            egui::Align2::CENTER_CENTER,
            if hidden {
                crate::ui::i18n::text(ui, "control-native-hidden")
            } else {
                crate::ui::i18n::text(ui, "control-native-ready")
            },
            egui::FontId::proportional(12.0),
            Color32::from_rgb(230, 235, 245),
        );
    }
    crate::render::paint_corner_mask(ui.painter(), live_rect, theme.radius_lg, theme.bg_card);
    // Thuthi: eingefroren deutlich markieren (blauer Rahmen + Hinweis).
    let frozen_color = Color32::from_rgb(96, 165, 250);
    ui.painter().rect_stroke(
        live_rect,
        theme.radius_lg,
        if frozen.is_some() {
            egui::Stroke::new(3.0, frozen_color)
        } else {
            egui::Stroke::new(1.0, theme.border_subtle)
        },
        egui::StrokeKind::Inside,
    );
    if frozen.is_some() {
        let badge = egui::Rect::from_min_size(live_rect.left_top() + egui::vec2(8.0, 8.0), egui::vec2(118.0, 22.0));
        ui.painter().rect_filled(badge, 11.0, frozen_color);
        ui.painter().text(
            badge.center(),
            egui::Align2::CENTER_CENTER,
            format!("{}  Eingefroren", egui_phosphor::regular::SNOWFLAKE),
            egui::FontId::proportional(11.5),
            Color32::from_rgb(10, 20, 40),
        );
    }

    if has_subtitle {
        ui.add_space(3.0);
        let avail_w = ui.available_width();
        let (label_rect, _) = ui.allocate_exact_size(
            egui::vec2(avail_w, 16.0),
            egui::Sense::hover(),
        );
        let text_galley = ui.painter().layout_no_wrap(
            live_subtitle,
            egui::FontId::proportional(10.5),
            theme.text_secondary,
        );
        let text_pos = egui::pos2(
            (label_rect.center().x - text_galley.size().x / 2.0).max(label_rect.left()),
            label_rect.center().y - text_galley.size().y / 2.0,
        );
        ui.painter().galley(text_pos, text_galley, theme.text_secondary);
    }
}

pub fn render_preview_column(
    ui: &mut egui::Ui,
    state: &mut ControlPanelState,
    deck: &mut SlideDeck,
    presenting: &mut bool,
) {
    let theme = state.theme.clone();
    render_header_bar(ui, ContainerKind::Preview, "workspace-preview-label", &theme);
    ui.add_space(2.0);

    let title = deck.title();
    let artist = deck.artist();
    let subtitle = if !title.is_empty() && !artist.is_empty() {
        format!("{title} · {artist}")
    } else if !title.is_empty() {
        title.to_string()
    } else {
        artist.to_string()
    };
    // Thuthi: kein Lied-/Interpretentitel unter der Vorschau.
    let has_subtitle = SHOW_ITEM_CAPTION && !subtitle.is_empty();
    let subtitle_reserve = if has_subtitle { 24.0 } else { 4.0 };

    let aspect = state.presentation_aspect_ratio.clamp(0.5, 3.5);
    let width = (ui.available_width() - 1.0).max(40.0);
    let avail_h = (ui.available_height() - subtitle_reserve).max(10.0);
    let height = (width / aspect).min(avail_h);
    let preview_theme = crate::services::media::preview_theme(state, deck);
    let animate = !state.settings.operator().reduce_motion;

    let (slot, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let preview_rect =
        egui::Rect::from_center_size(slot.center(), egui::vec2(height * aspect, height));
    if let Some(scene) = &mut deck.preview_design
        && !scene.overlay
        && scene.background_mode == "theme"
    {
        scene.theme_id = Some(state.preview_theme().id.clone());
    }
    if let Some(scene) = &deck.preview_design {
        if scene.overlay && *presenting {
            if let Some(base) = &deck.live_design {
                crate::render::design::paint_themed(
                    ui.painter(),
                    preview_rect,
                    base,
                    &state.themes,
                );
            } else {
                let live_theme = crate::services::media::live_theme(state, deck);
                paint_theme_bg(ui.painter(), preview_rect, &live_theme, theme.radius_lg);
                crate::render::render_theme_lyrics(
                    ui.painter(),
                    preview_rect,
                    &live_theme,
                    deck.live_slide_text(),
                );
            }
        } else if scene.background_mode == "transparent" {
            paint_stage_desktop_backdrop(ui.painter(), preview_rect, theme.radius_lg, state);
        }
        crate::render::design::paint_themed(ui.painter(), preview_rect, scene, &state.themes);
    } else {
        paint_theme_bg(ui.painter(), preview_rect, &preview_theme, theme.radius_lg);
        crate::services::effects::render(
            ui.painter(),
            preview_rect,
            &preview_theme,
            deck.preview_slide_text(),
            egui::Id::NULL.with("stage_preview_transition"),
            animate,
        );
    }
    let hover = ui
        .ctx()
        .animate_bool(response.id.with("hover"), response.hovered());
    crate::render::paint_corner_mask(ui.painter(), preview_rect, theme.radius_lg, theme.bg_card);
    ui.painter().rect_stroke(
        preview_rect,
        theme.radius_lg,
        egui::Stroke::new(
            1.0 + hover,
            theme.border_subtle.lerp_to_gamma(theme.accent, hover),
        ),
        egui::StrokeKind::Inside,
    );
    if response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(crate::ui::i18n::text(ui, "workspace-click-to-present-this-preview-live"))
        .clicked()
        && (deck.preview_design.is_some()
            || !deck.preview_slide_text().is_empty()
            || !deck.slides().is_empty()
            || deck.preview_media.is_some())
    {
        deck.project_preview();
        if !deck
            .preview_design
            .as_ref()
            .is_some_and(|scene| scene.overlay)
        {
            state.apply_theme_to_live();
        }
        *presenting = true;
        state.show_presentation_dock = state.settings.operator().show_dock;
        if let Some(media) = &mut state.active_player_media {
            if media.kind == crate::core::state::PlayerMediaKind::Video
                && deck.live_media.as_ref().map(|m| &m.path) == Some(&media.path)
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
    }
    if has_subtitle {
        ui.add_space(3.0);
        let avail_w = ui.available_width();
        let (label_rect, _) = ui.allocate_exact_size(
            egui::vec2(avail_w, 16.0),
            egui::Sense::hover(),
        );
        let text_galley = ui.painter().layout_no_wrap(
            subtitle,
            egui::FontId::proportional(10.5),
            theme.text_secondary,
        );
        let text_pos = egui::pos2(
            (label_rect.center().x - text_galley.size().x / 2.0).max(label_rect.left()),
            label_rect.center().y - text_galley.size().y / 2.0,
        );
        ui.painter().galley(text_pos, text_galley, theme.text_secondary);
    }
}

pub fn paint_stage_desktop_backdrop(
    painter: &egui::Painter,
    rect: egui::Rect,
    corner_radius: f32,
    state: &ControlPanelState,
) {
    let wallpaper = state.settings.effective_wallpaper("");
    crate::ui::presentation::paint_wallpaper_with_radius(
        painter,
        rect,
        wallpaper,
        None,
        &state.themes,
        corner_radius,
        true,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_stage_breakdown() {
        let mut state = ControlPanelState::default();
        let mut deck = SlideDeck::default();
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            render_stage_column(ui, &mut state, &mut deck, &mut false)
        });
        output.textures_delta.clear();
        assert!(!output.shapes.is_empty());
    }

    #[test]
    fn test_preview_column_renders() {
        let mut state = ControlPanelState::default();
        let mut deck = SlideDeck::default();
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            render_preview_column(ui, &mut state, &mut deck, &mut false)
        });
        output.textures_delta.clear();
        assert!(!output.shapes.is_empty());
    }

    #[test]
    fn test_preview_column_renders_transparent_design_with_desktop_backdrop() {
        let mut state = ControlPanelState::default();
        let mut deck = SlideDeck::default();
        let design = crate::core::design::DesignDocument {
            background_mode: "transparent".into(),
            ..Default::default()
        };
        deck.preview_design = Some(design);

        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            render_preview_column(ui, &mut state, &mut deck, &mut false)
        });
        output.textures_delta.clear();
        assert!(!output.shapes.is_empty());

        // Also test with custom color wallpaper
        state.settings.physical_background =
            crate::core::preferences::PhysicalBackground::Color { rgb: [20, 40, 60] };
        let mut output2 = ctx.run_ui(egui::RawInput::default(), |ui| {
            render_preview_column(ui, &mut state, &mut deck, &mut false)
        });
        output2.textures_delta.clear();
        assert!(!output2.shapes.is_empty());
    }

    #[test]
    fn test_stage_and_preview_columns_apply_corner_mask() {
        let mut state = ControlPanelState::default();
        let mut deck = SlideDeck::default();
        let ctx = egui::Context::default();

        let mut output_live = ctx.run_ui(egui::RawInput::default(), |ui| {
            render_stage_column(ui, &mut state, &mut deck, &mut true);
        });
        output_live.textures_delta.clear();
        assert!(!output_live.shapes.is_empty());

        let mut output_preview = ctx.run_ui(egui::RawInput::default(), |ui| {
            render_preview_column(ui, &mut state, &mut deck, &mut false);
        });
        output_preview.textures_delta.clear();
        assert!(!output_preview.shapes.is_empty());
    }
}

/// Logo oben rechts auch in der Live-Ansicht des Bedieners zeigen.
fn paint_stage_logo(painter: &egui::Painter, rect: egui::Rect, state: &ControlPanelState) {
    if !state.settings.logo_visible {
        return;
    }
    if let Some(path) = state.settings.resolved_logo_path() {
        crate::ui::presentation::paint_logo(painter, rect, &path);
    }
}
