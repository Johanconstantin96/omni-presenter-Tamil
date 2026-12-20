use crate::core::models::PlaylistItemKind;
use crate::core::state::ControlPanelState;
use crate::services::db::AppDb;
use eframe::egui;

pub fn handle_playlist_export_action(
    state: &mut ControlPanelState,
    db: Option<&AppDb>,
    ctx: &egui::Context,
) {
    if state.playlist.is_empty() {
        return;
    }
    let has_media = state.playlist.iter().any(|item| item.kind == PlaylistItemKind::Media);
    if has_media {
        state.playlist_export_media_modal = Some(crate::core::state::PlaylistExportModalState {
            playlist_name: next_sunday_name(),
        });
    } else if let Some(db) = db {
        let name = next_sunday_name();
        let items = state.playlist.clone();
        let db_clone = db.clone();
        let ctx = ctx.clone();
        let lang = state.settings.language;
        crate::services::tasks::BackgroundTask::spawn_with_repaint(&ctx, move || {
            match crate::services::transfer::items::export_playlist(&name, &items, &db_clone, false) {
                Ok(bytes) => {
                    let filename = format!("{name}.opplaylist");
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name(&filename)
                        .add_filter("Ablaufplan (*.opplaylist)", &["opplaylist"])
                        .save_file()
                    {
                        let write_res = std::fs::write(&path, bytes);
                        if let Err(err) = write_res {
                            eprintln!("Fehler beim Speichern des Ablaufplans: {err}");
                        }
                    }
                }
                Err(err) => eprintln!("Fehler beim Exportieren des Ablaufplans: {err}"),
            }
            Ok(())
        });
        state.notify(lang.text("workspace-playlist-export-started"));
    }
}

/// Aradhanai: Ablaufplan immer komplett speichern – Lieder, Texte, Designs, Hintergrundbilder,
/// Schriften und Mediendateien landen in einer Datei, die am Church-PC einfach geöffnet wird.
pub fn save_agenda(state: &mut ControlPanelState, db: Option<&AppDb>, ctx: &egui::Context) {
    if state.playlist.is_empty() {
        state.notify("Der Ablaufplan ist leer.");
        return;
    }
    let Some(db) = db else {
        return;
    };
    let name = next_sunday_name();
    let items = state.playlist.clone();
    let db_clone = db.clone();
    let ctx = ctx.clone();
    crate::services::tasks::BackgroundTask::spawn_with_repaint(&ctx, move || {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Ablaufplan speichern")
            .set_file_name(format!("{name}.opplaylist"))
            .add_filter("Ablaufplan (*.opplaylist)", &["opplaylist"])
            .save_file()
        else {
            return Ok(());
        };
        let bytes = crate::services::transfer::items::export_playlist(&name, &items, &db_clone, true)?;
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
        Ok(())
    });
    state.notify("Ablaufplan wird gespeichert …");
}

/// Thuthi: Agenda-Dateien heißen immer nach dem kommenden Sonntag (DD.MM.YYYY).
/// Ist heute Sonntag, wird das heutige Datum genommen.
pub fn next_sunday_name() -> String {
    next_sunday_from(chrono::Local::now().date_naive())
}

pub fn next_sunday_from(today: chrono::NaiveDate) -> String {
    use chrono::Datelike;
    let days = (7 - today.weekday().num_days_from_sunday()) % 7;
    (today + chrono::Duration::days(i64::from(days)))
        .format("%d.%m.%Y")
        .to_string()
}

#[cfg(test)]
mod thuthi_tests {
    use super::next_sunday_from;
    use chrono::NaiveDate;

    #[test]
    fn thuthi_agenda_name_is_next_sunday() {
        let d = |y, m, day| NaiveDate::from_ymd_opt(y, m, day).unwrap();
        assert_eq!(next_sunday_from(d(2026, 12, 20)), "20.12.2026"); // Sonntag
        assert_eq!(next_sunday_from(d(2026, 12, 21)), "27.12.2026"); // Montag
        assert_eq!(next_sunday_from(d(2026, 12, 26)), "27.12.2026"); // Samstag
        assert_eq!(next_sunday_from(d(2026, 12, 28)), "03.01.2027"); // Jahreswechsel
    }
}
