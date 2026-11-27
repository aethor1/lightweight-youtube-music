//! Pulls a few representative colors out of album art for the UI backdrop/accent.

use anyhow::Result;

fn sat_val(c: [u8; 3]) -> (f32, f32) {
    let [r, g, b] = c.map(|x| x as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    (if max == 0.0 { 0.0 } else { (max - min) / max }, max)
}

fn dist(a: [u8; 3], b: [u8; 3]) -> i32 {
    (0..3).map(|i| (a[i] as i32 - b[i] as i32).pow(2)).sum()
}

/// Returns up to 4 colors, most prominent first, plus an "accent" (most vivid) at the end.
pub async fn extract(http: &reqwest::Client, url: &str) -> Result<Vec<[u8; 3]>> {
    let bytes = http.get(url).send().await?.bytes().await?;
    let img = image::load_from_memory(&bytes)?.thumbnail(48, 48).to_rgb8();

    // 4-bit-per-channel histogram.
    let mut buckets: std::collections::HashMap<u16, (u32, [u32; 3])> = Default::default();
    for p in img.pixels() {
        let key = ((p[0] as u16 >> 4) << 8) | ((p[1] as u16 >> 4) << 4) | (p[2] as u16 >> 4);
        let e = buckets.entry(key).or_default();
        e.0 += 1;
        for i in 0..3 {
            e.1[i] += p[i] as u32;
        }
    }
    let mut cols: Vec<(u32, [u8; 3])> = buckets
        .values()
        .map(|(n, s)| (*n, [(s[0] / n) as u8, (s[1] / n) as u8, (s[2] / n) as u8]))
        .collect();
    cols.sort_by(|a, b| b.0.cmp(&a.0));

    let mut out: Vec<[u8; 3]> = vec![];
    for (_, c) in &cols {
        if out.iter().all(|o| dist(*o, *c) > 2400) {
            out.push(*c);
        }
        if out.len() == 4 {
            break;
        }
    }
    // Accent: weight vividness by how common it is.
    let accent = cols
        .iter()
        .max_by(|a, b| {
            let score = |(n, c): &(u32, [u8; 3])| {
                let (s, v) = sat_val(*c);
                (s * v.min(0.9)) * (*n as f32).sqrt()
            };
            score(a).total_cmp(&score(b))
        })
        .map(|c| c.1)
        .unwrap_or([200, 200, 200]);
    out.push(accent);
    Ok(out)
}
