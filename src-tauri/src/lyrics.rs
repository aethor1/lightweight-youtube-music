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

async fn lrclib(http: &reqwest::Client, item: &Item) -> Result<Option<Lyrics>> {
    let title = clean_title(&item.title);
    let artist = item.artists.first().map(|a| a.name.clone()).unwrap_or_default();
    let dur = item.duration.unwrap_or(0);

    // 1) exact lookup (artist + title + duration)
    if dur > 0 {
        let mut q = vec![("artist_name", artist.clone()), ("track_name", title.clone()), ("duration", dur.to_string())];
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
    let d = dur as f64;
    let score = |r: &LrcRecord| {
        let dd = if d > 0.0 { (r.duration.unwrap_or(0.0) - d).abs() } else { 0.0 };
        (if r.synced_lyrics.is_some() { 0.0 } else { 1000.0 }) + dd
    };
    recs.retain(|r| d == 0.0 || (r.duration.unwrap_or(0.0) - d).abs() < 8.0);
    recs.sort_by(|a, b| score(a).total_cmp(&score(b)));
    Ok(recs.into_iter().find_map(to_lyrics))
}

pub async fn fetch(yt: &Yt, item: &Item) -> Lyrics {
    let lrc = lrclib(yt.http(), item).await.ok().flatten();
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
    #[test]
    fn titles() {
        assert_eq!(clean_title("Get Lucky (feat. Pharrell Williams and Nile Rodgers)"), "Get Lucky");
        assert_eq!(clean_title("Instant Crush (Official Audio) [Remastered]"), "Instant Crush");
        assert_eq!(clean_title("Song (Love Theme)"), "Song (Love Theme)");
    }
}
