//! Catalog features beyond plain browse/search: home chips, Discover,
//! and editing the signed-in user's playlists.

use crate::{models::*, parse, yt::Yt};
use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};

/// Home feed. `params` comes from a `Chip` to filter by mood.
pub async fn home(yt: &Yt, params: Option<&str>) -> Result<Page> {
    yt.browse_with("FEmusic_home", params).await
}

/// Discover: new releases, charts, moods & genres (Kind::Category items).
/// Explore already carries the mood tiles; if it ever stops, append the
/// dedicated moods & genres page.
pub async fn discover(yt: &Yt) -> Result<Page> {
    let mut page = yt.browse("FEmusic_explore").await?;
    let has_moods = page.shelves.iter().flat_map(|s| &s.items).any(|i| i.kind == Kind::Category && i.id.contains('|'));
    if !has_moods {
        if let Ok(m) = yt.browse("FEmusic_moods_and_genres").await {
            page.shelves.extend(m.shelves);
        }
    }
    Ok(page)
}

/// Playlists the signed-in user can edit (targets for "Add to playlist").
/// Items are Kind::Playlist with `id` = browseId ("VL...") and `playlist_id`
/// = the bare playlist id.
pub async fn my_playlists(yt: &Yt) -> Result<Vec<Item>> {
    let v = yt.post("browse", json!({ "browseId": "FEmusic_liked_playlists" }), "").await?;
    Ok(editable_playlists(&v))
}

/// Heuristic: the library lists owned *and* saved playlists. An owned
/// playlist's overflow menu has an edit/delete action (a `deletePlaylistEndpoint`,
/// or an item with a DELETE/EDIT icon or "Delete"/"Edit" text); a saved one only
/// offers "Remove from library". Excluded: Liked music (LM), Episodes for later
/// (SE), and the "New playlist" tile (no browse endpoint, so it never parses).
pub fn editable_playlists(v: &Value) -> Vec<Item> {
    let mut rows = vec![];
    collect(v, "musicTwoRowItemRenderer", &mut rows);
    let mut seen = std::collections::HashSet::new();
    rows.into_iter()
        .filter(|r| is_editable(r))
        .filter_map(parse::two_row_item)
        .filter(|i| i.kind == Kind::Playlist)
        .filter(|i| !matches!(bare_id(&i.id), "LM" | "SE" | "RDPN"))
        .filter(|i| seen.insert(i.id.clone()))
        .map(|mut i| {
            i.playlist_id = Some(bare_id(&i.id).to_string());
            i
        })
        .collect()
}

fn bare_id(id: &str) -> &str {
    id.strip_prefix("VL").unwrap_or(id)
}

fn collect<'a>(v: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                if k == key {
                    out.push(x);
                } else {
                    collect(x, key, out);
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|x| collect(x, key, out)),
        _ => {}
    }
}

fn is_editable(r: &Value) -> bool {
    let Some(menu) = r.get("menu") else { return false };
    if parse::find(menu, "deletePlaylistEndpoint").is_some() {
        return true;
    }
    let mut items = vec![];
    for k in ["menuNavigationItemRenderer", "menuServiceItemRenderer"] {
        collect(menu, k, &mut items);
    }
    items.iter().any(|it| {
        let icon = it.pointer("/icon/iconType").and_then(Value::as_str).unwrap_or("");
        let t = it.get("text").map(parse::text).unwrap_or_default().to_lowercase();
        matches!(icon, "DELETE" | "EDIT") || t.starts_with("delete") || t.starts_with("edit playlist")
    })
}

pub fn create_body(title: &str, video_ids: &[String]) -> Value {
    json!({ "title": title, "description": "", "privacyStatus": "PRIVATE", "videoIds": video_ids })
}

pub fn add_body(playlist_id: &str, video_ids: &[String]) -> Value {
    let actions: Vec<Value> = video_ids
        .iter()
        .map(|id| json!({ "action": "ACTION_ADD_VIDEO", "addedVideoId": id, "dedupeOption": "DEDUPE_OPTION_SKIP" }))
        .collect();
    json!({ "playlistId": bare_id(playlist_id), "actions": actions })
}

/// Creates a playlist on the user's account; returns its playlistId (no "VL").
pub async fn create_playlist(yt: &Yt, title: &str, video_ids: &[String]) -> Result<String> {
    let v = yt.post("playlist/create", create_body(title, video_ids), "").await?;
    v.get("playlistId")
        .and_then(Value::as_str)
        .map(|s| bare_id(s).to_string())
        .ok_or_else(|| anyhow!("YouTube Music did not return a playlist id"))
}

pub async fn add_to_playlist(yt: &Yt, playlist_id: &str, video_ids: &[String]) -> Result<()> {
    if video_ids.is_empty() {
        return Ok(());
    }
    let v = yt.post("browse/edit_playlist", add_body(playlist_id, video_ids), "").await?;
    match v.get("status").and_then(Value::as_str) {
        Some("STATUS_SUCCEEDED") | None => Ok(()),
        Some(s) => bail!("couldn't add to playlist ({s})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile(id: &str, title: &str, menu: Value) -> Value {
        json!({ "musicTwoRowItemRenderer": {
            "title": { "runs": [{ "text": title, "navigationEndpoint": { "browseEndpoint": { "browseId": id,
                "browseEndpointContextSupportedConfigs": { "browseEndpointContextMusicConfig": { "pageType": "MUSIC_PAGE_TYPE_PLAYLIST" } } } } }] },
            "navigationEndpoint": { "browseEndpoint": { "browseId": id,
                "browseEndpointContextSupportedConfigs": { "browseEndpointContextMusicConfig": { "pageType": "MUSIC_PAGE_TYPE_PLAYLIST" } } } },
            "menu": menu } })
    }

    #[test]
    fn filters_playlists() {
        let owned = json!({ "menuRenderer": { "items": [
            { "menuNavigationItemRenderer": { "text": { "runs": [{ "text": "Play next" }] }, "icon": { "iconType": "QUEUE_PLAY_NEXT" } } },
            { "menuServiceItemRenderer": { "text": { "runs": [{ "text": "Delete playlist" }] }, "icon": { "iconType": "DELETE" } } } ] } });
        let owned2 = json!({ "menuRenderer": { "items": [
            { "menuServiceItemRenderer": { "serviceEndpoint": { "deletePlaylistEndpoint": { "playlistId": "PLb" } } } } ] } });
        let saved = json!({ "menuRenderer": { "items": [
            { "toggleMenuServiceItemRenderer": { "defaultText": { "runs": [{ "text": "Remove from library" }] } } } ] } });
        let v = json!({ "contents": { "gridRenderer": { "items": [
            { "musicTwoRowItemRenderer": { "title": { "runs": [{ "text": "New playlist" }] } } },
            tile("VLLM", "Liked music", owned.clone()),
            tile("VLSE", "Episodes for later", owned.clone()),
            tile("VLPLa", "Mine", owned),
            tile("VLPLb", "Mine too", owned2.clone()),
            tile("VLPLb", "Mine too (dup)", owned2),
            tile("VLPLc", "Someone else's", saved),
            tile("VLPLd", "No menu", Value::Null),
        ] } } });
        let got = editable_playlists(&v);
        let ids: Vec<&str> = got.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, ["VLPLa", "VLPLb"]);
        assert_eq!(got[0].playlist_id.as_deref(), Some("PLa"));
    }

    #[test]
    fn bodies() {
        let ids = vec!["a".to_string(), "b".to_string()];
        assert_eq!(create_body("T", &ids), json!({ "title": "T", "description": "", "privacyStatus": "PRIVATE", "videoIds": ["a", "b"] }));
        let b = add_body("VLPL123", &ids);
        assert_eq!(b["playlistId"], "PL123");
        assert_eq!(b["actions"].as_array().unwrap().len(), 2);
        assert_eq!(b["actions"][1], json!({ "action": "ACTION_ADD_VIDEO", "addedVideoId": "b", "dedupeOption": "DEDUPE_OPTION_SKIP" }));
        assert_eq!(add_body("PL123", &[])["playlistId"], "PL123");
    }
}
