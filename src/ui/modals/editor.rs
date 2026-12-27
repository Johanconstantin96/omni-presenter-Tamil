#[path = "editor_versions.rs"]
mod editing;
#[path = "editor_actions.rs"]
pub mod actions;
#[path = "editor_menu.rs"]
pub mod menu;
#[path = "editor_selection.rs"]
pub mod selection;
#[path = "syntax_guide.rs"]
mod syntax_guide;

use crate::core::models::{PresentationTheme, Song};
use crate::core::slides::{SlideDeck, parse_slides_from_text};
use crate::core::state::{ControlPanelState, EditorSnapshot};
use crate::render::{paint_theme_bg, render_theme_lyrics};
use crate::services::db::AppDb;
use crate::ui::theme::AppTheme;
use eframe::egui::{self, Color32, RichText, Stroke, StrokeKind, Vec2};
use egui_phosphor::regular::{
    ARROW_U_UP_LEFT, ARROW_U_UP_RIGHT, CLIPBOARD, COPY, EYE, EYE_SLASH, FLOPPY_DISK, LINK,
    SCISSORS, TEXT_T,
};

const TOOLBAR_HEIGHT: f32 = 44.0;
const SIDEBAR_MIN: f32 = 260.0;
const SIDEBAR_MAX: f32 = 340.0;

pub fn render_editor_modal(
    ctx: &egui::Context,
    state: &mut ControlPanelState,
    slide_deck: &mut SlideDeck,
    is_text_focused: &mut bool,
    db: Option<&AppDb>,
) {
    if !state.song_editor.open {
        return;
    }

    if state.song_editor.theme.is_none() {
        state.song_editor.theme = Some(crate::services::media::preview_theme(state, slide_deck));
        state.song_editor.theme_dirty = false;
        state.song_editor.original_title = state.song_editor.title.clone();
        state.song_editor.original_text = state.song_editor.text.clone();
        state.song_editor.selected_slide = None;
        state.song_editor.history.clear();
        state.song_editor.future.clear();
        state.song_editor.show_versions = false;
        state.song_editor.versions_query.clear();
        state.song_editor.selection = (0, 0);
        state.song_editor.linked_versions = if matches!(state.song_editor.target, crate::core::state::EditorTarget::Song) {
            db.and_then(|db| db.song_version_ids_of(&state.song_editor.title).ok())
                .unwrap_or_default()
        } else {
            Vec::new()
        };
    }

    let screen_rect = ctx.input(|i| i.viewport_rect());
    let tokens = state.theme.clone();
    let mut work_theme = state.song_editor.theme.clone().unwrap_or_default();

    let mut should_save = false;
    let mut should_cancel = false;
    let mut project_slide: Option<usize> = None;

    let overlay_id = egui::Id::unique("song_editor_overlay");
    egui::Area::new(overlay_id)
        .order(egui::Order::Foreground)
        .fixed_pos(screen_rect.min)
        .show(ctx, |ui| {
            if ui.input(|i| i.key_pressed(egui::Key::Escape))
                && !state.song_editor.show_versions
            {
                should_cancel = true;
            }
            if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::S)) {
                should_save = true;
            }

            let _ = ui.allocate_rect(screen_rect, egui::Sense::click_and_drag());
            ui.painter()
                .rect_filled(screen_rect, 0.0, Color32::from_black_alpha(130));

            let panel_rect = screen_rect.shrink2(Vec2::new(26.0, 20.0));
            let shadow = egui::epaint::Shadow {
                offset: [0, 12],
                blur: 28,
                spread: 0,
                color: Color32::from_black_alpha(70),
            };
            ui.painter().add(shadow.as_shape(panel_rect, 12.0));
            ui.painter().rect_filled(panel_rect, 12.0, tokens.bg_panel);
            ui.painter().rect_stroke(
                panel_rect,
                12.0,
                Stroke::new(1.0, tokens.border_default),
                StrokeKind::Inside,
            );

            let inner = panel_rect.shrink(12.0);
            // Die Werkzeugleiste bricht bei schmalen Fenstern in mehrere Zeilen um;
            // ihre Höhe aus dem letzten Frame bestimmt den Platz darunter.
            let toolbar_height_id = ui.make_persistent_id("song_editor_toolbar_height");
            let toolbar_height = ui
                .ctx()
                .data(|d| d.get_temp::<f32>(toolbar_height_id))
                .unwrap_or(TOOLBAR_HEIGHT)
                .max(TOOLBAR_HEIGHT);
            let toolbar_rect =
                egui::Rect::from_min_size(inner.min, Vec2::new(inner.width(), toolbar_height));
            ui.painter().line_segment(
                [
                    egui::pos2(inner.min.x, toolbar_rect.max.y + 8.0),
                    egui::pos2(inner.max.x, toolbar_rect.max.y + 8.0),
                ],
                Stroke::new(1.0, tokens.border_subtle),
            );

            let body_top = toolbar_rect.max.y + 14.0;
            let body_rect = egui::Rect::from_min_max(egui::pos2(inner.min.x, body_top), inner.max);
            // Aradhanai: linkes Feld per Ziehen an der Trennlinie skalierbar (Breite wird gespeichert).
            let max_w = (body_rect.width() - 260.0).max(SIDEBAR_MIN);
            let stored_w = state.settings.editor_sidebar_width;
            let sidebar_w = if stored_w > 0.0 {
                stored_w.clamp(SIDEBAR_MIN, max_w)
            } else {
                (body_rect.width() * 0.28).clamp(SIDEBAR_MIN, SIDEBAR_MAX)
            };
            let sidebar_rect =
                egui::Rect::from_min_size(body_rect.min, Vec2::new(sidebar_w, body_rect.height()));
            let divider_x = sidebar_rect.max.x + 10.0;
            let handle_rect = egui::Rect::from_min_max(
                egui::pos2(divider_x - 5.0, body_rect.min.y),
                egui::pos2(divider_x + 5.0, body_rect.max.y),
            );
            let handle = ui
                .interact(handle_rect, egui::Id::unique("editor_sidebar_resize"), egui::Sense::drag())
                .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
            if handle.dragged() {
                let delta = handle.drag_delta().x;
                state.settings.editor_sidebar_width = (sidebar_w + delta).clamp(SIDEBAR_MIN, max_w);
            }
            if handle.double_clicked() {
                state.settings.editor_sidebar_width = 0.0;
            }
            let active = handle.hovered() || handle.dragged();
            ui.painter().line_segment(
                [
                    egui::pos2(divider_x, body_rect.min.y),
                    egui::pos2(divider_x, body_rect.max.y),
                ],
                Stroke::new(
                    if active { 3.0 } else { 1.0 },
                    if active { tokens.accent } else { tokens.border_subtle },
                ),
            );
            let grid_rect = egui::Rect::from_min_max(
                egui::pos2(divider_x + 12.0, body_rect.min.y),
                body_rect.max,
            );

            {
                let mut tui = ui.new_child(egui::UiBuilder::new().max_rect(toolbar_rect));
                let mut used_height = TOOLBAR_HEIGHT;
                let changed = render_toolbar(
                    &mut tui,
                    state,
                    &mut work_theme,
                    &tokens,
                    &mut should_save,
                    &mut should_cancel,
                    &mut used_height,
                );
                let used_height = used_height.max(TOOLBAR_HEIGHT);
                if (used_height - toolbar_height).abs() > 0.5 {
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(toolbar_height_id, used_height));
                    ui.ctx().request_repaint();
                }
                if changed {
                    state.song_editor.theme_dirty = true;
                }
            }

            {
                let mut sui = ui.new_child(egui::UiBuilder::new().max_rect(sidebar_rect));
                sui.set_clip_rect(sidebar_rect.intersect(ui.clip_rect()));
                render_sidebar(
                    &mut sui,
                    state,
                    &tokens,
                    is_text_focused,
                    slide_deck.library(),
                    db,
                );
            }

            {
                let mut gui = ui.new_child(egui::UiBuilder::new().max_rect(grid_rect));
                gui.set_clip_rect(grid_rect.intersect(ui.clip_rect()));
                render_grid(&mut gui, state, &mut work_theme, &tokens, &mut project_slide);
            }
        });

    syntax_guide::render_syntax_guide_modal(ctx, state, &tokens);

    state.song_editor.theme = Some(work_theme);

    if let Some(index) = project_slide {
        state.song_editor.selected_slide = Some(index);
        if matches!(state.song_editor.target, crate::core::state::EditorTarget::Text { .. }) {
            slide_deck.load_custom_content(
                state.song_editor.title.clone(),
                state.song_editor.folder.clone(),
                state.song_editor.text.clone(),
            );
        } else {
            slide_deck.load_custom_content(
                state.song_editor.title.clone(),
                state.song_editor.artist.clone(),
                state.song_editor.text.clone(),
            );
            slide_deck.set_is_song(true);
        }
        slide_deck.select_preview_slide(index);
        state.notify(state.settings.language.format("workspace-stanza-loaded-in-preview", &[("name", &(index + 1).to_string())]));
    }

    if should_save {
        match state.song_editor.target {
            crate::core::state::EditorTarget::Song => {
                save_song(state, slide_deck, db);
            }
            crate::core::state::EditorTarget::Text { id } => {
                save_text(id, state, slide_deck, db);
            }
        }
        state.song_editor.theme = None;
        state.song_editor.open = false;
    } else if should_cancel || !state.song_editor.open {
        state.song_editor.theme = None;
        state.song_editor.open = false;
    }
}

/// Feste Knöpfe, die eine Strophen-Bezeichnung (`#*Name`) an der Cursorzeile einfügen.
const STANZA_LABELS: [(&str, [u8; 3]); 5] = [
    ("Strophe", [100, 116, 139]),
    ("Refrain", [14, 165, 233]),
    ("Pre-Chorus", [236, 72, 153]),
    ("Bridge", [168, 85, 247]),
    ("Schluss", [249, 115, 22]),
];

fn stanza_label_bar(ui: &mut egui::Ui, state: &mut ControlPanelState, _tokens: &AppTheme) {
    let mut clicked: Option<&str> = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        for (name, fallback) in STANZA_LABELS {
            let [r, g, b] =
                crate::core::preferences::StropheTagDefinition::color_for(&state.settings.strophe_tags, name, fallback);
            let color = egui::Color32::from_rgb(r, g, b);
            let button = egui::Button::new(
                egui::RichText::new(format!("+ {name}"))
                    .color(egui::Color32::WHITE)
                    .strong()
                    .size(12.5),
            )
            .fill(color)
            .stroke(Stroke::NONE)
            .corner_radius(12.0)
            .min_size(Vec2::new(0.0, 24.0));
            let response = ui.add(button).on_hover_text(format!("Bezeichnung „{name}“ einfügen"));
            let hit = response.clicked()
                || ui.input(|i| {
                    i.pointer.primary_clicked()
                        && i.pointer.interact_pos().is_some_and(|p| response.rect.contains(p))
                });
            if hit {
                clicked = Some(name);
            }
        }
    });
    if let Some(name) = clicked {
        if actions::insert_stanza_label(state, name) {
            let id = egui::Id::unique(editing::TEXT_EDIT_ID);
            let pos = state.song_editor.selection.0;
            if let Some(mut edit) = egui::TextEdit::load_state(ui.ctx(), id) {
                edit.cursor.set_char_range(Some(egui::text_selection::CCursorRange::one(
                    egui::text::CCursor::new(pos),
                )));
                edit.store(ui.ctx(), id);
            }
            ui.memory_mut(|m| m.request_focus(id));
        }
    }
}

fn snapshot(state: &ControlPanelState, theme: &PresentationTheme) -> EditorSnapshot {
    EditorSnapshot {
        target: state.song_editor.target,
        title: state.song_editor.title.clone(),
        artist: state.song_editor.artist.clone(),
        folder: state.song_editor.folder.clone(),
        tags: state.song_editor.tags.clone(),
        text: state.song_editor.text.clone(),
        theme: theme.clone(),
    }
}

fn push_history(state: &mut ControlPanelState, snap: EditorSnapshot) {
    state.song_editor.history.push(snap);
    if state.song_editor.history.len() > 120 {
        state.song_editor.history.remove(0);
    }
    state.song_editor.future.clear();
}

fn restore(
    state: &mut ControlPanelState,
    snap: EditorSnapshot,
    work_theme: &mut PresentationTheme,
) {
    state.song_editor.target = snap.target;
    state.song_editor.title = snap.title;
    state.song_editor.artist = snap.artist;
    state.song_editor.folder = snap.folder;
    state.song_editor.tags = snap.tags;
    state.song_editor.text = snap.text;
    *work_theme = snap.theme;
}

fn render_toolbar(
    ui: &mut egui::Ui,
    state: &mut ControlPanelState,
    work: &mut PresentationTheme,
    tokens: &AppTheme,
    should_save: &mut bool,
    should_cancel: &mut bool,
    used_height: &mut f32,
) -> bool {
    let before = snapshot(state, work);
    let mut changed = false;
    let mut history_action = false;

    // Feste Bereiche: links die (umbrechende) Werkzeugleiste, rechts Speichern/Abbrechen.
    // Eigene Child-UIs statt verschachtelter Layouts, damit die Knöpfe rechts
    // immer anklickbar bleiben, egal wie viele Zeilen die Leiste braucht.
    let full = ui.max_rect();
    let actions_w = 196.0;
    let gap = 8.0;
    let tools_rect = egui::Rect::from_min_max(
        full.min,
        // Eine Zeile hoch: bei Umbruch wächst die Leiste nach unten weiter.
        egui::pos2((full.max.x - actions_w - gap).max(full.min.x + 240.0), full.min.y + 28.0),
    );
    let actions_rect = egui::Rect::from_min_max(
        egui::pos2(full.max.x - actions_w, full.min.y),
        egui::pos2(full.max.x, full.min.y + TOOLBAR_HEIGHT),
    );

    let mut tools_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(tools_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true)),
    );
    {
        let ui = &mut tools_ui;
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 6.0);
        ui.spacing_mut().interact_size.y = 28.0;
        ui.add_space(0.0);

        let undo_ok = !state.song_editor.history.is_empty();
        if tool_button(ui, ARROW_U_UP_LEFT, false, "workspace-undo", tokens, undo_ok)
            && let Some(prev) = state.song_editor.history.pop() {
                state.song_editor.future.push(snapshot(state, work));
                restore(state, prev, work);
                history_action = true;
            }
        let redo_ok = !state.song_editor.future.is_empty();
        if tool_button(ui, ARROW_U_UP_RIGHT, false, "workspace-redo", tokens, redo_ok)
            && let Some(next) = state.song_editor.future.pop() {
                state.song_editor.history.push(snapshot(state, work));
                restore(state, next, work);
                history_action = true;
            }

        changed |= selection::render_editor_tools(ui, state, tokens);
    }
    *used_height = tools_ui.min_rect().height() + 8.0;

    let mut actions_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(actions_rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    {
        let ui = &mut actions_ui;
        ui.spacing_mut().item_spacing.x = 8.0;
        // Klick zusätzlich direkt über die Zeigerposition prüfen: auf Windows kam der
        // Klick auf diese beiden Knöpfe sonst nicht immer an (getestet am 23.11.).
        let clicked_on = |ui: &egui::Ui, r: &egui::Response| {
            r.clicked()
                || ui.input(|i| {
                    i.pointer.primary_clicked()
                        && i.pointer.interact_pos().is_some_and(|p| r.rect.contains(p))
                })
        };
        let save = primary_button(ui, FLOPPY_DISK, crate::ui::i18n::text(ui, "common-save-item"), tokens);
        if clicked_on(ui, &save) {
            *should_save = true;
        }
        let cancel = ghost_button(ui, crate::ui::i18n::text(ui, "common-cancel"), tokens);
        if !*should_save && clicked_on(ui, &cancel) {
            *should_cancel = true;
        }
    }

    if changed && !history_action {
        push_history(state, before);
    }

    changed
}

fn render_sidebar(
    ui: &mut egui::Ui,
    state: &mut ControlPanelState,
    tokens: &AppTheme,
    is_text_focused: &mut bool,
    library: &[Song],
    db: Option<&AppDb>,
) {
    let is_text = matches!(state.song_editor.target, crate::core::state::EditorTarget::Text { .. });
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        field_label(ui, crate::ui::i18n::text(ui, "workspace-title"), tokens);
        pill_frame(tokens).show(ui, |ui| {
            let hint = if is_text {
                crate::ui::i18n::text(ui, "workspace-e-g-weekly-notices-liturgy-welcome")
            } else {
                crate::ui::i18n::text(ui, "workspace-song-title")
            };
            let res = ui.add(
                egui::TextEdit::singleline(&mut state.song_editor.title)
                    .frame(egui::Frame::NONE)
                    .desired_width(f32::INFINITY)
                    .hint_text(hint)
                    .font(egui::FontId::proportional(14.0)),
            );
            if res.has_focus() {
                *is_text_focused = true;
            }
        });

        if is_text {
            field_label(ui, crate::ui::i18n::text(ui, "workspace-folder-optional"), tokens);
            pill_frame(tokens).show(ui, |ui| {
                let res = ui.add(
                    egui::TextEdit::singleline(&mut state.song_editor.folder)
                        .frame(egui::Frame::NONE)
                        .desired_width(f32::INFINITY)
                        .hint_text(crate::ui::i18n::text(ui, "workspace-no-folder"))
                        .font(egui::FontId::proportional(14.0)),
                );
                if res.has_focus() {
                    *is_text_focused = true;
                }
            });
        } else {
            field_label(ui, crate::ui::i18n::text(ui, "workspace-songwriter-band"), tokens);
            pill_frame(tokens).show(ui, |ui| {
                let res = ui.add(
                    egui::TextEdit::singleline(&mut state.song_editor.artist)
                        .frame(egui::Frame::NONE)
                        .desired_width(f32::INFINITY)
                        .hint_text(crate::ui::i18n::text(ui, "workspace-songwriter-or-band"))
                        .font(egui::FontId::proportional(14.0)),
                );
                if res.has_focus() {
                    *is_text_focused = true;
                }
            });

            field_label(ui, crate::ui::i18n::text(ui, "workspace-tags"), tokens);
            pill_frame(tokens).show(ui, |ui| {
                let res = ui.add(
                    egui::TextEdit::singleline(&mut state.song_editor.tags)
                        .frame(egui::Frame::NONE)
                        .desired_width(f32::INFINITY)
                        .hint_text(crate::ui::i18n::text(ui, "workspace-separated-by-commas"))
                        .font(egui::FontId::proportional(13.0)),
                );
                if res.has_focus() {
                    *is_text_focused = true;
                }
            });

            let versions_label = crate::ui::i18n::format(ui, "workspace-link-versions", &[("name", LINK)]);
            let versions_btn = egui::Button::new(
                RichText::new(versions_label)
                    .size(12.5)
                    .color(if state.song_editor.show_versions {
                        tokens.accent
                    } else {
                        tokens.text_primary
                    }),
            )
            .fill(if state.song_editor.show_versions {
                tokens.accent_soft
            } else {
                tokens.bg_pill
            })
            .stroke(Stroke::new(
                1.0,
                if state.song_editor.show_versions {
                    tokens.accent
                } else {
                    tokens.border_default
                },
            ))
            .corner_radius(8.0)
            .min_size(Vec2::new(ui.available_width(), 32.0));
            if ui.add(versions_btn).clicked() {
                state.song_editor.show_versions = !state.song_editor.show_versions;
            }
            if state.song_editor.show_versions {
                editing::versions_panel(ui, state, tokens, library, db);
            }
        }

        let text_label = if is_text {
            "workspace-slide-content"
        } else {
            "workspace-text"
        };
        field_label(ui, crate::ui::i18n::text(ui, text_label), tokens);
        if !is_text {
            stanza_label_bar(ui, state, tokens);
        }
        let remaining = (ui.available_height() - 4.0).max(60.0);
        egui::Frame::new()
            .fill(tokens.bg_pill)
            .stroke(Stroke::new(1.0, tokens.border_default))
            .corner_radius(8.0)
            .inner_margin(egui::Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                let content_h = (remaining - 16.0).max(40.0);
                ui.set_max_height(content_h);
                let tags_ref = &state.settings.strophe_tags;
                let tokens_ref = tokens;
                let hide_syntax_markers = state.song_editor.hide_syntax_markers;
                let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                    let job = crate::ui::components::lyrics_highlighter::highlight_lyrics_job(
                        buf.as_str(),
                        tags_ref,
                        tokens_ref,
                        14.0,
                        wrap_width,
                        hide_syntax_markers,
                    );
                    ui.fonts_mut(|f| f.layout_job(job))
                };
                let text_hint = if is_text {
                    crate::ui::i18n::text(ui, "workspace-enter-your-text-here-each-line-or-paragraph-will-be")
                } else {
                    crate::ui::i18n::text(ui, "workspace-enter-the-lyrics-here-separate-stanzas-with-a-blank-line")
                };
                egui::ScrollArea::vertical()
                    .id_salt("song_editor_text_scroll")
                    .max_height(content_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // Aradhanai: Rechtsklick setzt in egui den Cursor neu und hebt damit die
                        // Markierung auf. Markierung beim Drücken merken und danach wiederherstellen,
                        // damit „Kopieren“ und „Ausschneiden“ im Kontextmenü funktionieren.
                        let saved_sel_id = egui::Id::unique("song_editor_ctx_selection");
                        if ui.input(|i| i.pointer.secondary_pressed()) {
                            let sel = state.song_editor.selection;
                            ui.ctx().data_mut(|d| d.insert_temp(saved_sel_id, sel));
                        }
                        let output = egui::TextEdit::multiline(&mut state.song_editor.text)
                            .id(egui::Id::unique(editing::TEXT_EDIT_ID))
                            .frame(egui::Frame::NONE)
                            .desired_width(f32::INFINITY)
                            .min_size(Vec2::new(ui.available_width(), content_h))
                            .hint_text(text_hint)
                            .font(egui::FontId::proportional(14.0))
                            .layouter(&mut layouter)
                            .show(ui);
                        if output.response.has_focus() {
                            *is_text_focused = true;
                            if let Some(range) = output.cursor_range {
                                let range = range.as_sorted_char_range();
                                state.song_editor.selection = (range.start.0, range.end.0);
                            }
                        }

                        let secondary_active = ui.input(|i| {
                            i.pointer.secondary_down() || i.pointer.secondary_released()
                        });
                        if secondary_active
                            && let Some((a, b)) =
                                ui.ctx().data(|d| d.get_temp::<(usize, usize)>(saved_sel_id))
                        {
                            state.song_editor.selection = (a, b);
                            let id = egui::Id::unique(editing::TEXT_EDIT_ID);
                            if let Some(mut edit) = egui::TextEdit::load_state(ui.ctx(), id) {
                                edit.cursor.set_char_range(Some(egui::text_selection::CCursorRange::two(
                                    egui::text::CCursor::new(a),
                                    egui::text::CCursor::new(b),
                                )));
                                edit.store(ui.ctx(), id);
                            }
                        }

                        if !output.response.has_focus() && ui.input(|i| i.pointer.primary_clicked()) {
                            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                                if ui.max_rect().contains(pos) {
                                    output.response.request_focus();
                                }
                            }
                        }

                        output.response.context_menu(|ui| {
                            crate::ui::components::context_menu_header(ui);
                            if crate::ui::components::context_menu_item(
                                ui,
                                CLIPBOARD,
                                crate::ui::i18n::text(ui, "common-paste"),
                                tokens,
                            )
                            .clicked()
                            {
                                // Direkt aus der Zwischenablage einfügen (zuverlässiger als ein
                                // Einfüge-Ereignis, das erst nach dem Schließen des Menüs ankommt).
                                match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                                    Ok(clip) => {
                                        let (a, b) = state.song_editor.selection;
                                        let (s, e) = if a < b { (a, b) } else { (b, a) };
                                        let text = &state.song_editor.text;
                                        let bs = text.char_indices().nth(s).map(|(i, _)| i).unwrap_or(text.len());
                                        let be = text.char_indices().nth(e).map(|(i, _)| i).unwrap_or(text.len());
                                        state.song_editor.text.replace_range(bs..be, &clip);
                                        let pos = s + clip.chars().count();
                                        state.song_editor.selection = (pos, pos);
                                        let id = egui::Id::unique(editing::TEXT_EDIT_ID);
                                        if let Some(mut edit) = egui::TextEdit::load_state(ui.ctx(), id) {
                                            edit.cursor.set_char_range(Some(
                                                egui::text_selection::CCursorRange::one(egui::text::CCursor::new(pos)),
                                            ));
                                            edit.store(ui.ctx(), id);
                                        }
                                    }
                                    Err(_) => {
                                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                                    }
                                }
                                output.response.request_focus();
                                ui.close();
                            }
                            let (start, end) = state.song_editor.selection;
                            let has_sel = start != end;
                            if has_sel {
                                let (s, e) = if start < end { (start, end) } else { (end, start) };
                                let byte_start = state.song_editor.text.char_indices().nth(s).map(|(i, _)| i).unwrap_or(state.song_editor.text.len());
                                let byte_end = state.song_editor.text.char_indices().nth(e).map(|(i, _)| i).unwrap_or(state.song_editor.text.len());
                                if byte_start < byte_end {
                                    let selected_text = state.song_editor.text[byte_start..byte_end].to_string();
                                    if crate::ui::components::context_menu_item(
                                        ui,
                                        COPY,
                                        crate::ui::i18n::text(ui, "common-copy"),
                                        tokens,
                                    )
                                    .clicked()
                                    {
                                        ui.ctx().copy_text(selected_text.clone());
                                        ui.close();
                                    }
                                    if crate::ui::components::context_menu_item(
                                        ui,
                                        SCISSORS,
                                        crate::ui::i18n::text(ui, "common-cut"),
                                        tokens,
                                    )
                                    .clicked()
                                    {
                                        ui.ctx().copy_text(selected_text);
                                        state.song_editor.text.replace_range(byte_start..byte_end, "");
                                        state.song_editor.selection = (s, s);
                                        let id = egui::Id::unique(editing::TEXT_EDIT_ID);
                                        if let Some(mut edit) = egui::TextEdit::load_state(ui.ctx(), id) {
                                            edit.cursor.set_char_range(Some(
                                                egui::text_selection::CCursorRange::one(egui::text::CCursor::new(s)),
                                            ));
                                            edit.store(ui.ctx(), id);
                                        }
                                        output.response.request_focus();
                                        ui.close();
                                    }
                                }
                            }
                            crate::ui::components::context_menu_separator(ui);
                            if crate::ui::components::context_menu_item(
                                ui,
                                TEXT_T,
                                crate::ui::i18n::text(ui, "common-select-all"),
                                tokens,
                            )
                            .clicked()
                            {
                                let char_count = state.song_editor.text.chars().count();
                                state.song_editor.selection = (0, char_count);
                                let id = egui::Id::unique(editing::TEXT_EDIT_ID);
                                if let Some(mut edit) = egui::TextEdit::load_state(ui.ctx(), id) {
                                    edit.cursor.set_char_range(Some(egui::text_selection::CCursorRange::two(
                                        egui::text::CCursor::new(0),
                                        egui::text::CCursor::new(char_count),
                                    )));
                                    edit.store(ui.ctx(), id);
                                }
                                output.response.request_focus();
                                ui.close();
                            }
                        });
                    });
            });
    });
}

fn render_grid(
    ui: &mut egui::Ui,
    state: &mut ControlPanelState,
    work: &mut PresentationTheme,
    tokens: &AppTheme,
    project_slide: &mut Option<usize>,
) {
    let slides = parse_slides_from_text(&state.song_editor.text);
    let zoom_row_h = 34.0;
    let scroll_rect = egui::Rect::from_min_max(
        ui.max_rect().min,
        egui::pos2(ui.max_rect().max.x, ui.max_rect().max.y - zoom_row_h),
    );
    let zoom_rect = egui::Rect::from_min_max(
        egui::pos2(ui.max_rect().min.x, ui.max_rect().max.y - zoom_row_h),
        ui.max_rect().max,
    );

    {
        let mut sui = ui.new_child(egui::UiBuilder::new().max_rect(scroll_rect));
        egui::ScrollArea::vertical()
            .id_salt("song_editor_grid_scroll")
            .auto_shrink([false, false])
            .show(&mut sui, |ui| {
                let columns = 4usize;
                let gap = 14.0;
                let avail = ui.available_width();
                let base_w = ((avail - gap * (columns as f32 - 1.0)) / columns as f32).max(80.0);
                let is_4_3 = state.song_editor.preview_ratio_4_3;
                let card_w = base_w * state.song_editor.zoom;
                let card_h = if is_4_3 {
                    card_w * 3.0 / 4.0
                } else {
                    card_w * 9.0 / 16.0
                };

                let total = slides.len();
                let rows = total.div_ceil(columns);
                for row in 0..rows {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for col in 0..columns {
                            let index = row * columns + col;
                            if index >= total {
                                break;
                            }
                            let text = slides[index].clone();
                            let selected = state.song_editor.selected_slide == Some(index);
                            let (rect, response) = ui.allocate_exact_size(
                                Vec2::new(card_w, card_h),
                                egui::Sense::click(),
                            );
                            paint_card_bg(ui, rect, work, tokens);
                            let border = if selected {
                                Stroke::new(2.0, tokens.accent)
                            } else {
                                Stroke::new(1.0, tokens.border_default)
                            };
                            ui.painter()
                                .rect_stroke(rect, 10.0, border, StrokeKind::Inside);
                            let display_text = if state.song_editor.hide_syntax_markers {
                                let stripped = crate::core::slides::strip_comments(&text);
                                let aspect = if is_4_3 { 4.0 / 3.0 } else { 16.0 / 9.0 };
                                crate::core::breaks::resolve_conditional_breaks(&stripped, aspect)
                            } else {
                                text.clone()
                            };
                            render_theme_lyrics(ui.painter(), rect.shrink(6.0), work, &display_text);

                            let badge = egui::Rect::from_min_size(
                                rect.min + Vec2::new(8.0, 8.0),
                                Vec2::new(22.0, 18.0),
                            );
                            ui.painter()
                                .rect_filled(badge, 5.0, Color32::from_black_alpha(150));
                            ui.painter().text(
                                badge.center(),
                                egui::Align2::CENTER_CENTER,
                                format!("{}", index + 1),
                                egui::FontId::proportional(11.0),
                                Color32::WHITE,
                            );

                            let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                            if response.clicked() {
                                state.song_editor.selected_slide = Some(index);
                            }
                            if response.double_clicked() {
                                *project_slide = Some(index);
                            }
                            let _ = response.on_hover_text(
                                crate::ui::i18n::text(ui, "workspace-click-to-select-double-click-to-preview"),
                            );
                        }
                    });
                    ui.add_space(gap);
                }
            });
    }

    {
        let mut zui = ui.new_child(egui::UiBuilder::new().max_rect(zoom_rect));
        zui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(
                RichText::new(crate::ui::i18n::text(ui, "workspace-preview-ratio"))
                    .size(12.0)
                    .color(tokens.text_secondary),
            );
            let is_4_3 = state.song_editor.preview_ratio_4_3;
            if ui
                .selectable_label(!is_4_3, "16:9")
                .on_hover_text(crate::ui::i18n::text(ui, "workspace-preview-ratio-16-9-tip"))
                .clicked()
            {
                state.song_editor.preview_ratio_4_3 = false;
            }
            if ui
                .selectable_label(is_4_3, "4:3")
                .on_hover_text(crate::ui::i18n::text(ui, "workspace-preview-ratio-4-3-tip"))
                .clicked()
            {
                state.song_editor.preview_ratio_4_3 = true;
            }

            let hide_markers = state.song_editor.hide_syntax_markers;
            let (eye_icon, eye_tip) = if hide_markers {
                (EYE_SLASH, "Markierungen ausgeblendet (Lesemodus). Klicken, um //, |, [4:3] anzuzeigen")
            } else {
                (EYE, "Markierungen sichtbar. Klicken, um //, |, [4:3] für bessere Lesbarkeit auszublenden")
            };
            if ui
                .selectable_label(hide_markers, format!("{eye_icon} Lesemodus"))
                .on_hover_text(eye_tip)
                .clicked()
            {
                state.song_editor.hide_syntax_markers = !hide_markers;
            }

            ui.separator();
            ui.label(
                RichText::new(crate::ui::i18n::text(ui, "design-theme"))
                    .size(12.0)
                    .color(tokens.text_secondary),
            );
            let current_theme_name = crate::ui::i18n::text(ui, &work.name);
            egui::ComboBox::from_id_salt("song_editor_theme_combo")
                .selected_text(RichText::new(current_theme_name).size(12.0))
                .show_ui(ui, |ui| {
                    for (idx, theme) in state.themes.iter().enumerate() {
                        let name = crate::ui::i18n::text(ui, &theme.name);
                        let is_sel = theme.id == work.id;
                        if ui.selectable_label(is_sel, name).clicked() {
                            *work = theme.clone();
                            state.selected_theme_index = idx;
                            state.song_editor.theme = Some(theme.clone());
                            state.song_editor.theme_dirty = true;
                        }
                    }
                });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(
                    egui::Slider::new(&mut state.song_editor.zoom, 0.5..=1.6)
                        .show_value(false)
                        .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                )
                .on_hover_text(crate::ui::i18n::text(ui, "workspace-stanza-grid-zoom"));
                ui.label(
                    RichText::new(crate::ui::i18n::text(ui, "workspace-zoom"))
                        .size(12.0)
                        .color(tokens.text_secondary),
                );
            });
        });
    }
}

fn paint_card_bg(ui: &egui::Ui, rect: egui::Rect, work: &PresentationTheme, _tokens: &AppTheme) {
    ui.painter().rect_filled(rect, 10.0, Color32::from_rgb(18, 18, 20));
    paint_theme_bg(ui.painter(), rect, work, 10.0);
}

fn field_label(ui: &mut egui::Ui, text: &str, tokens: &AppTheme) {
    let text = crate::ui::i18n::text(ui, text);
    ui.label(
        RichText::new(text)
            .size(10.5)
            .strong()
            .color(tokens.text_muted),
    );
}

fn pill_frame(tokens: &AppTheme) -> egui::Frame {
    egui::Frame::new()
        .fill(tokens.bg_pill)
        .stroke(Stroke::new(1.0, tokens.border_default))
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(10, 8))
}


fn tool_button_resp(
    ui: &mut egui::Ui,
    icon: &str,
    active: bool,
    tooltip: &str,
    tokens: &AppTheme,
    enabled: bool,
) -> egui::Response {
    let size = Vec2::new(30.0, 28.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if !enabled {
        return response.on_hover_text(crate::ui::i18n::text(ui, tooltip));
    }
    let hover = ui
        .ctx()
        .animate_bool(response.id.with("hover"), response.hovered());
    let selected = ui.ctx().animate_bool(response.id.with("sel"), active);
    let bg = tokens
        .bg_panel
        .lerp_to_gamma(tokens.bg_card_hover, hover)
        .lerp_to_gamma(tokens.accent_soft, selected);
    ui.painter().rect_filled(rect, 7.0, bg);
    let color = tokens
        .icon_default
        .lerp_to_gamma(tokens.accent, selected.max(hover * 0.6));
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        icon,
        egui::FontId::proportional(16.0),
        color,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(crate::ui::i18n::text(ui, tooltip))
}


fn tool_button(
    ui: &mut egui::Ui,
    icon: &str,
    active: bool,
    tooltip: &str,
    tokens: &AppTheme,
    enabled: bool,
) -> bool {
    tool_button_resp(ui, icon, active, tooltip, tokens, enabled).clicked()
}

fn ghost_button(ui: &mut egui::Ui, label: &str, tokens: &AppTheme) -> egui::Response {
    let label = crate::ui::i18n::text(ui, label);
    let button = egui::Button::new(RichText::new(label).size(13.0).color(tokens.text_primary))
        .fill(tokens.bg_pill)
        .stroke(Stroke::new(1.0, tokens.border_default))
        .corner_radius(7.0)
        .min_size(Vec2::new(86.0, 30.0));
    ui.add(button).on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn primary_button(ui: &mut egui::Ui, icon: &str, label: &str, tokens: &AppTheme) -> egui::Response {
    let label = crate::ui::i18n::text(ui, label);
    let button = egui::Button::new(
        RichText::new(format!("{icon} {label}"))
            .size(13.0)
            .strong()
            .color(tokens.text_on_accent),
    )
    .fill(tokens.accent)
    .stroke(Stroke::NONE)
    .corner_radius(7.0)
    .min_size(Vec2::new(96.0, 30.0));
    ui.add(button).on_hover_cursor(egui::CursorIcon::PointingHand)
}


fn save_song(state: &mut ControlPanelState, slide_deck: &mut SlideDeck, db: Option<&AppDb>) {
    let title = if state.song_editor.title.trim().is_empty() {
        state.settings.language.text("workspace-new-song").to_owned()
    } else {
        state.song_editor.title.trim().to_owned()
    };
    let artist = state.song_editor.artist.trim().to_owned();

    let original_title = state.song_editor.original_title.trim().to_owned();
    if let Some(app_db) = db {
        // Zuerst das Lied, das geöffnet wurde (auch wenn der Titel geändert wurde).
        // Titel ohne Leerzeichen am Rand vergleichen (importierte Titel haben oft welche).
        let original_text = state.song_editor.original_text.trim().to_owned();
        let existing_id = slide_deck
            .library()
            .iter()
            .find(|s| {
                !original_title.is_empty()
                    && s.title.trim() == original_title
                    && s.text.trim() == original_text
            })
            .and_then(|s| s.id)
            .or_else(|| {
                slide_deck
                    .library()
                    .iter()
                    .find(|s| !original_title.is_empty() && s.title.trim() == original_title)
                    .and_then(|s| s.id)
            })
            .or_else(|| {
                slide_deck
                    .library()
                    .iter()
                    .find(|s| s.title.trim() == title)
                    .and_then(|s| s.id)
            });
        let result = if let Some(id) = existing_id {
            app_db.update_song_full(
                id,
                &title,
                &artist,
                &state.song_editor.text,
                &state.song_editor.folder,
                &state.song_editor.tags,
            )
        } else {
            app_db
                .add_song_full(
                    &title,
                    &artist,
                    &state.song_editor.text,
                    &state.song_editor.folder,
                    &state.song_editor.tags,
                )
                .map(|_| ())
        };
        match result {
            Ok(()) => state.notify(format!("„{title}“ gespeichert.")),
            Err(error) => state.notify(format!("Speichern fehlgeschlagen: {error}")),
        }
        if let Some(id) = app_db
            .search_songs(&title)
            .unwrap_or_default()
            .into_iter()
            .find(|song| song.title == title)
            .and_then(|song| song.id)
        {
            let _ = app_db.set_song_versions(id, &state.song_editor.linked_versions);
        }
        slide_deck.reload_from_db(app_db);
        let saved_text = state.song_editor.text.trim().to_owned();
        if let Some(idx) = slide_deck
            .library()
            .iter()
            .position(|s| existing_id.is_some() && s.id == existing_id)
            .or_else(|| slide_deck.library().iter().position(|s| s.title.trim() == title && s.text.trim() == saved_text))
            .or_else(|| slide_deck.library().iter().position(|s| s.title.trim() == title))
        {
            let is_live = slide_deck.is_previewing_live_song();
            let cur_preview_idx = slide_deck.preview_slide_index();
            slide_deck.select_song(idx);
            if cur_preview_idx < slide_deck.slides().len() {
                slide_deck.select_preview_slide(cur_preview_idx);
            }
            if is_live {
                slide_deck.project_preview();
            }
        }
    } else {
        slide_deck.add_or_update_song(
            title.clone(),
            artist.clone(),
            state.song_editor.text.clone(),
        );
    }

    // Aradhanai: Einträge im Ablaufplan merken sich den Liedtext. Nach dem Speichern auf den
    // neuen Stand bringen, sonst erscheint beim nächsten Anklicken wieder der alte Text.
    for item in &mut state.playlist {
        if item.kind != crate::core::models::PlaylistItemKind::Song {
            continue;
        }
        let same_song = item.title.trim() == title
            || (!original_title.is_empty() && item.title.trim() == original_title);
        if same_song {
            if !item.content.is_empty() {
                item.content = state.song_editor.text.clone();
            }
            item.title = title.clone();
            item.subtitle = artist.clone();
        }
    }
    if !original_title.is_empty()
        && original_title != title
        && let Some(design) = state.settings.content_designs.remove(&original_title)
    {
        state.settings.content_designs.insert(title.clone(), design);
    }
    state.song_editor.original_title = title.clone();
    state.song_editor.original_text = state.song_editor.text.clone();

    if state.song_editor.theme_dirty
        && let Some(theme) = state.song_editor.theme.clone()
            && state.selected_theme_index < state.themes.len() {
                state.themes[state.selected_theme_index] = theme;
            }

    state.notify(state.settings.language.format("workspace-saved", &[("title", &title)]));
    state.song_editor.theme_dirty = false;
}

fn save_text(
    id: Option<i64>,
    state: &mut ControlPanelState,
    slide_deck: &mut SlideDeck,
    db: Option<&AppDb>,
) {
    let title = if state.song_editor.title.trim().is_empty() {
        state.settings.language.text("workspace-new-text").to_owned()
    } else {
        state.song_editor.title.trim().to_owned()
    };
    let content = state.song_editor.text.trim().to_owned();
    let folder = state.song_editor.folder.trim().to_owned();

    if let Some(app_db) = db {
        // Thuthi: Aus der Agenda geöffnete Texte haben oft keine ID – dann den vorhandenen
        // Text gleichen Namens aktualisieren statt ein Duplikat anzulegen.
        let original_title = state.song_editor.original_title.trim().to_owned();
        let id = id.or_else(|| {
            state
                .custom_texts
                .iter()
                .find(|t| {
                    let t_title = t.title.trim();
                    (!original_title.is_empty() && t_title == original_title) || t_title == title
                })
                .and_then(|t| t.id)
        });
        let result = if let Some(text_id) = id {
            app_db.update_custom_text(text_id, &title, &content, &folder)
        } else {
            app_db.add_custom_text(&title, &content, &folder).map(|_| ())
        };
        match result {
            Ok(()) if id.is_some() => state.notify(state.settings.language.text("workspace-text-updated-successfully")),
            Ok(()) => state.notify(state.settings.language.text("workspace-text-created-successfully")),
            Err(error) => state.notify(format!("Speichern fehlgeschlagen: {error}")),
        }
        state.reload_custom_texts(app_db);
        if !folder.is_empty() {
            state.open_text_folders.insert(folder.clone());
        }
    }

    if !slide_deck.is_song()
        && (slide_deck.title().trim() == title
            || slide_deck.title().trim() == state.song_editor.original_title.trim())
    {
        slide_deck.load_custom_content(title.clone(), folder, content.clone());
    }

    let original_title = state.song_editor.original_title.trim().to_owned();
    for item in &mut state.playlist {
        if item.kind == crate::core::models::PlaylistItemKind::Text
            && (item.title.trim() == title || (!original_title.is_empty() && item.title.trim() == original_title))
        {
            item.content = content.clone();
            item.title = title.clone();
        }
    }
    if !original_title.is_empty()
        && original_title != title
        && let Some(design) = state.settings.content_designs.remove(&original_title)
    {
        state.settings.content_designs.insert(title.clone(), design);
    }
    state.song_editor.original_title = title.clone();

    if state.song_editor.theme_dirty
        && let Some(theme) = state.song_editor.theme.clone()
            && state.selected_theme_index < state.themes.len() {
                state.themes[state.selected_theme_index] = theme;
            }

    state.song_editor.theme_dirty = false;
}
