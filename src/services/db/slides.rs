//! Persistence adapter for the slide catalogue. The deck itself only accepts domain data.
use super::AppDb;
use crate::core::slides::SlideDeck;

impl SlideDeck {
    pub fn save_current_song_text(&self, db: Option<&AppDb>) -> rusqlite::Result<()> {
        if self.is_song()
            && let Some(db) = db
        {
            // Thuthi: Lied auch finden, wenn es über die Agenda (Kopie) geladen wurde.
            let title = self.title().trim();
            let id = self
                .current_song()
                .filter(|s| s.title.trim() == title)
                .and_then(|s| s.id)
                .or_else(|| {
                    self.library()
                        .iter()
                        .find(|s| s.title.trim() == title)
                        .and_then(|s| s.id)
                });
            if let Some(id) = id {
                db.update_song(id, self.title().trim(), self.artist(), self.raw_text())?;
            }
        }
        Ok(())
    }

    pub fn from_db(db: &AppDb) -> Self {
        Self::from_catalog(
            db.get_all_songs().unwrap_or_default(),
            db.load_designs().unwrap_or_default(),
        )
    }

    pub fn reload_from_db(&mut self, db: &AppDb) {
        if let Ok(songs) = db.get_all_songs() {
            self.replace_library(songs);
        }
        if let Ok(designs) = db.load_designs() {
            self.designs = designs;
        }
    }
}
