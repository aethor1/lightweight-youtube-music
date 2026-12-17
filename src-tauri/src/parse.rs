//! Turns raw InnerTube JSON into our models. Deliberately structural rather than
//! path-exact: YouTube Music reshuffles wrappers often, but the leaf renderers
//! (musicResponsiveListItemRenderer, musicTwoRowItemRenderer, ...) stay stable.

use crate::models::*;
use serde_json::Value;

const SKIP_KEYS: &[&str] = &[
    "frameworkUpdates",
    "responseContext",
    "menu",
    "chipCloudRenderer",
    "header",
    "trackingParams",
    "musicResponsiveHeaderRenderer",
    "musicImmersiveHeaderRenderer",
    "musicDetailHeaderRenderer",
    "musicVisualHeaderRenderer",
];

pub fn text(v: &Value) -> String {
    if let Some(s) = v.get("simpleText").and_then(Value::as_str) {
        return s.to_string();
    }
    if let Some(s) = v.get("content").and_then(Value::as_str) {
        return s.to_string();
    }
    runs(v).iter().filter_map(|r| r.get("text").and_then(Value::as_str)).collect()
}

fn runs(v: &Value) -> Vec<&Value> {
    v.get("runs").and_then(Value::as_array).map(|a| a.iter().collect()).unwrap_or_default()
}

fn s(v: &Value, path: &[&str]) -> Option<String> {
    let mut cur = v;
    for p in path {
        cur = cur.get(*p)?;
    }
    cur.as_str().map(str::to_string)
}

/// Depth-first search for the first value stored under `key`.
pub fn find<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => {
            if let Some(x) = m.get(key) {
                return Some(x);
            }
            m.values().find_map(|x| find(x, key))
        }
        Value::Array(a) => a.iter().find_map(|x| find(x, key)),
        _ => None,
    }
}

pub fn thumb(v: &Value) -> Option<String> {
    let arr = find(v, "thumbnails")?.as_array()?;
    let best = arr.iter().max_by_key(|t| t.get("width").and_then(Value::as_u64).unwrap_or(0))?;
    let url = best.get("url")?.as_str()?;
    Some(if url.starts_with("//") { format!("https:{url}") } else { url.to_string() })
}

fn page_type(endpoint: &Value) -> Option<&str> {
    endpoint
        .pointer("/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType")
        .and_then(Value::as_str)
}

fn kind_for_page(pt: &str) -> Kind {
    match pt {
        "MUSIC_PAGE_TYPE_ALBUM" | "MUSIC_PAGE_TYPE_AUDIOBOOK" => Kind::Album,
        "MUSIC_PAGE_TYPE_PLAYLIST" | "MUSIC_PAGE_TYPE_PODCAST_SHOW_DETAIL_PAGE" => Kind::Playlist,
        "MUSIC_PAGE_TYPE_ARTIST" | "MUSIC_PAGE_TYPE_USER_CHANNEL" | "MUSIC_PAGE_TYPE_LIBRARY_ARTIST" => {
            Kind::Artist
        }
        _ => Kind::Unknown,
    }
}

fn kind_for_video(mvt: Option<&str>) -> Kind {
    match mvt {
        Some("MUSIC_VIDEO_TYPE_OMV") | Some("MUSIC_VIDEO_TYPE_UGC") | Some("MUSIC_VIDEO_TYPE_OFFICIAL_SOURCE_MUSIC") => {
            Kind::Video
        }
        _ => Kind::Song,
    }
}

pub fn parse_duration(t: &str) -> Option<u32> {
    let t = t.trim();
    if t.is_empty() || !t.contains(':') || !t.chars().all(|c| c.is_ascii_digit() || c == ':') {
        return None;
    }
    t.split(':').try_fold(0u32, |acc, p| p.parse::<u32>().ok().map(|n| acc * 60 + n))
}

/// Pull artists / album / duration out of a run list.
fn scan_runs(rs: &[&Value], item: &mut Item) {
    for r in rs {
        let t = r.get("text").and_then(Value::as_str).unwrap_or("");
        if let Some(be) = r.pointer("/navigationEndpoint/browseEndpoint") {
            let id = be.get("browseId").and_then(Value::as_str).map(str::to_string);
            match page_type(be).map(kind_for_page) {
                Some(Kind::Artist) => item.artists.push(Link { name: t.into(), id }),
                Some(Kind::Album) => item.album = Some(Link { name: t.into(), id }),
                _ => {}
            }
        } else if item.duration.is_none() {
            item.duration = parse_duration(t);
        }
    }
}

const TYPE_WORDS: &[&str] = &["Song", "Video", "Album", "Single", "EP", "Playlist", "Artist", "Episode", "Podcast", "Profile"];

/// When the API gives artist names without links (common for songs), take the
/// first segment that isn't a type label like "Song".
fn fallback_artist(rs: &[&Value], item: &mut Item) {
    if !item.artists.is_empty() || !item.kind.playable() {
        return;
    }
    let joined: String = rs.iter().filter_map(|r| r.get("text").and_then(Value::as_str)).collect();
    for seg in joined.split(" • ") {
        let seg = seg.trim();
        let stat = seg.chars().any(|c| c.is_ascii_digit())
            && ["plays", "views", "likes", "subscribers", "listeners", "audience", "songs", "tracks"]
                .iter()
                .any(|w| seg.ends_with(w));
        if seg.is_empty() || stat || TYPE_WORDS.contains(&seg) || parse_duration(seg).is_some() {
            continue;
        }
        item.artists.push(Link { name: seg.into(), id: None });
        return;
    }
}

fn clean_subtitle(rs: &[&Value]) -> String {
    let joined: String = rs.iter().filter_map(|r| r.get("text").and_then(Value::as_str)).collect();
    joined
        .split(" • ")
        .map(str::trim)
        .filter(|seg| !seg.is_empty() && parse_duration(seg).is_none())
        .collect::<Vec<_>>()
        .join(" • ")
}

fn overlay_playlist(v: &Value) -> Option<String> {
    find(v, "watchPlaylistEndpoint")
        .and_then(|w| w.get("playlistId"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

pub fn responsive_item(r: &Value) -> Option<Item> {
    let cols: Vec<&Value> = r
        .get("flexColumns")?
        .as_array()?
        .iter()
        .filter_map(|c| c.get("musicResponsiveListItemFlexColumnRenderer").and_then(|c| c.get("text")))
        .collect();
    let first = cols.first()?;
    let mut item = Item { title: text(first), ..Default::default() };

    let video_id = s(r, &["playlistItemData", "videoId"])
        .or_else(|| find(r.get("overlay").unwrap_or(&Value::Null), "watchEndpoint").and_then(|w| s(w, &["videoId"])))
        .or_else(|| runs(first).first().and_then(|x| x.pointer("/navigationEndpoint/watchEndpoint/videoId")).and_then(Value::as_str).map(str::to_string));

    let mvt = find(r, "musicVideoType").and_then(Value::as_str);
    if let Some(id) = video_id {
        item.kind = kind_for_video(mvt);
        item.id = id;
    } else if let Some(be) = r.pointer("/navigationEndpoint/browseEndpoint") {
        item.id = be.get("browseId")?.as_str()?.to_string();
        item.kind = page_type(be).map(kind_for_page).unwrap_or_default();
        item.playlist_id = overlay_playlist(r);
    } else {
        return None;
    }

    let rest: Vec<&Value> = cols[1..].iter().flat_map(|c| {
        let mut v = runs(c);
        v.push(&*SEP);
        v
    }).collect();
    scan_runs(&rest, &mut item);
    fallback_artist(&rest, &mut item);
    item.subtitle = clean_subtitle(&rest);

    if let Some(fixed) = r.pointer("/fixedColumns/0/musicResponsiveListItemFixedColumnRenderer/text") {
        if let Some(d) = parse_duration(&text(fixed)) {
            item.duration = Some(d);
        }
    }
    item.thumb = r.get("thumbnail").and_then(thumb);
    // "INDIFFERENT" isn't trusted: signed out, every song reads that way.
    item.rating = find(r.get("menu").unwrap_or(&Value::Null), "likeStatus").and_then(Value::as_str).filter(|l| *l != "INDIFFERENT").map(str::to_string);
    let set = s(r, &["playlistItemData", "playlistSetVideoId"]);
    let list = find(r.get("overlay").unwrap_or(&Value::Null), "watchEndpoint").and_then(|w| s(w, &["playlistId"]));
    item.entry = list.zip(set).map(|(l, s)| format!("{l}|{s}"));
    Some(item)
}

static SEP: std::sync::LazyLock<Value> = std::sync::LazyLock::new(|| serde_json::json!({ "text": " • " }));

pub fn two_row_item(r: &Value) -> Option<Item> {
    let title = r.get("title")?;
    let mut item = Item { title: text(title), ..Default::default() };
    let nav = r.get("navigationEndpoint").or_else(|| runs(title).first().and_then(|x| x.get("navigationEndpoint")))?;
    if let Some(we) = nav.get("watchEndpoint") {
        item.id = s(we, &["videoId"])?;
        item.kind = kind_for_video(find(we, "musicVideoType").and_then(Value::as_str));
    } else if let Some(be) = nav.get("browseEndpoint") {
        item.id = s(be, &["browseId"])?;
        item.kind = page_type(be).map(kind_for_page).unwrap_or_default();
        item.playlist_id = overlay_playlist(r.get("thumbnailOverlay").unwrap_or(&Value::Null));
    } else {
        return None;
    }
    if let Some(sub) = r.get("subtitle") {
        let rs = runs(sub);
        scan_runs(&rs, &mut item);
        fallback_artist(&rs, &mut item);
        item.subtitle = clean_subtitle(&rs);
    }
    item.thumb = r.get("thumbnailRenderer").and_then(thumb);
    Some(item)
}

pub fn panel_item(r: &Value) -> Option<Item> {
    let r = r.pointer("/primaryRenderer/playlistPanelVideoRenderer").unwrap_or(r);
    let id = s(r, &["videoId"])?;
    let mut item = Item {
        id,
        title: text(r.get("title")?),
        kind: kind_for_video(find(r, "musicVideoType").and_then(Value::as_str)),
        ..Default::default()
    };
    if let Some(by) = r.get("longBylineText") {
        let rs = runs(by);
        scan_runs(&rs, &mut item);
        fallback_artist(&rs, &mut item);
        item.subtitle = clean_subtitle(&rs);
    }
    menu_links(r, &mut item);
    item.duration = r.get("lengthText").map(text).as_deref().and_then(parse_duration);
    item.thumb = r.get("thumbnail").and_then(thumb);
    Some(item)
}

/// The byline usually carries album/artist ids, but not always (e.g. video
/// seeds). The row menu's "Go to album" / "Go to artist" entries fill the gaps.
fn menu_links(r: &Value, item: &mut Item) {
    let Some(items) = r.pointer("/menu/menuRenderer/items").and_then(Value::as_array) else { return };
    for e in items {
        let Some(be) = e.pointer("/menuNavigationItemRenderer/navigationEndpoint/browseEndpoint") else { continue };
        let Some(id) = s(be, &["browseId"]) else { continue };
        match page_type(be) {
            Some("MUSIC_PAGE_TYPE_ALBUM") if item.album.is_none() => {
                item.album = Some(Link { name: String::new(), id: Some(id) });
            }
            Some("MUSIC_PAGE_TYPE_ARTIST") => {
                if let Some(a) = item.artists.iter_mut().find(|a| a.id.is_none()) {
                    a.id = Some(id);
                }
            }
            _ => {}
        }
    }
}

/// Mood/genre/section tile (`musicNavigationButtonRenderer`) -> `Kind::Category`.
/// `id` is `browseId` or `browseId|params`. `subtitle` carries the tile color as
/// "#rrggbb" (from `solid.leftStripeColor`, an ARGB integer; alpha dropped), or
/// is empty when the tile has no color. `thumb` is always None.
fn nav_button_item(r: &Value) -> Option<Item> {
    let be = r.pointer("/clickCommand/browseEndpoint")?;
    let browse = s(be, &["browseId"])?;
    let id = match s(be, &["params"]) {
        Some(p) if !p.is_empty() => format!("{browse}|{p}"),
        _ => browse,
    };
    let subtitle = r
        .pointer("/solid/leftStripeColor")
        .and_then(Value::as_u64)
        .map(|c| format!("#{:06x}", c & 0xFF_FFFF))
        .unwrap_or_default();
    Some(Item { kind: Kind::Category, id, title: text(r.get("buttonText")?), subtitle, ..Default::default() })
}

/// Home mood chips: chipCloudRenderer -> chipCloudChipRenderer.
fn chips(v: &Value) -> Vec<Chip> {
    let Some(arr) = find(v, "chipCloudRenderer").and_then(|c| c.get("chips")).and_then(Value::as_array) else {
        return vec![];
    };
    arr.iter()
        .filter_map(|c| {
            let c = c.get("chipCloudChipRenderer")?;
            let params = s(c, &["navigationEndpoint", "browseEndpoint", "params"])?;
            Some(Chip { title: text(c.get("text")?), params })
        })
        .collect()
}

fn card_item(r: &Value) -> Option<Item> {
    let title = r.get("title")?;
    let first = runs(title).into_iter().next()?;
    let nav = first.get("navigationEndpoint").or_else(|| r.get("onTap"))?;
    let mut item = Item { title: text(title), ..Default::default() };
    if let Some(we) = nav.get("watchEndpoint") {
        item.id = s(we, &["videoId"])?;
        item.kind = kind_for_video(find(we, "musicVideoType").and_then(Value::as_str));
    } else if let Some(be) = nav.get("browseEndpoint") {
        item.id = s(be, &["browseId"])?;
        item.kind = page_type(be).map(kind_for_page).unwrap_or_default();
    } else {
        return None;
    }
    if let Some(sub) = r.get("subtitle") {
        let rs = runs(sub);
        scan_runs(&rs, &mut item);
        fallback_artist(&rs, &mut item);
        item.subtitle = clean_subtitle(&rs);
    }
    item.thumb = r.get("thumbnail").and_then(thumb);
    Some(item)
}

fn item_from(key: &str, v: &Value) -> Option<Item> {
    let it = match key {
        "musicResponsiveListItemRenderer" => responsive_item(v),
        "musicTwoRowItemRenderer" => two_row_item(v),
        "playlistPanelVideoRenderer" | "playlistPanelVideoWrapperRenderer" => panel_item(v),
        "musicNavigationButtonRenderer" => nav_button_item(v),
        _ => None,
    }?;
    (it.kind != Kind::Unknown).then_some(it)
}

fn continuation_of(v: &Value) -> Option<String> {
    if let Some(t) = find(v, "nextContinuationData").and_then(|n| s(n, &["continuation"])) {
        return Some(format!("old:{t}"));
    }
    find(v, "continuationItemRenderer")
        .and_then(|c| find(c, "continuationCommand"))
        .and_then(|c| s(c, &["token"]))
        .map(|t| format!("new:{t}"))
}

fn items_of(arr: Option<&Value>) -> Vec<Item> {
    arr.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|e| e.as_object()?.iter().next().and_then(|(k, v)| item_from(k, v)))
                .collect()
        })
        .unwrap_or_default()
}

fn layout_for(items: &[Item], default: &str) -> String {
    if !items.is_empty() && items.iter().all(|i| i.kind.playable()) {
        "list".into()
    } else {
        default.into()
    }
}

#[derive(Default)]
struct Walk {
    shelves: Vec<Shelf>,
    loose: Vec<Item>,
    top: Option<Shelf>,
}

impl Walk {
    fn visit(&mut self, v: &Value) {
        match v {
            Value::Array(a) => a.iter().for_each(|x| self.visit(x)),
            Value::Object(m) => {
                for (k, x) in m {
                    if SKIP_KEYS.contains(&k.as_str()) {
                        continue;
                    }
                    match k.as_str() {
                        "musicShelfRenderer" | "musicPlaylistShelfRenderer" => {
                            let items = items_of(x.get("contents"));
                            if items.is_empty() {
                                continue;
                            }
                            self.shelves.push(Shelf {
                                title: x.get("title").map(text).unwrap_or_default(),
                                layout: layout_for(&items, "grid"),
                                continuation: continuation_of(x.get("continuations").unwrap_or(&Value::Null))
                                    .or_else(|| continuation_of(x.get("contents").unwrap_or(&Value::Null))),
                                items,
                            });
                        }
                        "musicCarouselShelfRenderer" => {
                            let items = items_of(x.get("contents"));
                            if items.is_empty() {
                                continue;
                            }
                            let title = x
                                .pointer("/header/musicCarouselShelfBasicHeaderRenderer/title")
                                .map(text)
                                .unwrap_or_default();
                            // Carousels of song rows ("Quick picks") render as lists;
                            // carousels of two-row cards render as grids even when they're songs.
                            let rows = x
                                .get("contents")
                                .and_then(Value::as_array)
                                .and_then(|a| a.first())
                                .map(|f| f.get("musicResponsiveListItemRenderer").is_some())
                                .unwrap_or(false);
                            self.shelves.push(Shelf {
                                title,
                                layout: if rows { "list".into() } else { "grid".into() },
                                items,
                                continuation: None,
                            });
                        }
                        "gridRenderer" => {
                            let items = items_of(x.get("items"));
                            if items.is_empty() {
                                continue;
                            }
                            self.shelves.push(Shelf {
                                title: x.pointer("/header/gridHeaderRenderer/title").map(text).unwrap_or_default(),
                                layout: "grid".into(),
                                continuation: continuation_of(x.get("continuations").unwrap_or(&Value::Null))
                                    .or_else(|| continuation_of(x.get("items").unwrap_or(&Value::Null))),
                                items,
                            });
                        }
                        "musicCardShelfRenderer" => {
                            let mut items: Vec<Item> = card_item(x).into_iter().collect();
                            items.extend(items_of(x.get("contents")));
                            if !items.is_empty() {
                                self.top = Some(Shelf { title: "Top result".into(), layout: "top".into(), items, continuation: None });
                            }
                        }
                        "musicResponsiveListItemRenderer" | "musicTwoRowItemRenderer" | "playlistPanelVideoRenderer"
                        | "playlistPanelVideoWrapperRenderer" => {
                            if let Some(it) = item_from(k, x) {
                                self.loose.push(it);
                            }
                        }
                        _ => self.visit(x),
                    }
                }
            }
            _ => {}
        }
    }

    /// Search results now arrive as a flat list of single-item sections; group them.
    fn group_loose(&mut self) {
        let loose = std::mem::take(&mut self.loose);
        let order = [
            (Kind::Song, "Songs"),
            (Kind::Album, "Albums"),
            (Kind::Artist, "Artists"),
            (Kind::Playlist, "Playlists"),
            (Kind::Video, "Videos"),
        ];
        for (kind, title) in order {
            let items: Vec<Item> = loose.iter().filter(|i| i.kind == kind).cloned().collect();
            if !items.is_empty() {
                self.shelves.push(Shelf {
                    title: title.into(),
                    layout: if kind.playable() { "list".into() } else { "grid".into() },
                    items,
                    continuation: None,
                });
            }
        }
    }
}

pub fn header(v: &Value) -> Option<Header> {
    let keys = [
        "musicResponsiveHeaderRenderer",
        "musicImmersiveHeaderRenderer",
        "musicDetailHeaderRenderer",
        "musicVisualHeaderRenderer",
        "musicEditablePlaylistDetailHeaderRenderer",
    ];
    let h = keys.iter().find_map(|k| find(v, k))?;
    let h = h.pointer("/header/musicResponsiveHeaderRenderer").unwrap_or(h);
    let mut out = Header {
        title: h.get("title").map(text).unwrap_or_default(),
        subtitle: h.get("subtitle").map(text).unwrap_or_default(),
        second_subtitle: h.get("secondSubtitle").map(text).unwrap_or_default(),
        description: h
            .get("description")
            .map(|d| d.pointer("/musicDescriptionShelfRenderer/description").map(text).unwrap_or_else(|| text(d)))
            .unwrap_or_default(),
        thumb: h.get("thumbnail").and_then(thumb).or_else(|| h.get("foregroundThumbnail").and_then(thumb)),
        artists: vec![],
    };
    if let Some(st) = h.get("straplineTextOne") {
        let mut tmp = Item::default();
        scan_runs(&runs(st), &mut tmp);
        out.artists = tmp.artists;
        if out.artists.is_empty() {
            let t = text(st);
            if !t.is_empty() {
                out.artists.push(Link { name: t, id: None });
            }
        }
    }
    Some(out)
}

pub fn page(v: &Value) -> Page {
    let mut w = Walk::default();
    w.visit(v.get("contents").unwrap_or(v));
    // continuation responses
    for key in ["continuationContents", "onResponseReceivedActions"] {
        if let Some(c) = v.get(key) {
            w.visit(c);
        }
    }
    let had_shelves = !w.shelves.is_empty();
    w.group_loose();
    let mut p = Page { header: header(v), chips: chips(v), ..Default::default() };
    if let Some(top) = w.top.take() {
        p.shelves.push(top);
    }
    p.shelves.extend(w.shelves);

    // Page-level continuation (home feed) lives on the sectionListRenderer.
    if let Some(sl) = find(v, "sectionListRenderer") {
        p.continuation = sl.get("continuations").and_then(continuation_of);
    }
    if let Some(sc) = find(v, "sectionListContinuation") {
        p.continuation = sc.get("continuations").and_then(continuation_of);
    }
    // Loose-item continuations (playlist pages via appendContinuationItemsAction)
    if !had_shelves && p.shelves.len() == 1 && p.shelves[0].continuation.is_none() {
        p.shelves[0].continuation = continuation_of(v.get("onResponseReceivedActions").unwrap_or(&Value::Null))
            .or_else(|| continuation_of(v.get("continuationContents").unwrap_or(&Value::Null)));
    }

    // Album tracks come without art or album link; inherit from the header.
    if let Some(h) = &p.header {
        for sh in &mut p.shelves {
            for it in &mut sh.items {
                if it.kind.playable() {
                    if it.thumb.is_none() {
                        it.thumb = h.thumb.clone();
                    }
                    if it.artists.is_empty() {
                        it.artists = h.artists.clone();
                    }
                }
            }
        }
    }
    p
}

/// Queue items from a `next` response.
pub fn queue(v: &Value) -> Vec<Item> {
    find(v, "playlistPanelRenderer")
        .map(|p| items_of(p.get("contents")))
        .unwrap_or_default()
}

pub fn lyrics_browse_id(v: &Value) -> Option<String> {
    let tabs = find(v, "watchNextTabbedResultsRenderer")?.get("tabs")?.as_array()?;
    tabs.iter().find_map(|t| {
        let be = t.pointer("/tabRenderer/endpoint/browseEndpoint")?;
        (page_type(be) == Some("MUSIC_PAGE_TYPE_TRACK_LYRICS")).then(|| s(be, &["browseId"]))?
    })
}

pub fn static_lyrics(v: &Value) -> Option<String> {
    let d = find(v, "musicDescriptionShelfRenderer")?;
    let t = text(d.get("description")?);
    (!t.trim().is_empty()).then_some(t)
}

pub fn account(v: &Value) -> Option<Account> {
    let h = find(v, "activeAccountHeaderRenderer")?;
    Some(Account {
        name: h.get("accountName").map(text).unwrap_or_default(),
        handle: h.get("channelHandle").map(text).unwrap_or_default(),
        photo: h.get("accountPhoto").and_then(thumb),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(name: &str) -> Value {
        let p = format!("{}/fixtures/{name}.json", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
    }

    fn summary(p: &Page) {
        for sh in &p.shelves {
            eprintln!("[{}] {} ({}) cont={}", sh.layout, sh.title, sh.items.len(), sh.continuation.is_some());
            for it in sh.items.iter().take(3) {
                eprintln!("   {:?} {} | {} | {:?} | {:?} | {:?}", it.kind, it.title, it.id, it.artists.iter().map(|a| &a.name).collect::<Vec<_>>(), it.album.as_ref().map(|a| &a.name), it.duration);
            }
        }
    }

    #[test]
    fn search_unfiltered() {
        let p = page(&load("search"));
        summary(&p);
        assert_eq!(p.shelves[0].layout, "top");
        assert!(p.shelves.iter().any(|s| s.title == "Songs"));
    }

    #[test]
    fn search_songs() {
        let p = page(&load("search_songs"));
        summary(&p);
        let s = &p.shelves[0];
        assert_eq!(s.items[0].id, "4D7u5KF7SP8");
        assert_eq!(s.items[0].kind, Kind::Song);
        assert_eq!(s.items[0].artists.len(), 3);
        assert_eq!(s.items[0].album.as_ref().unwrap().name, "Random Access Memories");
        assert_eq!(s.items[0].duration, Some(370));
        assert!(s.continuation.is_some());
    }

    #[test]
    fn home() {
        let p = page(&load("home"));
        summary(&p);
        assert!(p.shelves.len() >= 2);
        assert!(p.continuation.is_some());
    }

    #[test]
    fn album() {
        let p = page(&load("album"));
        summary(&p);
        let h = p.header.as_ref().unwrap();
        assert_eq!(h.title, "Random Access Memories");
        assert_eq!(h.artists[0].name, "Daft Punk");
        assert_eq!(p.shelves[0].items.len(), 13);
        assert!(p.shelves[0].items[0].thumb.is_some());
    }

    #[test]
    fn artist() {
        let p = page(&load("artist"));
        summary(&p);
        assert_eq!(p.header.as_ref().unwrap().title, "Daft Punk");
        assert!(p.shelves.iter().any(|s| s.title == "Albums"));
    }

    #[test]
    fn playlist() {
        let p = page(&load("playlist"));
        summary(&p);
        assert_eq!(p.shelves[0].items.len(), 89);
        let first = &p.shelves[0].items[0];
        assert_eq!(first.entry.as_deref(), Some("RDCLAK5uy_kOeihDkxwRjMxrIyvzrY3K-iUiWeaxZhY|56B44F6D10557CC6"));
        assert_eq!(first.rating, None); // signed-out fixture: "INDIFFERENT" isn't trusted
    }

    #[test]
    fn home_chips() {
        let p = page(&load("home_chips"));
        let t: Vec<&str> = p.chips.iter().map(|c| c.title.as_str()).collect();
        for want in ["Energize", "Relax", "Feel good", "Commute", "Focus", "Romance", "Sad"] {
            assert!(t.contains(&want), "missing chip {want}: {t:?}");
        }
        assert!(p.chips.iter().all(|c| !c.params.is_empty()));
        assert!(p.shelves.iter().all(|s| s.title != "Energize"));
        assert!(!p.shelves.is_empty());
        let m = page(&load("home_mood"));
        assert!(!m.shelves.is_empty());
    }

    #[test]
    fn discover_tiles() {
        let p = page(&load("explore"));
        summary(&p);
        let tiles: Vec<&Item> = p.shelves.iter().flat_map(|s| &s.items).filter(|i| i.kind == Kind::Category).collect();
        assert!(tiles.len() >= 6);
        let t = tiles.iter().find(|i| i.id.starts_with("FEmusic_moods_and_genres_category|")).unwrap();
        assert!(t.id.starts_with("FEmusic_moods_and_genres_category|"));
        assert!(t.subtitle.len() == 7 && t.subtitle.starts_with('#'));
        assert!(t.thumb.is_none());
        assert!(p.shelves.iter().any(|s| s.items.iter().any(|i| i.kind == Kind::Album)));
        let m = page(&load("moods"));
        assert!(m.shelves.iter().map(|s| s.items.len()).sum::<usize>() >= 6);
    }

    #[test]
    fn nav_button_color() {
        let v = serde_json::json!({"buttonText":{"runs":[{"text":"Chill"}]},"solid":{"leftStripeColor":4288988671u64},
            "clickCommand":{"browseEndpoint":{"browseId":"FEmusic_moods_and_genres_category","params":"abc"}}});
        let i = nav_button_item(&v).unwrap();
        assert_eq!((i.title.as_str(), i.id.as_str()), ("Chill", "FEmusic_moods_and_genres_category|abc"));
        assert_eq!(i.subtitle, format!("#{:06x}", 4288988671u64 & 0xFFFFFF));
    }

    #[test]
    fn mood_category_page() {
        let p = page(&load("mood_category"));
        summary(&p);
        let n: usize = p.shelves.iter().map(|s| s.items.iter().filter(|i| i.kind == Kind::Playlist).count()).sum();
        assert!(n >= 6, "playlists {n}");
    }

    #[test]
    fn queue_has_album_and_artist_ids() {
        let q = queue(&load("next_song"));
        assert!(q.len() >= 5);
        let with_album = q.iter().filter(|i| i.album.as_ref().is_some_and(|a| a.id.is_some())).count();
        assert!(with_album >= 5, "{with_album}");
        assert_eq!(q[0].album.as_ref().unwrap().name, "Random Access Memories");
        assert!(q.iter().all(|i| i.artists.iter().all(|a| a.id.is_some())));
    }

    #[test]
    fn menu_fills_missing_ids() {
        let v = serde_json::json!({"videoId":"x","title":{"runs":[{"text":"T"}]},
            "longBylineText":{"runs":[{"text":"Someone"},{"text":" • "},{"text":"10 views"}]},
            "menu":{"menuRenderer":{"items":[
              {"menuNavigationItemRenderer":{"navigationEndpoint":{"browseEndpoint":{"browseId":"MPREb_1","browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ALBUM"}}}}}},
              {"menuNavigationItemRenderer":{"navigationEndpoint":{"browseEndpoint":{"browseId":"UC1","browseEndpointContextSupportedConfigs":{"browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ARTIST"}}}}}}]}}});
        let i = panel_item(&v).unwrap();
        assert_eq!(i.album.unwrap().id.as_deref(), Some("MPREb_1"));
        assert_eq!(i.artists[0].id.as_deref(), Some("UC1"));
    }

    #[test]
    fn next_queue() {
        let v = load("next");
        let q = queue(&v);
        eprintln!("{} {:?}", q.len(), q.iter().take(3).map(|i| (&i.title, &i.artists, i.duration)).collect::<Vec<_>>());
        assert!(q.len() > 20);
        assert_eq!(lyrics_browse_id(&v).as_deref(), Some("MPLYt_dYXkoPsE0o6"));
        assert!(static_lyrics(&load("lyrics")).unwrap().contains("phoenix"));
    }
}
