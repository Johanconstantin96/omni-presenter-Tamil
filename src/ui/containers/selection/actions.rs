use super::model::{LibraryEntry, LibraryKind};
use crate::{
    core::{
        models::{MediaItem, PlaylistItem},
        slides::SlideDeck,
        state::ControlPanelState,
    },
    services::db::AppDb,
    ui::components::{context_menu_header, context_menu_item, context_menu_separator},
};
use eframe::egui;
use egui_phosphor::regular::{FOLDER, FOLDER_PLUS};

pub(super) enum LibraryAction {
    Preview(i64),
    Present(i64),
    Edit(i64),
    Export(Vec<i64>),
    #[allow(dead_code)]
    Delete(Vec<i64>),
    RequestDelete(Vec<i64>),
    Move(Vec<i64>, String),
    Playlist(Vec<i64>),
    Pin(Vec<i64>),
    Convert(i64),
    Info(i64),
    #[allow(dead_code)]
    DeleteFolder(String),
    RequestDeleteFolder(String),
    Create(Option<String>),
}

pub(super) fn create(
    kind: LibraryKind,
    folder: Option<&str>,
    state: &mut ControlPanelState,
    db: Option<&AppDb>,
) {
    match kind {
        LibraryKind::Song => {
            state.song_editor = Default::default();
            state.song_editor.title = state.settings.language.text("library-new-song").into();
            state.song_editor.folder = folder.unwrap_or_default().into();
            state.song_editor.target = crate::core::state::EditorTarget::Song;
            state.song_editor.open = true;
        }
        LibraryKind::Media => import_media(state, db, folder),
        LibraryKind::Text => {
            state.open_text_editor(None, "", folder.unwrap_or_default(), "");
        }
        LibraryKind::Verse => {
            state.verse_editor_ref = format!(
                "{} {}:{}",
                state.bible_book, state.bible_chapter, state.bible_verse
            );
            state.verse_editor_version = state.bible_version.clone();
            state.verse_editor_text.clear();
            state.verse_editor_folder = folder.unwrap_or_default().into();
            state.show_save_verse_modal = true;
        }
    }
}

pub fn import_media(state: &mut ControlPanelState, db: Option<&AppDb>, folder: Option<&str>) {
    let _ = db;
    if state.media_import_task.is_some() || state.media_conversion_prompt.is_some() {
        return;
    }
    let language = state.settings.language;
    let title = language.text("library-import").to_owned();
    let media = language.text("library-media").to_owned();
    state.media_import_task = Some((
        folder.unwrap_or_default().into(),
        crate::services::tasks::BackgroundTask::spawn(move || {
            Ok(rfd::FileDialog::new()
                .set_title(title)
                .add_filter(
                    media,
                    &[
                        "png", "jpg", "jpeg", "webp", "gif", "bmp", "mp4", "mov", "webm", "mkv",
                        "avi", "pdf", "mp3", "wav", "ogg", "m4a", "flac", "aac",
                    ],
                )
                .pick_files()
                .unwrap_or_default())
        }),
    ));
}

/// Share the asynchronous import path with OS file drops, without a dialog.
pub fn import_media_paths(state: &mut ControlPanelState, mut paths: Vec<std::path::PathBuf>) {
    if state.media_import_task.is_some() || state.media_conversion_prompt.is_some() {
        state.notify(state.settings.language.text("workspace-wait-for-the-current-media-import-to-finish"));
        return;
    }
    paths.retain(|path| MediaItem::detect_type(&path.to_string_lossy()) != "other");
    if paths.is_empty() {
        state.notify(state.settings.language.text("workspace-no-supported-media-files-were-found"));
        return;
    }
    let existing: std::collections::HashSet<String> = state
        .media_items
        .iter()
        .map(|item| item.file_path.clone())
        .collect();
    state.media_import_task = Some((
        String::new(),
        crate::services::tasks::BackgroundTask::spawn(move || {
            let mut unique = std::collections::HashSet::new();
            let mut imports = Vec::new();
            for path in paths {
                if MediaItem::detect_type(&path.to_string_lossy()) == "other" || !path.is_file() {
                    continue;
                }
                let path = path.canonicalize().map_err(|error| error.to_string())?;
                if !existing.contains(path.to_string_lossy().as_ref())
                    && unique.insert(path.clone())
                {
                    imports.push(path);
                }
            }
            Ok(imports)
        }),
    ));
    state.selected_tab = 1;
    state.active_sidebar_page = crate::core::state::SidebarPage::Home;
    state.search_query.clear();
}

pub fn poll_media_import(
    ctx: &eframe::egui::Context,
    state: &mut ControlPanelState,
    db: Option<&AppDb>,
) {
    let Some((_, task)) = &state.media_import_task else {
        return;
    };
    ctx.request_repaint_after(std::time::Duration::from_millis(33));
    let Some(result) = task.take() else {
        return;
    };
    let (folder, _) = state.media_import_task.take().unwrap();
    let converting = std::mem::take(&mut state.media_conversion_running);
    let paths = match result {
        Ok(paths) => paths,
        Err(error) => {
            if converting {
                state.media_conversion_progress = None;
                state.media_conversion_prompt = state.media_conversion_retry.take();
                state.notify(state.settings.language.format("library-conversion-error", &[("error", &error)]));
            } else {
                state.notify(error);
            }
            return;
        }
    };
    if converting {
        state.media_conversion_retry = None;
        state.media_conversion_progress = None;
    }
    if paths.is_empty() {
        return;
    }
    if !converting && state.settings.ask_media_conversion
        && paths.iter().any(|path| crate::services::media_conversion::convertible(path))
    {
        state.media_conversion_prompt = Some(crate::services::media_conversion::Prompt::new(paths, folder, true));
        return;
    }
    finish_import(state, db, paths, &folder);
}

pub(super) fn finish_import(state: &mut ControlPanelState, db: Option<&AppDb>, paths: Vec<std::path::PathBuf>, folder: &str) {
    let language = state.settings.language;
    for path in paths {
        let title = path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or_else(|| language.text("workspace-media"));
        // Thuthi: Medien in den App-Ordner kopieren (alles gebündelt, portabel).
        let path = crate::core::preferences::store_app_file(&path, "Medien")
            .unwrap_or_else(|_| path.to_string_lossy().into_owned());
        let file_type = MediaItem::detect_type(&path);
        // Dieselbe Datei nicht doppelt in die Bibliothek aufnehmen.
        if state.media_items.iter().any(|item| item.file_path == path)
            || db.is_some_and(|db| {
                db.get_all_media_items()
                    .unwrap_or_default()
                    .iter()
                    .any(|item| item.file_path == path)
            })
        {
            continue;
        }
        if let Some(db) = db {
            if let Err(error) = db.add_media_item(title, &path, file_type, folder) {
                state.notify(
                    language.format("library-import-error", &[("error", &error.to_string())]),
                );
                return;
            }
        } else {
            let id = state
                .media_items
                .iter()
                .filter_map(|item| item.id)
                .min()
                .unwrap_or(0)
                .min(0)
                - 1;
            state.media_items.push(MediaItem {
                id: Some(id),
                title: title.into(),
                file_path: path.into(),
                file_type: file_type.into(),
                folder: folder.into(),
            });
        }
    }
    if let Some(db) = db {
        state.reload_media_items(db);
    }
    if !folder.is_empty() {
        state.open_media_folders.insert(folder.into());
    }
    state.notify(language.text("common-done"));
}

pub(super) fn execute(
    action: LibraryAction,
    kind: LibraryKind,
    entries: &[LibraryEntry],
    state: &mut ControlPanelState,
    deck: &mut SlideDeck,
    presenting: &mut bool,
    db: Option<&AppDb>,
) {
    let result = execute_inner(action, kind, entries, state, deck, presenting, db);
    if let Err(error) = result {
        state.notify(error.to_string());
    }
}

fn execute_inner(
    action: LibraryAction,
    kind: LibraryKind,
    entries: &[LibraryEntry],
    state: &mut ControlPanelState,
    deck: &mut SlideDeck,
    presenting: &mut bool,
    db: Option<&AppDb>,
) -> rusqlite::Result<()> {
    match action {
        LibraryAction::Create(folder) => create(kind, folder.as_deref(), state, db),
        LibraryAction::Preview(id) | LibraryAction::Present(id) => {
            let project = matches!(action, LibraryAction::Present(_));
            let Some(item) = entries.iter().find(|item| item.id == id) else {
                return Ok(());
            };
            match kind {
                LibraryKind::Song => {
                    deck.lyrics_settings = state.settings.projection.lyrics.clone();
                    if project {
                        deck.project_song(item.index);
                    } else {
                        deck.preview_song(item.index);
                    }
                    deck.select_preview_slide(0);
                }
                LibraryKind::Media => {
                    match crate::services::media::activate(
                        state,
                        deck,
                        &item.title,
                        &item.content,
                        "",
                        project,
                    ) {
                        Ok(live) => {
                            if live {
                                *presenting = true;
                            }
                        }
                        Err(error) => state.notify(error),
                    }
                    return Ok(());
                }
                LibraryKind::Text => {
                    let text_settings = &state.settings.projection.texts;
                    let mut slides = crate::core::slides::parse_slides_from_text(&item.content);
                    if text_settings.show_title_slide && !item.title.trim().is_empty() {
                        slides.insert(0, item.title.trim().to_string());
                    }
                    if text_settings.blank_slide_at_end && slides.last().map(|s| !s.trim().is_empty()).unwrap_or(false) {
                        slides.push(String::new());
                    }
                    if project {
                        deck.load_custom_slides(item.title.clone(), item.subtitle.clone(), slides);
                        deck.project_preview();
                    } else {
                        deck.load_custom_slides(item.title.clone(), item.subtitle.clone(), slides);
                    }
                }
                _ => {
                    if project {
                        deck.project_custom_content(
                            item.title.clone(),
                            item.subtitle.clone(),
                            item.content.clone(),
                        );
                    } else {
                        deck.load_custom_content(
                            item.title.clone(),
                            item.subtitle.clone(),
                            item.content.clone(),
                        );
                    }
                    if kind == LibraryKind::Verse {
                        deck.set_is_bible(true);
                    }
                }
            }
            if project {
                *presenting = true;
                state.apply_theme_to_live();
                state.show_presentation_dock = state.settings.operator().show_dock;
            }
        }
        LibraryAction::Edit(id) => {
            if let Some(item) = entries.iter().find(|item| item.id == id) {
                match kind {
                    LibraryKind::Song => {
                        state.song_editor = Default::default();
                        if let Some(song) = deck.library().get(item.index) {
                            state.song_editor.title = song.title.clone();
                            state.song_editor.artist = song.artist.clone();
                            state.song_editor.text = song.text.clone();
                            state.song_editor.tags = song.tags.clone();
                            state.song_editor.folder = song.folder.clone();
                        }
                        state.song_editor.target = crate::core::state::EditorTarget::Song;
                        state.song_editor.open = true;
                    }
                    LibraryKind::Text => {
                        state.open_text_editor(Some(id), &item.title, &item.folder, &item.content);
                    }
                    _ => {}
                }
            }
        }
        LibraryAction::Export(ids) => {
            if let Some(id) = ids.first() {
                match kind {
                    LibraryKind::Song => {
                        let found_song = db.and_then(|d| d.get_all_songs().ok()).and_then(|songs| songs.into_iter().find(|s| s.id == Some(*id)));
                        if let Some(song) = found_song {
                            match crate::services::transfer::items::export_song(&song) {
                                Ok(bytes) => {
                                    let filename = format!("{}.opsong", song.title);
                                    let picked = rfd::FileDialog::new()
                                        .set_file_name(&filename)
                                        .add_filter("Omni-Presenter-Lied (*.opsong)", &["opsong"])
                                        .save_file();
                                    if let Some(path) = picked {
                                        let write_res = std::fs::write(&path, bytes);
                                        if let Err(err) = write_res {
                                            eprintln!("Fehler beim Speichern: {err}");
                                        } else {
                                            state.notify(state.settings.language.format("workspace-song-exported", &[("title", &song.title)]));
                                        }
                                    }
                                }
                                Err(e) => state.notify(format!("Fehler beim Exportieren: {e}")),
                            }
                        }
                    }
                    LibraryKind::Text => {
                        let found_text = state.custom_texts.iter().find(|t| t.id == Some(*id)).cloned();
                        if let Some(text) = found_text {
                            match crate::services::transfer::items::export_text(&text) {
                                Ok(bytes) => {
                                    let filename = format!("{}.optext", text.title);
                                    let picked = rfd::FileDialog::new()
                                        .set_file_name(&filename)
                                        .add_filter("Omni-Presenter-Text (*.optext)", &["optext"])
                                        .save_file();
                                    if let Some(path) = picked {
                                        let write_res = std::fs::write(&path, bytes);
                                        if let Err(err) = write_res {
                                            eprintln!("Fehler beim Speichern: {err}");
                                        } else {
                                            state.notify(state.settings.language.format("workspace-text-exported", &[("title", &text.title)]));
                                        }
                                    }
                                }
                                Err(e) => state.notify(format!("Fehler beim Exportieren: {e}")),
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        LibraryAction::Playlist(ids) => append_items(kind, entries, &ids, state, deck, false),
        LibraryAction::Pin(ids) => append_items(kind, entries, &ids, state, deck, true),
        LibraryAction::Convert(id) => {
            if state.media_import_task.is_some() || state.media_conversion_prompt.is_some() {
                state.notify(state.settings.language.text("workspace-wait-for-the-current-media-import-to-finish"));
            } else if let Some(item) = entries.iter().find(|item| item.id == id) {
                let path = std::path::PathBuf::from(&item.content);
                if crate::services::media_conversion::convertible(&path) {
                    state.media_conversion_prompt = Some(crate::services::media_conversion::Prompt::new(vec![path], item.folder.clone(), false));
                } else {
                    state.notify(state.settings.language.text("library-conversion-unsupported"));
                }
            }
        }
        LibraryAction::Info(id) => {
            if let Some(item) = entries.iter().find(|item| item.id == id) {
                let details = crate::services::media_info::probe_media_details(&item.content);
                state.media_info_dialog = Some(details);
            }
        }
        LibraryAction::Delete(ids) => {
            for id in &ids {
                if let Some(db) = db {
                    match kind {
                        LibraryKind::Song => db.delete_song(*id)?,
                        LibraryKind::Media => db.delete_media_item(*id)?,
                        LibraryKind::Text => db.delete_custom_text(*id)?,
                        LibraryKind::Verse => db.delete_saved_verse(*id)?,
                    }
                } else {
                    match kind {
                        LibraryKind::Song => {}
                        LibraryKind::Media => state.media_items.retain(|item| item.id != Some(*id)),
                        LibraryKind::Text => state.custom_texts.retain(|item| item.id != Some(*id)),
                        LibraryKind::Verse => {
                            state.saved_verses.retain(|item| item.id != Some(*id))
                        }
                    }
                }
            }
            kind.clear(state);
            reload(kind, state, deck, db);
        }
        LibraryAction::RequestDelete(ids) => {
            prompt_delete(kind, &ids, entries, state);
        }
        LibraryAction::Move(ids, folder) => {
            if let Some(db) = db {
                let real_ids: Vec<i64> = ids.iter().copied().filter(|&id| id > 0).collect();
                let mem_ids: Vec<i64> = ids.iter().copied().filter(|&id| id <= 0).collect();
                if !real_ids.is_empty() {
                    match kind {
                        LibraryKind::Song => db.move_songs_to_folder(&real_ids, &folder)?,
                        LibraryKind::Media => db.move_media_items_to_folder(&real_ids, &folder)?,
                        LibraryKind::Text => db.move_texts_to_folder(&real_ids, &folder)?,
                        LibraryKind::Verse => db.move_verses_to_folder(&real_ids, &folder)?,
                    }
                }
                for id in mem_ids {
                    move_in_memory(kind, state, deck, id, &folder);
                }
            } else {
                for id in ids {
                    move_in_memory(kind, state, deck, id, &folder);
                }
            }
            if !folder.is_empty() {
                kind.folders_mut(state).insert(folder);
            }
            reload(kind, state, deck, db);
        }
        LibraryAction::DeleteFolder(folder) => {
            if let Some(db) = db {
                if kind == LibraryKind::Song {
                    db.delete_folder(&folder)?;
                } else {
                    db.delete_folder_from_category(kind.category(), &folder)?;
                }
                reload(kind, state, deck, Some(db));
            } else {
                for item in entries.iter().filter(|item| item.folder == folder) {
                    move_in_memory(kind, state, deck, item.id, "");
                }
            }
            kind.folders_mut(state).remove(&folder);
        }
        LibraryAction::RequestDeleteFolder(folder) => {
            prompt_delete_folder(kind, &folder, state);
        }
    }
    Ok(())
}

pub(super) fn prompt_delete(
    kind: LibraryKind,
    ids: &[i64],
    entries: &[LibraryEntry],
    state: &mut ControlPanelState,
) {
    let language = state.settings.language;
    let title = language.text("common-confirm-title");
    let message = if ids.len() == 1 {
        let item_title = entries
            .iter()
            .find(|it| it.id == ids[0])
            .map(|it| it.title.as_str())
            .unwrap_or("");
        match kind {
            LibraryKind::Song => language.format("common-confirm-delete-song", &[("title", item_title)]),
            LibraryKind::Media => language.format("common-confirm-delete-media", &[("title", item_title)]),
            LibraryKind::Text => language.format("common-confirm-delete-text", &[("title", item_title)]),
            LibraryKind::Verse => language.format("common-confirm-delete-verse", &[("title", item_title)]),
        }
    } else {
        language.count("common-confirm-delete-multiple", "common-confirm-delete-multiple", ids.len())
    };

    let action = match kind {
        LibraryKind::Song => crate::core::state::ConfirmAction::DeleteSongs { ids: ids.to_vec() },
        LibraryKind::Media => crate::core::state::ConfirmAction::DeleteMedia { ids: ids.to_vec() },
        LibraryKind::Text => crate::core::state::ConfirmAction::DeleteTexts { ids: ids.to_vec() },
        LibraryKind::Verse => crate::core::state::ConfirmAction::DeleteSavedVerses { ids: ids.to_vec() },
    };

    state.confirm_dialog = Some(crate::core::state::ConfirmDialogState::new(title, message, action));
}

pub(super) fn prompt_delete_folder(
    kind: LibraryKind,
    folder: &str,
    state: &mut ControlPanelState,
) {
    let language = state.settings.language;
    let title = language.text("common-delete-folder");
    let message = language.format("common-confirm-delete-folder", &[("name", folder)]);
    state.confirm_dialog = Some(
        crate::core::state::ConfirmDialogState::new(
            title,
            message,
            crate::core::state::ConfirmAction::DeleteFolder {
                category: kind.category().to_owned(),
                folder: folder.to_owned(),
                delete_contents: false,
            },
        )
        .with_checkbox(language.text("common-delete-folder-items"), false),
    );
}

pub(super) fn append_items(
    kind: LibraryKind,
    entries: &[LibraryEntry],
    ids: &[i64],
    state: &mut ControlPanelState,
    deck: &SlideDeck,
    pin: bool,
) {
    for item in entries.iter().filter(|item| ids.contains(&item.id)) {
        let content = if kind == LibraryKind::Song {
            deck.library().get(item.index).map(|s| s.text.clone()).unwrap_or_default()
        } else {
            item.content.clone()
        };
        if pin {
            state.add_quick_item(
                item.title.clone(),
                item.subtitle.clone(),
                kind.quick_kind(),
                content,
            );
        } else {
            state.playlist.push(PlaylistItem {
                id: crate::core::preferences::new_id(kind.category()),
                title: item.title.clone(),
                subtitle: item.subtitle.clone(),
                content,
                kind: kind.playlist_kind(),
                played: false,
            });
        }
    }
}

fn reload(
    kind: LibraryKind,
    state: &mut ControlPanelState,
    deck: &mut SlideDeck,
    db: Option<&AppDb>,
) {
    if let Some(db) = db {
        match kind {
            LibraryKind::Song => deck.reload_from_db(db),
            LibraryKind::Media => state.reload_media_items(db),
            LibraryKind::Text => state.reload_custom_texts(db),
            LibraryKind::Verse => state.reload_saved_verses(db),
        }
    }
}

fn move_in_memory(
    kind: LibraryKind,
    state: &mut ControlPanelState,
    deck: &mut SlideDeck,
    id: i64,
    folder: &str,
) {
    match kind {
        LibraryKind::Song => {
            if id > 0 {
                if let Some(song) = deck.library_mut().iter_mut().find(|s| s.id == Some(id)) {
                    song.folder = folder.into();
                }
            } else {
                let idx = (-id - 1) as usize;
                if idx < deck.library().len() {
                    deck.library_mut()[idx].folder = folder.into();
                }
            }
        }
        LibraryKind::Media => {
            if id > 0 {
                if let Some(item) = state
                    .media_items
                    .iter_mut()
                    .find(|item| item.id == Some(id))
                {
                    item.folder = folder.into();
                }
            } else {
                let idx = (-id - 1) as usize;
                if idx < state.media_items.len() {
                    state.media_items[idx].folder = folder.into();
                }
            }
        }
        LibraryKind::Text => {
            if id > 0 {
                if let Some(item) = state
                    .custom_texts
                    .iter_mut()
                    .find(|item| item.id == Some(id))
                {
                    item.folder = folder.into();
                }
            } else {
                let idx = (-id - 1) as usize;
                if idx < state.custom_texts.len() {
                    state.custom_texts[idx].folder = folder.into();
                }
            }
        }
        LibraryKind::Verse => {
            if id > 0 {
                if let Some(item) = state
                    .saved_verses
                    .iter_mut()
                    .find(|item| item.id == Some(id))
                {
                    item.folder = folder.into();
                }
            } else {
                let idx = (-id - 1) as usize;
                if idx < state.saved_verses.len() {
                    state.saved_verses[idx].folder = folder.into();
                }
            }
        }
    }
}

pub(super) fn move_menu(
    ui: &mut egui::Ui,
    state: &mut ControlPanelState,
    folders: &[String],
    ids: &[i64],
    action: &mut Option<LibraryAction>,
) {
    let theme = state.theme.clone();
    let language = state.settings.language;
    context_menu_header(ui);
    for folder in folders
        .iter()
        .map(String::as_str)
        .chain(std::iter::once(""))
    {
        let label = if folder.is_empty() {
            language.text("common-root")
        } else {
            folder
        };
        if context_menu_item(ui, FOLDER, label, &theme).clicked() {
            *action = Some(LibraryAction::Move(ids.to_vec(), folder.into()));
            ui.close();
        }
    }
    context_menu_separator(ui);
    if context_menu_item(ui, FOLDER_PLUS, language.text("common-new-folder"), &theme).clicked() {
        state.show_create_folder_modal = true;
        ui.close();
    }
}
