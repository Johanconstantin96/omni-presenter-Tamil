use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Song {
    pub id: Option<i64>,
    pub title: String,
    pub artist: String,
    pub text: String,
    pub tags: String,
    pub folder: String,
}

/// Thuthi: Lieder im Ordner „Tamil Kontrolliert“ gelten als geprüft (Haken statt Notensymbol).
pub fn is_checked_folder(folder: &str) -> bool {
    folder.to_lowercase().contains("kontrolliert")
}

/// Grün für den „geprüft“-Haken.
pub const CHECKED_GREEN: [u8; 3] = [74, 222, 128];

impl Song {
    pub fn new(
        title: impl Into<String>,
        artist: impl Into<String>,
        text: impl Into<String>,
    ) -> Self {
        Self {
            id: None,
            title: title.into(),
            artist: artist.into(),
            text: text.into(),
            tags: String::new(),
            folder: String::new(),
        }
    }

    pub fn with_folder(mut self, folder: impl Into<String>) -> Self {
        self.folder = folder.into();
        self
    }
}
