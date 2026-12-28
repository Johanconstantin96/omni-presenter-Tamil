use crate::core::slides::SlideDeck;
use crate::core::state::ControlPanelState;
use crate::services::db::AppDb;
use eframe::egui;

mod chat;
mod docking;
mod frame;
mod input;
mod modals;
mod persistence;
mod transfer;
mod plugins;
mod search;
mod startup;
mod remote;
mod remote_library;
mod remote_snapshot;
mod remote_tools;
mod output;
#[cfg(test)]
mod output_tests;
#[cfg(all(test, target_os = "linux"))]
mod native_output_tests;

#[cfg(test)]
mod remote_tests;
#[cfg(test)]
mod tests;

pub struct PresentationApp {
    pub(super) web_control: crate::services::control::WebControl,
    pub(super) last_control_publish: Option<std::time::Instant>,
    pub(super) global_search: crate::ui::components::global_search::GlobalSearch,
    pub(super) design_editor: crate::ui::pages::design::DesignEditor,
    pub(super) db: AppDb,
    pub(super) slide_deck: SlideDeck,
    pub(super) control_state: ControlPanelState,
    pub(super) is_presentation_open: bool,
    pub(super) is_preview_modal_open: bool,
    pub(super) selected_monitor_index: usize,
    pub(super) monitors: Vec<crate::services::monitor::MonitorInfo>,
    pub(super) is_initialized: bool,
    pub(super) was_presentation_open: bool,
    pub(super) last_prewarmed_key: String,
    pub(super) browser_server: Option<crate::services::web::BrowserServer>,
    pub(super) last_saved_settings: String,
    pub(super) settings_changed_at: Option<std::time::Instant>,
    pub(super) pending_settings_json: String,
    pub(super) last_monitor_sync: std::time::Instant,
    pub(super) applied_appearance: Option<(bool, u32, bool)>,
    pub(super) physical_transition: crate::ui::presentation_transition::PresentationTransition,
    pub(super) restore_task: Option<crate::services::tasks::BackgroundTask<std::path::PathBuf>>,
    pub(super) restored_workspace: bool,
    pub(super) ipc_receiver: Option<std::sync::mpsc::Receiver<std::path::PathBuf>>,
    pub(super) _ipc_server: Option<crate::services::ipc::IpcServer>,
}

impl PresentationApp {
    pub(super) fn with_db(db: AppDb) -> Self {
        if let Err(error) = db.install_dynamic_themes() {
            eprintln!("Não foi possível adicionar os fundos dinâmicos: {error}");
        }
        if let Err(error) = db.upgrade_default_presentation_themes() {
            eprintln!("Não foi possível atualizar os temas de apresentação: {error}");
        }
        if let Err(error) = db.prioritize_dynamic_themes() {
            eprintln!("Não foi possível priorizar os temas dinâmicos: {error}");
        }
        if let Err(error) = db.remove_silk_theme() {
            eprintln!("Não foi possível remover o tema seda: {error}");
        }
        // Thuthi: Uhr und Silvester-Countdown immer bereitstellen (Ziel = nächstes Neujahr).
        for design in crate::core::design::thuthi_clock_designs() {
            let _ = db.save_design(&design);
        }
        let mut slide_deck = SlideDeck::from_db(&db);
        let mut control_state = ControlPanelState::default();
        match db.get_bible_translations() {
            Ok(translations) => {
                for translation in translations {
                    control_state.bible.library.insert(translation);
                }
            }
            Err(error) => control_state.notify(control_state.settings.language.format(
                "services-could-not-load-bible-translations",
                &[("error", &error.to_string())],
            )),
        }

        control_state.reload_all_selection_items(&db);

        // Aradhanai: schwarzer und weißer Hintergrund immer vorhanden.
        if let Ok(existing) = db.get_all_themes() {
            for theme in crate::core::models::PresentationTheme::aradhanai_plain_themes() {
                if !existing.iter().any(|t| t.id == theme.id) {
                    let _ = db.save_theme(&theme);
                }
            }
        }
        if let Ok(db_themes) = db.get_all_themes()
            && !db_themes.is_empty() {
                control_state.themes = db_themes;
                control_state.selected_theme_index = 0;
                control_state.live_theme_id = control_state.themes[0].id.clone();
                control_state.live_theme_index = 0;
            }

        match db.load_settings() {
            Ok(Some(mut settings)) => {
                settings.normalize();
                control_state.settings = settings;
                crate::services::plugins::sync_shader_themes(&mut control_state);
                control_state.apply_profiles();
                control_state.apply_theme_to_live();
            }
            Ok(None) => {
                control_state.apply_profiles();
                control_state.capture_profiles();
            }
            Err(error) => {
                control_state.apply_profiles();
                control_state.capture_profiles();
                control_state.notify(control_state.settings.language.format(
                    "services-could-not-load-preferences",
                    &[("error", &error.to_string())],
                ));
            }
        }
        // Thuthi: externe Dateien (Hintergründe, Medien, Logo) in den App-Ordner holen,
        // damit nur ein Ordner kopiert werden muss.
        bundle_external_files(&mut control_state, &db);
        // Thuthi: bei jedem Start mit der Standard-Agenda beginnen (Countdown, Intro, Bibel).
        control_state.playlist = control_state.thuthi_agenda_template();
        control_state.selected_playlist_index = Some(0);
        control_state.capture_profiles();

        // Aradhanai v2: Zeilen nie automatisch umbrechen, sondern Schrift so groß
        // wie möglich an die Folie anpassen (Modus „Anpassen“), auf allen Designs.
        if control_state.settings.aradhanai_settings_version < 2 {
            control_state.settings.projection.lyrics.wrap_text = false;
            control_state.settings.projection.lyrics.auto_fit = true;
            for theme in &mut control_state.themes {
                theme.options.wrap_text = false;
                theme.options.auto_fit = true;
                if theme.id.starts_with("aradhanai_") && theme.font_size <= 46.0 {
                    theme.font_size = 80.0;
                }
                let _ = db.save_theme(theme);
            }
            control_state.settings.aradhanai_settings_version = 2;
        }
        // Aradhanai v3: Schwarz/Weiß nutzen fast die ganze Folie für den Text.
        if control_state.settings.aradhanai_settings_version < 3 {
            for theme in &mut control_state.themes {
                if theme.id.starts_with("aradhanai_") {
                    theme.box_x = 0.04;
                    theme.box_y = 0.05;
                    theme.box_w = 0.92;
                    theme.box_h = 0.90;
                    theme.line_spacing = 1.15;
                    let _ = db.save_theme(theme);
                }
            }
            control_state.settings.aradhanai_settings_version = 3;
        }
        slide_deck.lyrics_settings = control_state.settings.projection.lyrics.clone();
        slide_deck.sync_slides();
        crate::services::plugins::sync_shader_themes(&mut control_state);
        if !control_state.settings.first_run_completed {
            control_state.show_setup_wizard = true;
            control_state.setup_wizard.presentation_aspect_ratio = control_state.presentation_aspect_ratio;
            control_state.setup_wizard.dock_preview_bg = control_state.dock_preview_bg;
            if let Some(theme) = control_state.themes.get(control_state.selected_theme_index) {
                control_state.setup_wizard.wrap_text = theme.options.wrap_text;
                control_state.setup_wizard.auto_fit = theme.options.auto_fit;
            }
        } else if control_state.settings.show_profile_picker_on_startup
            && control_state.settings.operators.len() > 1
        {
            control_state.show_profile_picker_modal = true;
        }
        let last_saved_settings =
            serde_json::to_string(&control_state.settings).unwrap_or_default();
        match crate::services::chat::ChatService::new(db.clone(), &control_state.settings.operators)
        {
            Ok(chat) => control_state.chat.service = Some(chat),
            Err(error) => control_state.chat.error = error,
        }
        let mut app = Self {
            web_control: crate::services::control::WebControl::new(db.clone()),
            last_control_publish: None,
            global_search: Default::default(),
            design_editor: Default::default(),
            db,
            slide_deck,
            control_state,
            is_presentation_open: false,
            is_preview_modal_open: false,
            selected_monitor_index: 0,
            monitors: Vec::new(),
            is_initialized: false,
            was_presentation_open: false,
            last_prewarmed_key: String::new(),
            browser_server: None,
            last_saved_settings,
            pending_settings_json: String::new(),
            settings_changed_at: None,
            last_monitor_sync: std::time::Instant::now(),
            applied_appearance: None,
            physical_transition: Default::default(),
            restore_task: None,
            restored_workspace: false,
            ipc_receiver: None,
            _ipc_server: None,
        };
        app.restart_browser_server();
        app
    }

    pub fn enable_ipc(
        &mut self,
        initial_paths: Vec<std::path::PathBuf>,
        ctx: &egui::Context,
    ) {
        let (tx, rx) = std::sync::mpsc::channel();
        for p in initial_paths {
            let _ = tx.send(p);
        }
        let server = crate::services::ipc::IpcServer::start(tx, Some(ctx.clone()));
        self.ipc_receiver = Some(rx);
        self._ipc_server = server;
    }

    pub fn process_incoming_import(&mut self, path: &std::path::Path) {
        match crate::services::transfer::items::import_file_from_path(path, &self.db, &mut self.control_state) {
            Ok(outcome) => {
                let language = self.control_state.settings.language;
                match outcome {
                    crate::services::transfer::items::ImportOutcome::Song(title) => {
                        self.slide_deck.reload_from_db(&self.db);
                        self.control_state.reload_all_selection_items(&self.db);
                        self.control_state.selected_tab = 0;
                        self.control_state.notify(language.format(
                            "workspace-song-imported",
                            &[("title", &title)],
                        ));
                    }
                    crate::services::transfer::items::ImportOutcome::Text(title) => {
                        self.control_state.reload_all_selection_items(&self.db);
                        self.control_state.selected_tab = 2;
                        self.control_state.notify(language.format(
                            "workspace-text-imported",
                            &[("title", &title)],
                        ));
                    }
                    crate::services::transfer::items::ImportOutcome::Design(name) => {
                        self.slide_deck.reload_from_db(&self.db);
                        self.control_state.reload_all_selection_items(&self.db);
                        self.control_state.notify(language.format(
                            "workspace-design-imported",
                            &[("name", &name)],
                        ));
                    }
                    crate::services::transfer::items::ImportOutcome::Theme { theme, font_missing } => {
                        if font_missing {
                            self.control_state.pending_font_theme = Some(crate::core::state::PendingFontTheme {
                                missing_font: theme.font_family.clone(),
                                selected_replacement: "Montserrat".into(),
                                theme: *theme,
                                search_query: String::new(),
                                font_file_status: None,
                            });
                        } else {
                            self.control_state.notify(language.format(
                                "workspace-theme-saved",
                                &[("name", &theme.name)],
                            ));
                        }
                    }
                    crate::services::transfer::items::ImportOutcome::Playlist { name, items_count, missing_fonts } => {
                        self.slide_deck.reload_from_db(&self.db);
                        if let Ok(db_themes) = self.db.get_all_themes() {
                            self.control_state.themes = db_themes;
                        }
                        self.control_state.reload_all_selection_items(&self.db);
                        self.control_state.notify(language.format(
                            "workspace-playlist-imported",
                            &[("name", &name), ("count", &items_count.to_string())],
                        ));
                        if let Some(missing) = missing_fonts.first() {
                            if let Ok(themes) = self.db.get_all_themes() {
                                if let Some(theme) = themes.into_iter().find(|t| &t.font_family == missing) {
                                    self.control_state.pending_font_theme = Some(crate::core::state::PendingFontTheme {
                                        missing_font: missing.clone(),
                                        selected_replacement: "Montserrat".into(),
                                        theme,
                                        search_query: String::new(),
                                        font_file_status: None,
                                    });
                                }
                            }
                        }
                    }
                    crate::services::transfer::items::ImportOutcome::Media(title) => {
                        self.control_state.reload_all_selection_items(&self.db);
                        self.control_state.selected_tab = 1;
                        self.control_state.notify(format!("{title} importado."));
                    }
                }
            }
            Err(err) => {
                self.control_state.notify(format!("Fehler beim Importieren: {err}"));
            }
        }
    }
}

impl eframe::App for PresentationApp {
    fn on_exit(&mut self) {
        if self.restore_task.is_some() || self.restored_workspace { return; }
        self.design_editor
            .flush(&self.db, &mut self.slide_deck, true);
        self.control_state.capture_profiles();
        if let Err(error) = self.db.save_settings(&self.control_state.settings) {
            eprintln!("Falha ao salvar preferências: {error}");
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Secondary physical outputs need a genuinely transparent framebuffer.
        [0.0; 4]
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if self.workspace_transfer(ui) { return; }
        let (ctx, modal_was_open) = self.begin_frame(ui, frame);
        self.handle_search_shortcut(&ctx);
        self.sync_chat(&ctx);
        self.sync_web_control(&ctx);
        self.run_plugin_request();
        let theme = self.control_state.theme.clone();

        // Chrome (left navigation, top bar, presentation dock)
        // Thuthi: keine linke Leiste mehr – Lieder/Bibel/Einstellungen sitzen oben in der Titelleiste.
        let _ = Self::draw_left_sidebar;
        self.draw_top_bar(ui, &theme);
        self.draw_presentation_dock(ui, &theme);

        // Central workspace (page-dependent)
        self.draw_workspace(ui, &theme);
        self.design_editor.flush(
            &self.db,
            &mut self.slide_deck,
            self.control_state.active_sidebar_page != crate::core::state::SidebarPage::Design,
        );

        // Modal dialogs
        let mut is_text_focused = false;
        let monitor_changed_to = if self.global_search.open {
            None
        } else {
            self.draw_modals(&ctx, &mut is_text_focused)
        };

        if let Some(new_index) = monitor_changed_to {
            self.move_presentation_to_monitor(&ctx, new_index);
        }

        // Global keyboard handling
        self.handle_global_input(&ctx, is_text_focused, modal_was_open);
        crate::ui::containers::selection::file_drop::handle_remaining(&ctx, &mut self.control_state);
        crate::ui::containers::selection::poll_media_import(&ctx, &mut self.control_state, Some(&self.db));
        self.control_state.refresh_media_duration();
        self.draw_global_search(&ctx);

        // Outputs: prewarm caches, physical projection viewport and web viewer
        self.prewarm(&ctx);
        self.draw_presentation_viewport(&ctx);
        self.publish_browser(&ctx);
        self.publish_web_control();

        self.autosave_profiles(&ctx);
        if ctx.input(|i| i.viewport().close_requested()) {
            self.control_state.capture_profiles();
            let _ = self.db.save_settings(&self.control_state.settings);
        }
        self.draw_toast(&ctx, &theme);
        crate::ui::pages::chat::render_chat_notice(&ctx, &mut self.control_state);
        crate::ui::components::drag_drop::paint_preview(&ctx, &theme);
    }
}

/// Thuthi: Alles, was noch außerhalb des App-Ordners liegt und existiert, hineinkopieren und
/// auf relative Pfade umstellen (Designs, Medienbibliothek, Agenda-Einträge, Logo).
fn bundle_external_files(state: &mut crate::core::state::ControlPanelState, db: &AppDb) {
    use crate::core::preferences::bundle_path;
    use std::collections::HashMap;
    let mut moved: HashMap<String, String> = HashMap::new();

    for theme in &mut state.themes {
        let mut changed = false;
        if let Some(new) = bundle_path(&theme.bg_image_path, "Hintergruende") {
            moved.insert(theme.bg_image_path.clone(), new.clone());
            theme.bg_image_path = new;
            changed = true;
        }
        if let Some(new) = bundle_path(&theme.options.video.path, "Hintergruende") {
            moved.insert(theme.options.video.path.clone(), new.clone());
            theme.options.video.path = new;
            changed = true;
        }
        if changed {
            let _ = db.save_theme(theme);
        }
    }

    if let Ok(items) = db.get_all_media_items() {
        for item in items {
            if let (Some(id), Some(new)) = (item.id, bundle_path(&item.file_path, "Medien")) {
                let _ = db.update_media_path(id, &new);
                moved.insert(item.file_path.clone(), new);
            }
        }
    }

    let fix = |content: &mut String, moved: &mut HashMap<String, String>| {
        if let Some(new) = moved.get(content.as_str()) {
            *content = new.clone();
        } else if let Some(new) = bundle_path(content, "Medien") {
            moved.insert(content.clone(), new.clone());
            *content = new;
        }
    };
    for item in &mut state.playlist {
        if item.kind == crate::core::models::PlaylistItemKind::Media {
            fix(&mut item.content, &mut moved);
        }
    }
    for service in &mut state.settings.services {
        for item in &mut service.playlist {
            if item.kind == crate::core::models::PlaylistItemKind::Media {
                fix(&mut item.content, &mut moved);
            }
        }
        for session in &mut service.sessions {
            for item in &mut session.playlist {
                if item.kind == crate::core::models::PlaylistItemKind::Media {
                    fix(&mut item.content, &mut moved);
                }
            }
        }
    }
    if let Some(new) = bundle_path(&state.settings.logo_path, "Medien") {
        state.settings.logo_path = new;
    }
    if !moved.is_empty() {
        let _ = db.save_settings(&state.settings);
    }
    scan_app_folders(state, db);
}

/// Thuthi: Dateien, die im Explorer in „Medien“ oder „Hintergruende“ gelegt wurden, beim Start
/// automatisch übernehmen: Medien landen in der Bibliothek, Bilder/Videos in „Hintergruende“
/// werden zu Designs (Schrift wie „Schwarz“).
fn scan_app_folders(state: &mut crate::core::state::ControlPanelState, db: &AppDb) {
    let root = crate::core::preferences::app_dir();
    let list = |sub: &str| -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(root.join(sub)) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .flatten()
            .filter(|e| e.path().is_file())
            .map(|e| format!("{sub}/{}", e.file_name().to_string_lossy()))
            .collect();
        names.sort();
        names
    };
    let norm = |p: &str| p.trim().replace('\\', "/");

    // Medien
    let known: Vec<String> = db
        .get_all_media_items()
        .unwrap_or_default()
        .iter()
        .map(|m| norm(&m.file_path))
        .collect();
    for rel in list("Medien") {
        let file_type = crate::core::models::MediaItem::detect_type(&rel);
        if file_type == "other" || known.contains(&rel) {
            continue;
        }
        let title = std::path::Path::new(&rel)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let _ = db.add_media_item(&title, &rel, file_type, "");
    }

    // Hintergründe
    let used: Vec<String> = state
        .themes
        .iter()
        .flat_map(|t| [norm(&t.bg_image_path), norm(&t.options.video.path)])
        .collect();
    let base = state
        .themes
        .iter()
        .find(|t| t.id == "aradhanai_black")
        .cloned()
        .unwrap_or_else(|| crate::core::models::PresentationTheme::aradhanai_plain_themes().remove(0));
    for rel in list("Hintergruende") {
        let lower = rel.to_lowercase();
        let is_image = [".png", ".jpg", ".jpeg", ".webp", ".bmp"].iter().any(|e| lower.ends_with(e));
        let is_video = [".mp4", ".webm", ".mov", ".mkv"].iter().any(|e| lower.ends_with(e));
        if !(is_image || is_video) || used.contains(&rel) {
            continue;
        }
        let mut theme = base.clone();
        let stem = std::path::Path::new(&rel)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let hash = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            rel.hash(&mut h);
            h.finish()
        };
        theme.id = format!("custom_bg_file_{hash:x}");
        if state.themes.iter().any(|t| t.id == theme.id) {
            continue;
        }
        theme.name = stem;
        theme.is_favorite = false;
        theme.text_color = eframe::egui::Color32::WHITE;
        theme.outline_enabled = true;
        theme.outline_color = eframe::egui::Color32::BLACK;
        theme.outline_width = theme.outline_width.max(2.0);
        if is_video {
            theme.bg_type = "video".into();
            theme.options.video.path = rel;
            theme.options.video.repeat = true;
            theme.options.video.paused = false;
            theme.options.video.hwaccel = false;
            theme.options.video.speed = theme.options.video.speed.max(0.1);
        } else {
            theme.bg_type = "image".into();
            theme.bg_image_path = rel;
        }
        if db.save_theme(&theme).is_ok() {
            state.themes.push(theme);
        }
    }
}
