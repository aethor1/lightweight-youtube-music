//! Catalog features beyond plain browse/search: Discover
//! and editing the signed-in user's playlists.

use crate::{models::*, parse, yt::Yt};
use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};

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

/// Body for removing one row (by its setVideoId, so a song that's in the list twice loses only that row).
pub fn remove_body(entry: &str, video_id: &str) -> Option<Value> {
    let (list, set) = entry.split_once('|')?;
    Some(json!({ "playlistId": bare_id(list), "actions": [{ "setVideoId": set, "action": "ACTION_REMOVE_VIDEO", "removedVideoId": video_id }] }))
}

pub async fn remove_from_playlist(yt: &Yt, entry: &str, video_id: &str) -> Result<()> {
    let body = remove_body(entry, video_id).ok_or_else(|| anyhow!("not a playlist row"))?;
    let v = yt.post("browse/edit_playlist", body, "").await?;
    match v.get("status").and_then(Value::as_str) {
        Some("STATUS_SUCCEEDED") => Ok(()),
        s => bail!("YouTube Music didn't confirm the removal ({})", s.unwrap_or("no status")),
    }
}

/// Like, dislike or clear ("LIKE", "DISLIKE", "INDIFFERENT") a song.
pub async fn rate(yt: &Yt, video_id: &str, rating: &str) -> Result<()> {
    let endpoint = match rating {
        "LIKE" => "like/like",
        "DISLIKE" => "like/dislike",
        "INDIFFERENT" => "like/removelike",
        _ => bail!("unknown rating {rating}"),
    };
    yt.post(endpoint, json!({ "target": { "videoId": video_id } }), "").await?;
    Ok(())
}

/// The signed-in user's rating of a song, from the player's like button. Reads a few seconds behind a change.
pub async fn rating(yt: &Yt, video_id: &str) -> Result<String> {
    let v = yt.post("next", json!({ "videoId": video_id }), "").await?;
    Ok(parse::find(&v, "likeButtonRenderer").and_then(|b| b.get("likeStatus")).and_then(Value::as_str).unwrap_or("INDIFFERENT").to_string())
}

pub fn rename_body(playlist_id: &str, name: &str) -> Value {
    json!({ "playlistId": bare_id(playlist_id), "actions": [{ "action": "ACTION_SET_PLAYLIST_NAME", "playlistName": name }] })
}

pub async fn rename_playlist(yt: &Yt, playlist_id: &str, name: &str) -> Result<()> {
    let name = name.trim();
    if name.is_empty() {
        bail!("a playlist needs a name");
    }
    let v = yt.post("browse/edit_playlist", rename_body(playlist_id, name), "").await?;
    match v.get("status").and_then(Value::as_str) {
        Some("STATUS_SUCCEEDED") => Ok(()),
        s => bail!("YouTube Music didn't confirm the rename ({})", s.unwrap_or("no status")),
    }
}

pub async fn delete_playlist(yt: &Yt, playlist_id: &str) -> Result<()> {
    yt.post("playlist/delete", json!({ "playlistId": bare_id(playlist_id) }), "").await?;
    Ok(())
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
        // Same shape as the playlistEditEndpoint in fixtures/next.json.
        assert_eq!(
            remove_body("VLPL123|56B44F6D10557CC6", "5NV6Rdv1a3I").unwrap(),
            json!({ "playlistId": "PL123", "actions": [{ "setVideoId": "56B44F6D10557CC6", "action": "ACTION_REMOVE_VIDEO", "removedVideoId": "5NV6Rdv1a3I" }] })
        );
        assert!(remove_body("no-separator", "x").is_none());
        assert_eq!(rename_body("VLPL1", "Road trip"), json!({ "playlistId": "PL1", "actions": [{ "action": "ACTION_SET_PLAYLIST_NAME", "playlistName": "Road trip" }] }));
    }
}

#[cfg(test)]
mod live {
    use super::*;

    /// Ratings read back a few seconds late: wait for the expected one.
    async fn rated_soon(yt: &Yt, id: &str, want: &str) -> bool {
        for _ in 0..10 {
            if rating(yt, id).await.unwrap() == want {
                return true;
            }
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
        false
    }

    async fn rows(yt: &Yt, list: &str) -> Vec<Item> {
        for _ in 0..5 {
            let p = yt.browse(&format!("VL{list}")).await.unwrap();
            let items: Vec<Item> = p.shelves.into_iter().find(|s| s.layout == "list").map(|s| s.items).unwrap_or_default();
            if !items.is_empty() {
                return items;
            }
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
        vec![]
    }

    /// Writes to the account signed in to the app (its auth.json) and undoes all of it: likes, then
    /// dislikes, a song you haven't rated and clears it; makes a private "Music app test" playlist,
    /// removes a row, renames it and deletes it.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn like_and_remove_round_trip() {
        let dir = std::path::PathBuf::from(std::env::var("HOME").unwrap()).join("Library/Application Support/app.music.desktop");
        let yt = std::sync::Arc::new(Yt::new());
        assert!(yt.set_cookie(crate::load_cookie(&dir, "auth.json")), "app isn't signed in");

        let found = yt.search("daft punk discovery").await.unwrap();
        let songs: Vec<Item> = found.shelves.into_iter().flat_map(|s| s.items).filter(|i| i.kind == Kind::Song).collect();
        let mut song = None;
        for s in &songs {
            if rating(&yt, &s.id).await.unwrap() == "INDIFFERENT" {
                song = Some(s.clone());
                break;
            }
        }
        let song = song.expect("every candidate is already rated");
        for r in ["LIKE", "DISLIKE"] {
            rate(&yt, &song.id, r).await.unwrap();
            let stuck = rated_soon(&yt, &song.id, r).await;
            rate(&yt, &song.id, "INDIFFERENT").await.unwrap(); // undo before asserting: a failure leaves nothing behind
            assert!(stuck, "{r} didn't stick");
            assert!(rated_soon(&yt, &song.id, "INDIFFERENT").await, "clearing {r} didn't stick");
            eprintln!("{r} then cleared: {} ({})", song.title, song.id);
        }

        let ids = vec![songs[0].id.clone(), songs[1].id.clone()];
        let list = create_playlist(&yt, "Music app test", &ids).await.unwrap();
        let (yt2, list2) = (yt.clone(), list.clone());
        let result = async move {
            let (yt, list) = (&*yt2, &list2);
            let before = rows(yt, list).await;
            assert_eq!(before.len(), 2, "scratch playlist rows: {before:?}");
            let owned = my_playlists(yt).await.unwrap().iter().any(|p| p.playlist_id.as_deref() == Some(list.as_str()));
            eprintln!("my_playlists lists the scratch playlist as editable: {owned}");
            let row = &before[0];
            eprintln!("removing row {:?} {}", row.entry, row.title);
            remove_from_playlist(yt, row.entry.as_deref().unwrap(), &row.id).await.unwrap();
            // Like likes, the playlist reads back a few seconds late.
            let mut after = vec![];
            for _ in 0..10 {
                after = rows(yt, list).await;
                if after.len() == 1 {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            }
            assert_eq!(after.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), [before[1].id.as_str()]);
            eprintln!("row removed; left: {}", after[0].title);
            rename_playlist(yt, list, "Music app test (renamed)").await.unwrap();
            let mut title = String::new();
            for _ in 0..10 {
                title = my_playlists(yt).await.unwrap().into_iter().find(|p| p.playlist_id.as_deref() == Some(list.as_str())).map(|p| p.title).unwrap_or_default();
                if title.ends_with("(renamed)") {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            }
            assert_eq!(title, "Music app test (renamed)");
            eprintln!("renamed to: {title}");
        };
        // Always delete the scratch playlist, even when a check above failed.
        let outcome = tokio::spawn(result).await;
        let del = delete_playlist(&yt, &list).await;
        eprintln!("deleted scratch playlist: {}", del.is_ok());
        let mut gone = false;
        for _ in 0..10 {
            gone = !my_playlists(&yt).await.unwrap().iter().any(|p| p.playlist_id.as_deref() == Some(list.as_str()));
            if gone {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
        assert!(gone, "scratch playlist still listed");
        outcome.unwrap();
    }
}
