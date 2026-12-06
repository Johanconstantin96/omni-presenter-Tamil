//! Thuthi Presenter: Bibel-Navigation wie in VideoPsalm – farbige Bücherliste in drei Spalten,
//! daneben Kapitel- und Versspalte. Ein Klick genügt, um eine Stelle in die Vorschau zu holen.

use crate::core::slides::SlideDeck;
use crate::core::state::ControlPanelState;
use crate::ui::AppTheme;
use eframe::egui::{self, Color32, Sense};

use super::helpers::current_book;
use super::selection::{select_reference, sync_preview};

const ROW_H: f32 = 21.0;
const NUM_COL_W: f32 = 34.0;
const SELECTED: Color32 = Color32::from_rgb(21, 101, 192);

/// Farbe nach Buchgruppe (Mose, Geschichte, Poesie, Propheten, Evangelien, Apg, Briefe, Offb).
pub(super) fn book_color(index: usize) -> Color32 {
    match index {
        0..=4 => Color32::from_rgb(123, 75, 42),
        5..=16 => Color32::from_rgb(201, 118, 32),
        17..=21 => Color32::from_rgb(180, 40, 40),
        22..=38 => Color32::from_rgb(128, 52, 128),
        39..=42 => Color32::from_rgb(58, 72, 150),
        43 => Color32::from_rgb(18, 140, 160),
        44..=64 => Color32::from_rgb(20, 120, 84),
        65 => Color32::from_rgb(110, 160, 30),
        _ => Color32::from_rgb(90, 90, 90),
    }
}

fn display_name(bible: &crate::core::bible::BibleTranslation, index: usize) -> String {
    if index < 66 {
        crate::core::bible_books::BOOK_NAMES_DE[index].to_string()
    } else {
        bible.books[index].name.clone()
    }
}

fn cell(ui: &mut egui::Ui, rect: egui::Rect, text: &str, fill: Color32, bold: bool) -> egui::Response {
    let resp = ui.interact(rect, egui::Id::unique(("bible_grid_cell", rect.min.x as i32, rect.min.y as i32)), Sense::click());
    let fill = if resp.hovered() && fill != SELECTED { fill.gamma_multiply(1.25) } else { fill };
    ui.painter().rect_filled(rect, 0.0, fill);
    let painter = ui.painter().with_clip_rect(rect.shrink2(egui::vec2(3.0, 0.0)));
    painter.text(
        rect.left_center() + egui::vec2(5.0, 0.0),
        egui::Align2::LEFT_CENTER,
        text,
        if bold {
            egui::FontId::new(12.5, egui::FontFamily::Name("inter_bold".into()))
        } else {
            egui::FontId::proportional(12.5)
        },
        Color32::WHITE,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub(super) fn book_grid_body(
    ui: &mut egui::Ui,
    state: &mut ControlPanelState,
    deck: &mut SlideDeck,
    theme: &AppTheme,
    visible_books: &[usize],
) {
    let Some(bible) = state
        .bible
        .library
        .get(&state.bible_version)
        .or_else(|| state.bible.library.get(crate::core::bible::DEFAULT_BIBLE))
    else {
        return;
    };
    let book = current_book(state, &bible);
    let chapters = bible.books.get(book).map(|b| b.chapters.len()).unwrap_or(0);
    let verses = bible.chapter(book, state.bible_chapter).map(|v| v.len()).unwrap_or(0);

    let total_w = ui.available_width();
    let height = ui.available_height().max(120.0);
    let books_w = (total_w - 2.0 * NUM_COL_W - 4.0).max(120.0);
    let mut clicked: Option<(usize, usize, usize, bool)> = None;

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(2.0, 0.0);

        // Bücher: drei Spalten, von oben nach unten aufgefüllt.
        ui.allocate_ui_with_layout(egui::vec2(books_w, height), egui::Layout::top_down(egui::Align::Min), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("bible_book_grid")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let cols = if books_w > 300.0 { 3 } else if books_w > 190.0 { 2 } else { 1 };
                    let rows = visible_books.len().div_ceil(cols);
                    let col_w = books_w / cols as f32;
                    let (area, _) = ui.allocate_exact_size(egui::vec2(books_w, rows as f32 * ROW_H), Sense::hover());
                    for (n, &index) in visible_books.iter().enumerate() {
                        let col = n / rows.max(1);
                        let row = n % rows.max(1);
                        let rect = egui::Rect::from_min_size(
                            area.min + egui::vec2(col as f32 * col_w, row as f32 * ROW_H),
                            egui::vec2(col_w - 1.0, ROW_H - 1.0),
                        );
                        let selected = index == book;
                        let fill = if selected { SELECTED } else { book_color(index) };
                        let resp = cell(ui, rect, &display_name(&bible, index), fill, selected)
                            .on_hover_text(&bible.books[index].name);
                        if resp.clicked() {
                            clicked = Some((index, 1, 1, false));
                        }
                    }
                });
        });

        // Kapitel
        ui.allocate_ui_with_layout(egui::vec2(NUM_COL_W, height), egui::Layout::top_down(egui::Align::Min), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("bible_chapter_col")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let (area, _) = ui.allocate_exact_size(egui::vec2(NUM_COL_W, chapters as f32 * ROW_H), Sense::hover());
                    for c in 1..=chapters {
                        let rect = egui::Rect::from_min_size(
                            area.min + egui::vec2(0.0, (c - 1) as f32 * ROW_H),
                            egui::vec2(NUM_COL_W - 1.0, ROW_H - 1.0),
                        );
                        let selected = c == state.bible_chapter;
                        let fill = if selected { SELECTED } else { theme.bg_card };
                        let resp = cell(ui, rect, &c.to_string(), fill, selected);
                        if selected && state.bible.scroll_to_verse {
                            resp.scroll_to_me(Some(egui::Align::Center));
                        }
                        if resp.clicked() {
                            clicked = Some((book, c, 1, false));
                        }
                    }
                });
        });

        // Verse
        ui.allocate_ui_with_layout(egui::vec2(NUM_COL_W, height), egui::Layout::top_down(egui::Align::Min), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("bible_verse_col")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let (area, _) = ui.allocate_exact_size(egui::vec2(NUM_COL_W, verses as f32 * ROW_H), Sense::hover());
                    let (lo, hi) = (
                        state.bible_verse.min(state.bible.verse_end.max(state.bible_verse)),
                        state.bible.verse_end.max(state.bible_verse),
                    );
                    for v in 1..=verses {
                        let rect = egui::Rect::from_min_size(
                            area.min + egui::vec2(0.0, (v - 1) as f32 * ROW_H),
                            egui::vec2(NUM_COL_W - 1.0, ROW_H - 1.0),
                        );
                        let selected = v >= lo && v <= hi;
                        let fill = if selected { SELECTED } else { theme.bg_card };
                        let resp = cell(ui, rect, &v.to_string(), fill, selected);
                        if resp.clicked() {
                            let shift = ui.input(|i| i.modifiers.shift);
                            clicked = Some((book, state.bible_chapter, v, shift));
                        }
                    }
                });
        });
    });

    if let Some((b, c, v, extend)) = clicked {
        if extend && b == book && c == state.bible_chapter {
            let anchor = state.bible.selection_anchor.max(1);
            select_reference(state, b, c, anchor.min(v), anchor.max(v));
            state.bible.selection_anchor = anchor;
        } else {
            select_reference(state, b, c, v, v);
        }
        sync_preview(state, deck, true);
    }
}
