//! Catalog features beyond plain browse/search: home chips, Discover,
//! and editing the signed-in user's playlists.

use crate::{models::*, yt::Yt};
use anyhow::{bail, Result};

/// Home feed. `params` comes from a `Chip` to filter by mood.
pub async fn home(yt: &Yt, params: Option<&str>) -> Result<Page> {
    let _ = params;
    yt.browse("FEmusic_home").await
}

/// Discover: new releases, charts, moods & genres (Kind::Category items).
pub async fn discover(yt: &Yt) -> Result<Page> {
    let _ = yt;
    bail!("not implemented")
}

/// Playlists the signed-in user owns (targets for "Add to playlist").
pub async fn my_playlists(yt: &Yt) -> Result<Vec<Item>> {
    let _ = yt;
    bail!("not implemented")
}

/// Creates a playlist on the user's account; returns its playlistId (no "VL").
pub async fn create_playlist(yt: &Yt, title: &str, video_ids: &[String]) -> Result<String> {
    let _ = (yt, title, video_ids);
    bail!("not implemented")
}

pub async fn add_to_playlist(yt: &Yt, playlist_id: &str, video_ids: &[String]) -> Result<()> {
    let _ = (yt, playlist_id, video_ids);
    bail!("not implemented")
}
