use crate::lyrics::{self, Line};
use serde::Serialize;

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Mood {
    Hype,
    Dark,
    Love,
    Sad,
    Party,
    Happy,
    Chill,
}

#[derive(Serialize, Clone, PartialEq, Debug, Default)]
pub struct Vibe {
    pub mood: Option<Mood>,
    pub color: Option<String>,
    pub font: Option<String>,
    pub style: Option<String>,
    pub effect: Option<String>,
}

type Type = (&'static [&'static str], &'static str, &'static str);

fn look(m: Mood) -> Type {
    #[cfg(windows)]
    return match m {
        Mood::Hype => (&["Impact"], "regular", "outline"),
        Mood::Dark => (&["Old English Text MT", "Constantia"], "regular", "glow"),
        Mood::Love => (&["Segoe Script"], "bold", "glow"),
        Mood::Sad => (&["Georgia"], "italic", "glow"),
        Mood::Party => (&["Bahnschrift"], "bold", "glow"),
        Mood::Happy => (&["Cooper Black", "Segoe Print"], "bold", "shadow"),
        Mood::Chill => (&["Ink Free", "Segoe Print"], "bold", "shadow"),
    };
    #[cfg(not(windows))]
    match m {
        Mood::Hype => (&["Impact"], "regular", "outline"),
        Mood::Dark => (&["Luminari"], "regular", "glow"),
        Mood::Love => (&["Snell Roundhand"], "bold", "glow"),
        Mood::Sad => (&["Georgia"], "italic", "glow"),
        Mood::Party => (&["Futura"], "bold", "glow"),
        Mood::Happy => (&["Chalkboard"], "bold", "shadow"),
        Mood::Chill => (&["Noteworthy"], "bold", "shadow"),
    }
}

const WORDS: [(Mood, f64, &str); 7] = [
    (
        Mood::Hype,
        1.0,
        "bitch* nigga* fuck* shit money cash gang* hood hustl* boss flex* drip racks bands rich whip gun* glock* opps \
         homie* rap mic king throne champion* fight* win winner* power* dinero",
    ),
    (
        Mood::Dark,
        1.2,
        "dead death die dies dying kill* blood* bleed* hell devil* demon* grave* bury buried ghost* monster* nightmare* \
         evil beast* war burn burns burning ashes darkness scream* sin sins sinner* doom* curse* bones knife fear* madness insane \
         muerte sangre infierno",
    ),
    (
        Mood::Love,
        0.7,
        "love loves loved loving lover* darling honey heart hearts kiss* hug* forever marry wedding beautiful adore* valentine* \
         sweetheart amor amo corazón beso* quiero 愛 恋 好き",
    ),
    (
        Mood::Sad,
        1.2,
        "cry cries cried crying tear tears alone lonely loneliness goodbye hurt hurts hurting pain broken broke sorry miss missing \
         missed lost gone empty sad sorrow* regret* heartbreak* heartbroken ache* leave leaving left without someday \
         llorar lloro triste dolor sola solo adiós 涙 泣 悲 孤独 さよなら",
    ),
    (
        Mood::Party,
        1.2,
        "dance dances danced dancin dancing dancefloor party* tonight club* dj disco beat bass celebrate* weekend drink* drunk \
         shots floor groove* funk* boogie rave fiesta baila* bailar bailando perreo 踊 ダンス",
    ),
    (
        Mood::Happy,
        1.2,
        "happy happiness sun sunny sunshine sunlight summer smile* smiling laugh* joy* bright* rainbow* alive wonderful clap* \
         golden fun feliz sol sonrisa alegría 笑 太陽",
    ),
    (
        Mood::Chill,
        1.0,
        "slow easy breeze* ocean* sea waves river* rain moon moonlight stars sky clouds dream* dreaming quiet* float* drift* \
         home coffee breathe* calm* gentle* soft* lazy 夢 空 海",
    ),
];

fn cjk(s: &str) -> bool {
    s.chars().any(|c| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}'))
}

fn hits(list: &str, text: &str, words: &[&str]) -> usize {
    list.split_whitespace()
        .map(|w| match w.strip_suffix('*') {
            Some(stem) => words.iter().filter(|x| x.starts_with(stem)).count(),
            None if cjk(w) => text.matches(w).count(),
            None => words.iter().filter(|x| **x == w).count(),
        })
        .sum()
}

fn pace(lines: &[Line]) -> f64 {
    let (mut sung, mut secs) = (0.0, 0.0);
    for (i, l) in lines.iter().enumerate().filter(|(_, l)| !l.text.trim().is_empty()) {
        let n = lyrics::words(&l.text).len() as f64;
        sung += if cjk(&l.text) { n / 2.5 } else { n };
        secs += lines.get(i + 1).map_or(4.0, |x| x.t - l.t).clamp(0.5, 6.0);
    }
    if secs > 0.0 { sung / secs } else { 0.0 }
}

fn hsl(c: [u8; 3]) -> (f64, f64, f64) {
    let [r, g, b] = c.map(|x| x as f64 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (l, d) = ((max + min) / 2.0, max - min);
    if d == 0.0 {
        return (0.0, 0.0, l);
    }
    let h = if max == r {
        (g - b) / d
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    ((h * 60.0).rem_euclid(360.0), d / (1.0 - (2.0 * l - 1.0).abs()), l)
}

fn rgb(h: f64, s: f64, l: f64) -> String {
    let a = s * l.min(1.0 - l);
    let f = |n: f64| {
        let k = (n + h / 30.0) % 12.0;
        ((l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255.0).round() as u8
    };
    format!("#{:02x}{:02x}{:02x}", f(0.0), f(8.0), f(4.0))
}

fn chroma(c: [u8; 3]) -> f64 {
    (c.iter().max().unwrap() - c.iter().min().unwrap()) as f64 / 255.0
}

fn ink(art: &[[u8; 3]]) -> Option<String> {
    let accent = *art.last()?;
    let (h, s, l) = hsl(accent);
    Some(if chroma(accent) < 0.1 { rgb(h, 0.0, 0.88) } else { rgb(h, s.clamp(0.65, 1.0), l.clamp(0.6, 0.75)) })
}

fn scores(title: &str, lines: &[Line], art: &[[u8; 3]]) -> Vec<(Mood, f64)> {
    let text = lines.iter().map(|l| l.text.as_str()).chain([title]).collect::<Vec<_>>().join("\n").to_lowercase().replace('’', "'");
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).collect();
    let total: usize = lines.iter().map(|l| lyrics::words(&l.text).len()).sum();
    if total < 20 {
        return Vec::new();
    }
    let pace = pace(lines);
    let (mut vivid, mut light) = (0.3, 0.4);
    if let [base @ .., accent] = art {
        vivid = chroma(*accent);
        light = base.iter().map(|c| hsl(*c).2).sum::<f64>() / base.len().max(1) as f64;
    }
    WORDS
        .iter()
        .map(|&(m, weight, list)| {
            let said = (hits(list, &text, &words) as f64 * 100.0 / total as f64 * weight).min(5.0);
            let feel = match m {
                Mood::Hype => (pace - 2.6) * 1.8,
                Mood::Dark => (0.3 - light) * 2.0 + (0.3 - vivid),
                Mood::Love => (2.2 - pace) * 0.4,
                Mood::Sad => (2.2 - pace) * 0.7 + (0.4 - vivid) * 0.8,
                Mood::Party => (vivid - 0.4) * 1.2 + (pace - 1.8) * 0.3,
                Mood::Happy => (light - 0.45) * 1.5 + (vivid - 0.4),
                Mood::Chill => (1.9 - pace) * 0.9,
            };
            (m, said + feel)
        })
        .collect()
}

pub fn read(title: &str, lines: &[Line], art: &[[u8; 3]], installed: &[String]) -> Vibe {
    let mood = scores(title, lines, art).into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).filter(|s| s.1 >= 0.8).map(|s| s.0);
    let picked = mood.map(look);
    Vibe {
        mood,
        color: ink(art),
        font: picked.and_then(|(fonts, ..)| {
            fonts.iter().find(|f| installed.is_empty() || installed.iter().any(|i| i == *f)).map(|f| f.to_string())
        }),
        style: picked.map(|p| p.1.into()),
        effect: picked.map(|p| p.2.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(text: &str, gap: f64) -> Vec<Line> {
        (0..8).map(|i| Line { t: i as f64 * gap, text: text.into() }).collect()
    }

    #[test]
    fn lyrics_set_the_mood() {
        let mood = |text, gap| read("", &song(text, gap), &[], &[]).mood;
        assert_eq!(mood("I'm crying alone, I miss you, goodbye", 5.0), Some(Mood::Sad));
        assert_eq!(mood("everybody dance, party tonight on the floor", 3.0), Some(Mood::Party));
        assert_eq!(mood("blood on the grave, the devil will kill", 3.5), Some(Mood::Dark));
        assert_eq!(mood("I say it fast and then I say it more and then again and on we go", 3.0), Some(Mood::Hype));
        assert_eq!(read("", &song("la", 3.0), &[], &[]).mood, None, "too few words to tell");
    }

    #[test]
    fn colors_stay_readable() {
        assert_eq!(ink(&[[10, 10, 10], [12, 12, 12]]).unwrap(), "#e0e0e0", "grey art");
        assert_eq!(ink(&[]), None);
        for c in [[40, 0, 0], [0, 30, 90], [255, 250, 60], [90, 40, 120]] {
            let hex = ink(&[c]).unwrap();
            let n = u32::from_str_radix(&hex[1..], 16).unwrap();
            let out = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
            let (was, now) = (hsl(c), hsl(out));
            assert!((was.0 - now.0).abs() < 2.0 && now.2 > 0.59 && now.2 < 0.76, "{c:?} -> {hex}");
        }
    }

    #[test]
    fn skips_fonts_that_are_not_installed() {
        let have = vec!["Segoe Print".to_string(), "Constantia".to_string()];
        let v = read("", &song("blood on the grave, the devil will kill", 3.5), &[], &have);
        assert_eq!((v.mood, v.effect.as_deref()), (Some(Mood::Dark), Some("glow")));
        assert_eq!(v.font.as_deref(), if cfg!(windows) { Some("Constantia") } else { None });
    }

    #[tokio::test]
    #[ignore]
    async fn live_songs() {
        let yt = std::sync::Arc::new(crate::yt::Yt::new());
        let songs = [
            "Kendrick Lamar HUMBLE", "Eminem Lose Yourself", "Travis Scott SICKO MODE", "Metallica Enter Sandman", "Billie Eilish bury a friend",
            "Black Sabbath Paranoid", "Adele Someone Like You", "Johnny Cash Hurt", "Lewis Capaldi Someone You Loved", "Ed Sheeran Perfect",
            "Laufey From The Start", "Elvis Can't Help Falling in Love", "Daft Punk One More Time", "Lady Gaga Just Dance", "Dua Lipa Levitating",
            "Pharrell Williams Happy", "Katrina Walking on Sunshine", "Beatles Here Comes The Sun", "Otis Redding Dock of the Bay",
            "Jack Johnson Banana Pancakes", "Cigarettes After Sex Apocalypse", "YOASOBI Idol", "Bad Bunny Titi Me Pregunto", "Post Malone Sunflower",
        ];
        let jobs: Vec<_> = songs
            .into_iter()
            .map(|q| {
                let yt = yt.clone();
                tokio::spawn(async move {
                    let page = yt.search_songs(q).await.unwrap();
                    let item = page.shelves.into_iter().flat_map(|s| s.items).next().unwrap();
                    let l = lyrics::fetch(&yt, &item, item.duration.unwrap_or(0) as f64).await.synced.unwrap_or_default();
                    let art = crate::palette::extract(yt.http(), item.thumb.as_deref().unwrap_or_default()).await.unwrap_or_default();
                    let v = read(&item.title, &l, &art, &[]);
                    let mut s = scores(&item.title, &l, &art);
                    s.sort_by(|a, b| b.1.total_cmp(&a.1));
                    let top: Vec<_> = s.iter().take(3).map(|s| format!("{:?} {:.1}", s.0, s.1)).collect();
                    format!("{:32} {:>3} lines {:.1} w/s  {:?} {:?}  [{}]", item.title, l.len(), pace(&l), v.mood, v.color, top.join(", "))
                })
            })
            .collect();
        for j in jobs {
            println!("{}", j.await.unwrap_or_else(|e| e.to_string()));
        }
    }
}
