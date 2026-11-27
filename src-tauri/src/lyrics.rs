//! Lyrics: time-synced from LRCLIB, falling back to YouTube Music's static lyrics.

use crate::{models::Item, yt::Yt};
use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Clone, Debug, Default)]
pub struct Line {
    pub t: f64,
    pub text: String,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Lyrics {
    pub synced: Option<Vec<Line>>,
    pub plain: Option<String>,
    pub instrumental: bool,
    pub source: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrcRecord {
    #[serde(default)]
    track_name: String,
    duration: Option<f64>,
    instrumental: Option<bool>,
    plain_lyrics: Option<String>,
    synced_lyrics: Option<String>,
}

const UA: &str = "Music-desktop/0.1";

pub fn parse_lrc(s: &str) -> Vec<Line> {
    let mut out = vec![];
    for raw in s.lines() {
        let mut rest = raw.trim();
        let mut stamps = vec![];
        while rest.starts_with('[') {
            let Some(end) = rest.find(']') else { break };
            let tag = &rest[1..end];
            rest = &rest[end + 1..];
            if let Some((m, sec)) = tag.split_once(':') {
                if let (Ok(m), Ok(sec)) = (m.parse::<f64>(), sec.parse::<f64>()) {
                    stamps.push(m * 60.0 + sec);
                }
            }
        }
        for t in stamps {
            out.push(Line { t, text: rest.trim().to_string() });
        }
    }
    out.sort_by(|a, b| a.t.total_cmp(&b.t));
    out
}

/// "Get Lucky (feat. Pharrell Williams) [Remastered]" -> "Get Lucky"
fn clean_title(t: &str) -> String {
    let mut s = t.to_string();
    for (open, close) in [('(', ')'), ('[', ']')] {
        while let (Some(a), Some(b)) = (s.find(open), s.find(close)) {
            if b <= a {
                break;
            }
            let inner = s[a + 1..b].to_lowercase();
            let noise = ["feat", "ft.", "with", "remaster", "official", "audio", "video", "lyric", "radio edit", "version", "mono", "stereo", "explicit", "from"];
            if noise.iter().any(|n| inner.contains(n)) {
                s.replace_range(a..=b, "");
            } else {
                break;
            }
        }
    }
    if let Some(i) = s.find(" - ") {
        let tail = s[i..].to_lowercase();
        if ["remaster", "edit", "version", "mix", "live"].iter().any(|n| tail.contains(n)) {
            s.truncate(i);
        }
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn to_lyrics(r: LrcRecord) -> Option<Lyrics> {
    if r.instrumental == Some(true) {
        return Some(Lyrics { instrumental: true, source: "LRCLIB".into(), ..Default::default() });
    }
    let synced = r.synced_lyrics.as_deref().map(parse_lrc).filter(|l| !l.is_empty());
    if synced.is_none() && r.plain_lyrics.as_deref().map_or(true, |p| p.trim().is_empty()) {
        return None;
    }
    Some(Lyrics { synced, plain: r.plain_lyrics, instrumental: false, source: "LRCLIB".into() })
}

/// Synced lyrics are only trusted within this many seconds of the real track length: a
/// different master, edit or tempo drifts further off the longer the song plays.
const MAX_DRIFT: f64 = 3.0;
const VARIANTS: [&str; 10] = ["sped up", "speed up", "slowed", "nightcore", "reverb", "remix", "live", "acoustic", "karaoke", "instrumental"];

/// Best LRCLIB record for a track `dur` seconds long (0 = unknown) titled `title`.
fn pick(recs: Vec<LrcRecord>, dur: f64, title: &str) -> Option<Lyrics> {
    let title = title.to_lowercase();
    let mut recs: Vec<LrcRecord> = recs
        .into_iter()
        // Drop "sped up"/"live"/... versions unless this song is that version.
        .filter(|r| {
            let n = r.track_name.to_lowercase();
            !VARIANTS.iter().any(|v| n.contains(v) && !title.contains(v))
        })
        .collect();
    let off = |r: &LrcRecord| if dur > 0.0 { (r.duration.unwrap_or(f64::MAX) - dur).abs() } else { 0.0 };
    recs.sort_by(|a, b| off(a).total_cmp(&off(b)));
    let synced = recs.iter().position(|r| r.synced_lyrics.is_some() && off(r) <= MAX_DRIFT);
    match synced {
        Some(i) => to_lyrics(recs.swap_remove(i)),
        // No close-enough synced version: plain text beats lyrics that drift out of time.
        None => recs.into_iter().find_map(|mut r| {
            r.synced_lyrics = None;
            to_lyrics(r)
        }),
    }
}

async fn lrclib(http: &reqwest::Client, item: &Item, dur: f64) -> Result<Option<Lyrics>> {
    let title = clean_title(&item.title);
    let artist = item.artists.first().map(|a| a.name.clone()).unwrap_or_default();

    // 1) exact lookup (artist + title + duration; LRCLIB matches within ±2 s)
    if dur > 0.0 {
        let mut q = vec![("artist_name", artist.clone()), ("track_name", title.clone()), ("duration", (dur.round() as u64).to_string())];
        if let Some(a) = &item.album {
            q.push(("album_name", a.name.clone()));
        }
        let res = http.get("https://lrclib.net/api/get").header("User-Agent", UA).query(&q).send().await?;
        if res.status().is_success() {
            if let Some(l) = res.json::<LrcRecord>().await.ok().and_then(to_lyrics) {
                if l.synced.is_some() || l.instrumental {
                    return Ok(Some(l));
                }
            }
        }
    }

    // 2) search, prefer synced with the closest duration
    let res = http
        .get("https://lrclib.net/api/search")
        .header("User-Agent", UA)
        .query(&[("track_name", title.as_str()), ("artist_name", artist.as_str())])
        .send()
        .await?;
    let mut recs: Vec<LrcRecord> = res.json().await.unwrap_or_default();
    if recs.is_empty() {
        let res = http
            .get("https://lrclib.net/api/search")
            .header("User-Agent", UA)
            .query(&[("q", format!("{artist} {title}"))])
            .send()
            .await?;
        recs = res.json().await.unwrap_or_default();
    }
    Ok(pick(recs, dur, &item.title))
}

/// `dur`: the real track length in seconds (0 if unknown).
pub async fn fetch(yt: &Yt, item: &Item, dur: f64) -> Lyrics {
    let lrc = lrclib(yt.http(), item, dur).await.ok().flatten();
    if let Some(l) = &lrc {
        if l.synced.is_some() || l.instrumental {
            return l.clone();
        }
    }
    if let Ok(Some(plain)) = yt.static_lyrics(&item.id).await {
        return Lyrics { plain: Some(plain), source: "YouTube Music".into(), ..Default::default() };
    }
    lrc.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lrc() {
        let l = parse_lrc("[00:12.50]Hello\n[01:02.00][00:05.00]World\n[ar:x]");
        assert_eq!(l.len(), 3);
        assert_eq!(l[0].text, "World");
        assert!((l[1].t - 12.5).abs() < 1e-6);
    }
    fn rec(name: &str, dur: f64, synced: bool) -> LrcRecord {
        LrcRecord {
            track_name: name.into(),
            duration: Some(dur),
            instrumental: None,
            plain_lyrics: Some("words".into()),
            synced_lyrics: synced.then(|| "[00:01.00]words".into()),
        }
    }
    #[test]
    fn picks_matching_version() {
        // Sped-up version listed first, a 6 s-off edit, then the real one.
        let recs = vec![rec("Song (sped up)", 200.0, true), rec("Song", 246.0, true), rec("Song", 240.5, true)];
        let l = pick(recs, 240.4, "Song").unwrap();
        assert!(l.synced.is_some());
        // Nothing within 3 s: never show drifting synced lyrics, fall back to plain text.
        let l = pick(vec![rec("Song", 246.0, true)], 240.4, "Song").unwrap();
        assert!(l.synced.is_none() && l.plain.is_some());
        // A variant is fine when the song itself is that variant.
        assert!(pick(vec![rec("Song (sped up)", 200.0, true)], 200.0, "Song (Sped Up)").unwrap().synced.is_some());
    }
    #[test]
    fn titles() {
        assert_eq!(clean_title("Get Lucky (feat. Pharrell Williams and Nile Rodgers)"), "Get Lucky");
        assert_eq!(clean_title("Instant Crush (Official Audio) [Remastered]"), "Instant Crush");
        assert_eq!(clean_title("Song (Love Theme)"), "Song (Love Theme)");
    }
}
