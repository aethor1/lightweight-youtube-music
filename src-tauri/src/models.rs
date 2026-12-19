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
    /// A song row of a playlist: "playlistId|setVideoId", what removing that row needs.
    pub entry: Option<String>,
    /// "LIKE" or "DISLIKE" when YouTube Music says so; None when it's not known.
    pub rating: Option<String>,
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
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Ctrl+Alt+Space / Ctrl+Alt+Left/Right system-wide. Off by default.
    pub global_hotkeys: bool,
    /// Space, Ctrl+K, Ctrl+L, Shift+arrows inside the app. Off by default.
    pub in_app_shortcuts: bool,
    pub launch_at_startup: bool,
    pub start_minimized: bool,
    pub close_to_tray: bool,
    pub autoplay_radio: bool,
    pub prewarm_next: bool,
    pub accent_from_art: bool,
    pub reduce_motion: bool,
    pub show_greeting: bool,
    pub now_endpoint: bool,
    /// macOS: Library shows Spotify playlists (imported, played from YouTube Music) instead of YouTube Music's.
    pub spotify_library: bool,
    /// Home shows only your playlists; Home's recommendations move to Discover.
    pub minimalist: bool,
    /// The current lyric line over every app, lit word by word as it's sung.
    pub lyrics_overlay: bool,
    pub lyrics_match_song: bool,
    pub lyrics_size: f64,
    /// Font family; empty for the system font.
    pub lyrics_font: String,
    /// `#rrggbb`.
    pub lyrics_color: String,
    /// regular, bold, italic or bold-italic.
    pub lyrics_style: String,
    /// glow, shadow, outline, box or none.
    pub lyrics_effect: String,
    /// random (a new spot near a corner each line, tilted), bottom, top-left, top-right, bottom-left or bottom-right.
    pub lyrics_position: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            global_hotkeys: false,
            in_app_shortcuts: false,
            launch_at_startup: false,
            start_minimized: false,
            close_to_tray: true,
            autoplay_radio: true,
            prewarm_next: true,
            accent_from_art: true,
            reduce_motion: false,
            show_greeting: true,
            now_endpoint: true,
            spotify_library: false,
            minimalist: false,
            lyrics_overlay: false,
            lyrics_match_song: cfg!(windows),
            lyrics_size: 32.0,
            lyrics_font: if cfg!(windows) { "Bradley Hand ITC" } else { "Bradley Hand" }.into(),
            lyrics_color: "#3d4bff".into(),
            lyrics_style: "bold".into(),
            lyrics_effect: "glow".into(),
            lyrics_position: "random".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Settings;

    #[test]
    fn old_settings_keep_defaults() {
        let s: Settings = serde_json::from_str(r#"{"globalHotkeys":true}"#).unwrap();
        assert!(s.global_hotkeys);
        assert!(!s.in_app_shortcuts && !s.launch_at_startup && !s.start_minimized && !s.reduce_motion);
        assert!(s.close_to_tray && s.autoplay_radio && s.prewarm_next && s.accent_from_art && s.show_greeting && s.now_endpoint);
        let expected = Settings { global_hotkeys: true, ..Default::default() };
        assert_eq!(serde_json::to_value(s).unwrap(), serde_json::to_value(expected).unwrap());
    }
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
