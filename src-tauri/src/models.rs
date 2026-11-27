use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Song,
    Video,
    Album,
    Playlist,
    Artist,
    /// Mood/genre tile. `id` is `browseId` or `browseId|params`; open it with `browse`.
    Category,
    #[default]
    Unknown,
}

impl Kind {
    pub fn playable(self) -> bool {
        matches!(self, Kind::Song | Kind::Video)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub name: String,
    pub id: Option<String>,
}

/// One thing YouTube Music can show: a track, album, playlist or artist.
/// For tracks `id` is the videoId, otherwise it's the browseId.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub kind: Kind,
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub artists: Vec<Link>,
    pub album: Option<Link>,
    pub duration: Option<u32>,
    pub thumb: Option<String>,
    /// For albums/playlists: the playlist id used to start playback.
    pub playlist_id: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Shelf {
    pub title: String,
    /// "list" (track rows) or "grid" (cards)
    pub layout: String,
    pub items: Vec<Item>,
    pub continuation: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Header {
    pub title: String,
    pub subtitle: String,
    pub second_subtitle: String,
    pub description: String,
    pub thumb: Option<String>,
    pub artists: Vec<Link>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub header: Option<Header>,
    pub shelves: Vec<Shelf>,
    pub continuation: Option<String>,
    /// Home mood chips ("Energize", "Relax", ...). Pass `params` to `home`.
    pub chips: Vec<Chip>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Chip {
    pub title: String,
    pub params: String,
}

/// Persisted user settings (settings.json in the app data dir).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Ctrl+Alt+Space / Ctrl+Alt+Left/Right system-wide. Off by default.
    pub global_hotkeys: bool,
    /// Space, Ctrl+K, Ctrl+L, Shift+arrows inside the app. Off by default.
    pub in_app_shortcuts: bool,
}

/// Progress of a user-requested offline download.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DownloadEvt {
    pub id: String,
    /// "queued" | "downloading" | "done" | "failed" | "removed"
    pub state: String,
    pub error: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub name: String,
    pub handle: String,
    pub photo: Option<String>,
}
