use super::PresentationApp;
use crate::core::{commands::Command, state::SidebarPage};
use eframe::egui;

impl PresentationApp {
    pub(super) fn handle_global_input(
        &mut self,
        ctx: &egui::Context,
        is_text_focused: bool,
        modal_was_open: bool,
    ) {
        if egui::DragAndDrop::has_any_payload(ctx) {
            if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                egui::DragAndDrop::clear_payload(ctx);
            }
            return;
        }

        // Ctrl+Tab / Cmd+Tab to cycle interface pages (Home, Bible, Chat, Design)
        if !modal_was_open && !self.global_search.open {
            let ctrl_shift_tab = ctx.input_mut(|i| {
                i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::Tab)
                    || i.consume_key(
                        egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                        egui::Key::Tab,
                    )
            });
            let ctrl_tab = !ctrl_shift_tab
                && ctx.input_mut(|i| {
                    i.consume_key(egui::Modifiers::CTRL, egui::Key::Tab)
                        || i.consume_key(egui::Modifiers::COMMAND, egui::Key::Tab)
                });

            if ctrl_tab || ctrl_shift_tab {
                let mut pages = vec![SidebarPage::Home];
                if self.control_state.settings.bible_enabled {
                    pages.push(SidebarPage::Bible);
                }
                if self.control_state.settings.chat_enabled {
                    pages.push(SidebarPage::Chat);
                }

                let current_pos = pages
                    .iter()
                    .position(|&p| p == self.control_state.active_sidebar_page)
                    .unwrap_or(0);
                let next_pos = if ctrl_tab {
                    (current_pos + 1) % pages.len()
                } else if current_pos == 0 {
                    pages.len() - 1
                } else {
                    current_pos - 1
                };
                self.control_state.active_sidebar_page = pages[next_pos];
                ctx.request_repaint();
                return;
            }
        }

        // Tab / Shift+Tab to cycle workspace container cards (Presentation & Bible layouts)
        if !modal_was_open && !self.global_search.open {
            let is_workspace = matches!(
                self.control_state.active_sidebar_page,
                SidebarPage::Home | SidebarPage::Bible
            );
            if is_workspace {
                let shift_tab =
                    ctx.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab));
                let tab = !shift_tab
                    && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab));

                if tab || shift_tab {
                    let mut leaves = Vec::new();
                    if self.control_state.active_sidebar_page == SidebarPage::Bible {
                        self.control_state.bible_layout.root.collect_leaves(&mut leaves);
                    } else {
                        self.control_state.layout.root.collect_leaves(&mut leaves);
                    }

                    if !leaves.is_empty() {
                        let next_pos = match self.control_state.focused_container {
                            Some(current) => {
                                let cur_idx =
                                    leaves.iter().position(|&k| k == current).unwrap_or(0);
                                if tab {
                                    (cur_idx + 1) % leaves.len()
                                } else if cur_idx == 0 {
                                    leaves.len() - 1
                                } else {
                                    cur_idx - 1
                                }
                            }
                            None => 0,
                        };
                        self.control_state.focused_container = Some(leaves[next_pos]);
                        ctx.memory_mut(|m| {
                            if let Some(id) = m.focused() {
                                m.surrender_focus(id);
                            }
                            m.stop_text_input();
                        });
                        ctx.request_repaint();
                        return;
                    }
                }
            }
        }

        if self.global_search.open
            || modal_was_open
            || is_text_focused
            || ctx.text_edit_focused()
            || !self.control_state.settings.operator().keyboard_shortcuts
        {
            return;
        }
        let command = Command::ALL.into_iter().find(|command| {
            *command != Command::Search
                && command.available_on(self.control_state.active_sidebar_page)
                && self.control_state.settings.shortcuts.pressed(ctx, *command)
        });
        if let Some(command) = command {
            if command == Command::JumpSlide {
                let bindings = self.control_state.settings.shortcuts.bindings(Command::JumpSlide);
                ctx.input_mut(|input| {
                    input.events.retain(|event| {
                        match event {
                            egui::Event::Key { key, modifiers, .. } => {
                                !bindings.iter().any(|b| b.matches(*key, *modifiers))
                            }
                            egui::Event::Text(text) => {
                                !bindings.iter().any(|b| {
                                    !b.ctrl && !b.alt && (
                                        b.key == *text
                                        || (b.key == "Backslash" && text == "\\")
                                        || (b.key == "Slash" && text == "/")
                                    )
                                })
                            }
                            _ => true,
                        }
                    });
                });
            }
            self.execute_command(ctx, command);
        }
    }

    pub(super) fn execute_command(&mut self, ctx: &egui::Context, command: Command) {
        if let Some(page) = command.page() {
            if (page == SidebarPage::Bible && !self.control_state.settings.bible_enabled)
                || (page == SidebarPage::Chat && !self.control_state.settings.chat_enabled)
            {
                return;
            }
            self.control_state.active_sidebar_page = page;
            return;
        }
        match command {
            Command::Search => self.global_search.toggle(),
            Command::BibleSearch => {
                self.control_state.bible.show_search = !self.control_state.bible.show_search;
                self.control_state.bible.search_focus = self.control_state.bible.show_search;
            }
            Command::NextSlide => {
                self.step_slide_or_playlist(true);
                crate::services::media::sync_live_media_playback(
                    &mut self.control_state,
                    &self.slide_deck,
                    self.is_presentation_open,
                );
            }
            Command::PreviousSlide => {
                self.step_slide_or_playlist(false);
                crate::services::media::sync_live_media_playback(
                    &mut self.control_state,
                    &self.slide_deck,
                    self.is_presentation_open,
                );
            }
            Command::FirstSlide => {
                self.slide_deck.first_slide();
                crate::services::media::sync_live_media_playback(
                    &mut self.control_state,
                    &self.slide_deck,
                    self.is_presentation_open,
                );
            }
            Command::LastSlide => {
                self.slide_deck.last_slide();
                crate::services::media::sync_live_media_playback(
                    &mut self.control_state,
                    &self.slide_deck,
                    self.is_presentation_open,
                );
            }
            Command::Settings => self.control_state.settings_ui.open = true,
            Command::JumpSlide => {
                self.control_state.show_presentation_dock = true;
                self.control_state.focus_dock_jump_input = true;
            }
            Command::ToggleHide => self.slide_deck.toggle_hide_content(),
            Command::ToggleFreeze => {
                crate::services::media::toggle_freeze(&mut self.control_state, &self.slide_deck)
            }
            Command::TogglePresentation => {
                self.is_presentation_open = !self.is_presentation_open;
                if self.is_presentation_open {
                    self.slide_deck.project_preview();
                    self.control_state.apply_theme_to_live();
                    // Aradhanai: Live startet immer ausgeblendet (Hintergrund + Logo).
                    self.slide_deck.hide_content();
                    if let Some(media) = &mut self.control_state.active_player_media {
                        if media.kind == crate::core::state::PlayerMediaKind::Video
                            && self.slide_deck.live_media.as_ref().map(|m| &m.path) == Some(&media.path)
                        {
                            media.is_projecting = true;
                            if media.is_playing {
                                let pos = media.video_position();
                                let _ = self.control_state.audio_player.play_video_stream(
                                    media.title.clone(),
                                    media.path.clone(),
                                    pos,
                                );
                            }
                        }
                    }
                } else {
                    if let Some(media) = &mut self.control_state.active_player_media {
                        if media.is_projecting {
                            media.is_projecting = false;
                            if media.is_playing {
                                media.is_playing = false;
                                media.video_paused_at = Some(media.video_position());
                                crate::services::video::stop(ctx, &media.path);
                            }
                        }
                    }
                    self.control_state.audio_player.pause();
                }
            }
            Command::StopPresentation => {
                self.is_presentation_open = false;
                if let Some(media) = &mut self.control_state.active_player_media {
                    if media.is_projecting {
                        media.is_projecting = false;
                        if media.is_playing {
                            media.is_playing = false;
                            media.video_paused_at = Some(media.video_position());
                            crate::services::video::stop(ctx, &media.path);
                        }
                    }
                }
                self.control_state.audio_player.pause();
            }
            Command::NewSong => {
                self.control_state.song_editor = Default::default();
                self.control_state.song_editor.open = true;
                self.control_state.song_editor.title = self
                    .control_state
                    .settings
                    .language
                    .text("library-new-song")
                    .into();
            }
            Command::WebLyricsSearch => {
                self.control_state.web_lyrics_search.open = true;
                self.control_state.web_lyrics_search.focus = true;
            }
            Command::ImportMedia => crate::ui::containers::selection::import_media(
                &mut self.control_state,
                Some(&self.db),
                None,
            ),
            Command::NewText => {
                self.control_state.open_text_editor(None, "", "", "");
            }
            Command::SaveVerse => {
                self.control_state.verse_editor_ref = format!(
                    "{} {}:{}",
                    self.control_state.bible_book,
                    self.control_state.bible_chapter,
                    self.control_state.bible_verse
                );
                self.control_state.verse_editor_version = self.control_state.bible_version.clone();
                self.control_state.verse_editor_text.clear();
                self.control_state.verse_editor_folder.clear();
                self.control_state.show_save_verse_modal = true;
            }
            Command::NewTheme => self.control_state.open_create_theme(),
            Command::NewDesign => {
                self.design_editor
                    .flush(&self.db, &mut self.slide_deck, true);
                let design = crate::core::design::DesignDocument::template(0);
                match self.db.save_design(&design) {
                    Ok(()) => {
                        self.slide_deck.designs.push(design.clone());
                        self.design_editor.select(design.clone());
                        let _ = self.slide_deck.preview_design_by_id(&design.id);
                        self.control_state.active_sidebar_page = SidebarPage::Design;
                    }
                    Err(error) => self.control_state.notify(error.to_string()),
                }
            }
            Command::ToggleDock => {
                self.control_state.show_presentation_dock =
                    !self.control_state.show_presentation_dock
            }
            Command::ResetLayout => self.control_state.layout = Default::default(),
            Command::CopyLayer => self.design_editor.copy_selected(Some(ctx)),
            Command::CutLayer => self.design_editor.cut_selected(Some(ctx)),
            command if command.is_design_edit() => self.design_editor.execute_edit(command),
            _ => {}
        }
    }
}

impl PresentationApp {
    /// Aradhanai: Pfeiltasten blättern durch die Strophen. Am Ende (bzw. Anfang) eines Liedes
    /// geht es automatisch zum nächsten (bzw. vorherigen) Eintrag im Ablaufplan.
    pub(crate) fn step_slide_or_playlist(&mut self, forward: bool) {
        let deck = &mut self.slide_deck;
        if self.is_presentation_open {
            // Live: Vorschau zeigt schon ein anderes Lied → das geht beim Weiterblättern am Ende live.
            if forward {
                if deck.next_slide() {
                    return;
                }
                if !deck.is_previewing_live_song() && deck.total_slides() > 0 {
                    deck.project_preview_slide(0);
                    self.control_state.apply_theme_to_live();
                    return;
                }
            } else {
                let at_start = deck.live_slides().is_empty() || deck.live_index() == 0;
                if !at_start || deck.live_design.as_ref().is_some_and(|s| s.active_slide_index > 0) {
                    deck.prev_slide();
                    return;
                }
            }
        } else {
            // Live aus: nur die Vorschau bewegen.
            let index = deck.preview_slide_index();
            let total = deck.total_slides();
            if forward && index + 1 < total {
                deck.select_preview_slide(index + 1);
                return;
            }
            if !forward && index > 0 {
                deck.select_preview_slide(index - 1);
                return;
            }
        }

        let Some(next) = self.neighbour_playlist_index(forward) else {
            return;
        };
        let mut presenting = self.is_presentation_open;
        crate::ui::containers::playlist::activate_item(
            &mut self.control_state,
            &mut self.slide_deck,
            &mut presenting,
            next,
            false,
        );
        self.is_presentation_open = presenting;
        if let Some(item) = self.control_state.playlist.get(next) {
            let id = item.id.clone();
            self.control_state.playlist_selection.clear();
            let order: Vec<String> = self.control_state.playlist.iter().map(|i| i.id.clone()).collect();
            self.control_state.playlist_selection.click(id, &order, false, false);
        }
        let total = self.slide_deck.total_slides();
        let target = if forward { 0 } else { total.saturating_sub(1) };
        if self.is_presentation_open {
            if total > 0 {
                self.slide_deck.project_preview_slide(target);
                self.control_state.apply_theme_to_live();
            }
        } else {
            self.slide_deck.select_preview_slide(target);
        }
    }

    pub(super) fn neighbour_playlist_index(&self, forward: bool) -> Option<usize> {
        use crate::core::models::PlaylistItemKind;
        let playlist = &self.control_state.playlist;
        let current = self.control_state.selected_playlist_index?;
        let is_usable = |i: &usize| playlist.get(*i).is_some_and(|item| item.kind != PlaylistItemKind::Separator);
        if forward {
            (current + 1..playlist.len()).find(is_usable)
        } else {
            (0..current).rev().find(is_usable)
        }
    }
}
