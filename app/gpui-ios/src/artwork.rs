//! Cover art for the now playing screen. The Hub reports what plays by name only, so once the
//! person has allowed it the name is looked up: music and films with Apple's iTunes Search,
//! series with TVmaze. Neither needs an account. Only an exact match is used, because a wrong
//! cover is worse than none.
//!
//! The screen's backdrop is made here too, from the cover or from the activity's colour: a small
//! soft picture that the GPU stretches over the screen.

use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

#[cfg(not(target_os = "android"))]
use gpui::ImageFrame;
use gpui::{Hsla, RenderImage, Rgba};
use image::imageops::{self, FilterType};
use image::{ImageReader, Limits, RgbImage};
use serde_json::Value;
use ureq::tls::TlsConfig;

use crate::hub::NowPlaying;
use crate::store;

/// The long side of a cover, in pixels: about what the largest iPad shows.
const COVER: u32 = 1100;
const BACKDROP: (u32, u32) = (320, 240);

/// Whether covers may be looked up: `None` until the person has said.
pub fn allowed() -> Option<bool> {
    match std::fs::read_to_string(setting()?).ok()?.trim() {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

pub fn allow(on: bool) {
    let Some(path) = setting() else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, if on { "on" } else { "off" });
}

fn setting() -> Option<PathBuf> {
    Some(store::data_dir()?.join("cover-art"))
}

/// One thing to look for.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Query {
    Song { title: String, artist: String },
    Show { name: String },
    /// `minutes` tells films of one name apart; 0 when not known.
    Film { title: String, minutes: u32 },
}

/// What to look for, the likeliest first. Empty when no catalogue would have it.
pub fn queries(n: &NowPlaying) -> Vec<Query> {
    let app = n.app.to_lowercase();
    let is = |names: &[&str]| names.iter().any(|name| app.contains(name));
    let song = || Query::Song {
        title: n.title.clone(),
        artist: n.artist.clone(),
    };
    let film = || Query::Film {
        title: n.title.clone(),
        minutes: (n.duration / 60.).round() as u32,
    };
    let show = |name: &str| Query::Show { name: name.into() };
    if n.title.is_empty() {
        return Vec::new();
    }
    if is(&["music", "spotify", "tidal", "deezer", "sonos", "pandora"]) {
        return if n.artist.is_empty() { Vec::new() } else { vec![song()] };
    }
    // People's own videos: their names match other things.
    if is(&["youtube", "twitch", "photos"]) {
        return Vec::new();
    }
    if let Some(episode) = n.episode() {
        return vec![show(&episode.series)];
    }
    if n.artist.is_empty() {
        return vec![film(), show(&n.title)];
    }
    if n.duration > 0. && n.duration < 600. {
        return vec![song()];
    }
    vec![show(&n.artist), film()]
}

/// A cover, ready to draw.
pub struct Art {
    pub cover: Arc<RenderImage>,
    /// Width over height.
    pub aspect: f32,
    pub backdrop: Arc<RenderImage>,
    /// The cover's own colour, light enough for the progress line.
    pub accent: Hsla,
    /// How much light it gives, as a share of a white one's.
    pub light: f32,
}

/// Looks for a cover: `Ok(None)` when there is none, an error when it is worth asking again.
pub fn find(queries: &[Query]) -> anyhow::Result<Option<Art>> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .https_only(true)
        .user_agent("Harmony-NG")
        .tls_config(
            TlsConfig::builder()
                .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
                .build(),
        )
        .build()
        .into();
    for query in queries {
        if let Some(url) = cover_url(&agent, query)? {
            let bytes = agent
                .get(&url)
                .call()?
                .body_mut()
                .with_config()
                .limit(16 << 20)
                .read_to_vec()?;
            return Ok(Some(art(&bytes)?));
        }
    }
    Ok(None)
}

fn cover_url(agent: &ureq::Agent, query: &Query) -> anyhow::Result<Option<String>> {
    let itunes = |params: &[(&str, &str)]| -> anyhow::Result<Value> {
        Ok(agent
            .get("https://itunes.apple.com/search")
            .query_pairs(params.iter().copied())
            .call()?
            .body_mut()
            .read_json()?)
    };
    match query {
        Query::Song { title, artist } => {
            let term = format!("{title} {artist}");
            let found = itunes(&[("term", &term), ("entity", "song"), ("limit", "25")])?;
            Ok(pick_song(&found, title, artist))
        }
        // iTunes leaves films out of a search for films alone, so this asks for everything.
        Query::Film { title, minutes } => {
            let found = itunes(&[("term", title), ("limit", "100")])?;
            Ok(pick_film(&found, title, *minutes))
        }
        Query::Show { name } => {
            let found: Value = agent
                .get("https://api.tvmaze.com/search/shows")
                .query("q", name)
                .call()?
                .body_mut()
                .read_json()?;
            Ok(pick_show(&found, name))
        }
    }
}

/// Letters and digits only, without a bracketed or dashed-on remark ("(2011 Remaster)").
fn plain(name: &str) -> String {
    let cut = [" (", " [", " - "]
        .iter()
        .filter_map(|mark| name.find(mark))
        .filter(|at| *at > 0)
        .min()
        .unwrap_or(name.len());
    name[..cut]
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn same(a: &str, b: &str) -> bool {
    let a = plain(a);
    !a.is_empty() && a == plain(b)
}

/// iTunes names a thumbnail; the same picture comes in any size asked for.
fn itunes_cover(item: &Value) -> Option<String> {
    let url = item["artworkUrl100"].as_str()?;
    let base = url.strip_suffix("100x100bb.jpg")?;
    Some(format!("{base}{COVER}x{COVER}bb.jpg"))
}

fn text<'a>(item: &'a Value, key: &str) -> &'a str {
    item[key].as_str().unwrap_or_default()
}

fn pick_song(found: &Value, title: &str, artist: &str) -> Option<String> {
    let artist = plain(artist);
    found["results"].as_array()?.iter().find_map(|item| {
        let theirs = plain(text(item, "artistName"));
        // "Artist" also matches "Artist & Guest", either way round.
        let artist_fits = !theirs.is_empty()
            && !artist.is_empty()
            && (theirs.starts_with(&artist) || artist.starts_with(&theirs));
        (artist_fits && same(text(item, "trackName"), title))
            .then(|| itunes_cover(item))
            .flatten()
    })
}

fn pick_film(found: &Value, title: &str, minutes: u32) -> Option<String> {
    found["results"].as_array()?.iter().find_map(|item| {
        let theirs = item["trackTimeMillis"].as_f64().unwrap_or(0.) / 60_000.;
        let length_fits =
            minutes == 0 || theirs == 0. || (theirs - f64::from(minutes)).abs() <= 8.;
        (text(item, "kind") == "feature-movie"
            && length_fits
            && same(text(item, "trackName"), title))
        .then(|| itunes_cover(item))
        .flatten()
    })
}

fn pick_show(found: &Value, name: &str) -> Option<String> {
    found.as_array()?.iter().find_map(|item| {
        let show = &item["show"];
        same(text(show, "name"), name)
            .then(|| show["image"]["original"].as_str().map(str::to_owned))
            .flatten()
    })
}

fn art(bytes: &[u8]) -> anyhow::Result<Art> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(8000);
    limits.max_image_height = Some(8000);
    limits.max_alloc = Some(160 << 20);
    reader.limits(limits);
    let picture = reader.decode()?;
    let picture = if picture.width().max(picture.height()) > COVER {
        picture.resize(COVER, COVER, FilterType::Triangle)
    } else {
        picture
    }
    .to_rgb8();
    let small = imageops::resize(&picture, 32, 24, FilterType::Triangle);
    Ok(Art {
        aspect: picture.width() as f32 / picture.height() as f32,
        accent: accent(&small),
        light: light(&small),
        backdrop: backdrop(&small)?,
        cover: render(&picture)?,
    })
}

fn render(picture: &RgbImage) -> anyhow::Result<Arc<RenderImage>> {
    let bgra = picture
        .pixels()
        .flat_map(|p| [p[2], p[1], p[0], 255])
        .collect();
    #[cfg(not(target_os = "android"))]
    let image = {
        let frame = ImageFrame::from_bgra(picture.width(), picture.height(), bgra, Duration::ZERO)?;
        RenderImage::from_frames([frame])
    };
    // Android's GPUI takes the `image` crate's frames, in the same order of colours.
    #[cfg(target_os = "android")]
    let image = {
        let pixels = image::RgbaImage::from_raw(picture.width(), picture.height(), bgra);
        let pixels = pixels.ok_or_else(|| anyhow::anyhow!("a picture without its pixels"))?;
        RenderImage::new([image::Frame::new(pixels)])
    };
    Ok(Arc::new(image))
}

/// The cover's colours, blurred until no shape is left and dark enough for white text.
fn backdrop(small: &RgbImage) -> anyhow::Result<Arc<RenderImage>> {
    let soft = imageops::blur(small, 3.2);
    let mut wide = imageops::resize(&soft, BACKDROP.0, BACKDROP.1, FilterType::CatmullRom);
    for (x, y, p) in wide.enumerate_pixels_mut() {
        let [r, g, b] = p.0.map(|c| f32::from(c) / 255.);
        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        // More colour, since blurring greys it, then darker the lighter it was.
        let dim = 0.68 / (1. + 1.5 * luma);
        p.0 = [r, g, b].map(|c| {
            let c = (luma + (c - luma) * 1.6).clamp(0., 1.) * dim;
            (c * 255. + grain(x, y)).clamp(0., 255.) as u8
        });
    }
    render(&wide)
}

/// A backdrop without a cover: two soft lights of the activity's colour on the canvas.
pub fn glow(tint: u32) -> Option<Arc<RenderImage>> {
    let channel = |colour: u32, shift: u32| ((colour >> shift) & 0xff) as f32;
    let (w, h) = (BACKDROP.0 as f32, BACKDROP.1 as f32);
    let picture = RgbImage::from_fn(BACKDROP.0, BACKDROP.1, |x, y| {
        let (u, v) = (x as f32 / w, y as f32 / h);
        let light = |cx: f32, cy: f32, r: f32| {
            let d = ((u - cx).powi(2) + (v - cy).powi(2)).sqrt() / r;
            (-d * d * 2.2).exp()
        };
        let amount = 0.62 * light(0.16, 0.12, 0.72) + 0.34 * light(0.95, 0.98, 0.66);
        image::Rgb([16, 8, 0].map(|shift| {
            let base = channel(0x0a0e17, shift);
            let c = base + (channel(tint, shift) - base) * amount;
            (c + grain(x, y)).clamp(0., 255.) as u8
        }))
    });
    render(&picture).ok()
}

/// Three soft lights on near black, for the carousel of activities.
pub fn lights(colours: [u32; 3]) -> Option<Arc<RenderImage>> {
    const SIZE: (u32, u32) = (240, 320);
    let picture = RgbImage::from_fn(SIZE.0, SIZE.1, |x, y| {
        let (u, v) = (x as f32 / SIZE.0 as f32, y as f32 / SIZE.1 as f32);
        let light = |cx: f32, cy: f32, r: f32| {
            let d = ((u - cx).powi(2) + (v - cy).powi(2) * 1.5) / (r * r);
            (-d * 2.4).exp()
        };
        let amounts = [
            0.74 * light(0.2, 0.2, 0.58),
            0.62 * light(0.86, 0.5, 0.5),
            0.5 * light(0.3, 0.95, 0.56),
        ];
        image::Rgb([16u32, 8, 0].map(|shift| {
            let base = ((0x05070fu32 >> shift) & 0xff) as f32;
            let lit: f32 = colours
                .iter()
                .zip(amounts)
                .map(|(c, amount)| ((c >> shift) & 0xff) as f32 * amount)
                .sum();
            // Lights add up without burning out.
            let c = 255. * (1. - (-(base + lit) / 255.).exp()) * 1.08;
            (c + grain(x, y)).clamp(0., 255.) as u8
        }))
    });
    render(&picture).ok()
}

/// Up to one step of noise, so the dark slopes do not show bands.
fn grain(x: u32, y: u32) -> f32 {
    let n = x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0x85eb_ca77);
    let n = (n ^ (n >> 15)).wrapping_mul(0xc2b2_ae3d);
    (n >> 16) as f32 / 65_536.
}

fn light(small: &RgbImage) -> f32 {
    let sum: f32 = small
        .pixels()
        .map(|p| {
            let [r, g, b] = p.0.map(|c| (f32::from(c) / 255.).powf(2.2));
            0.2126 * r + 0.7152 * g + 0.0722 * b
        })
        .sum();
    sum / (small.width() * small.height()).max(1) as f32
}

/// The strongest colour, lightened to read on the backdrop; near white for a grey cover.
fn accent(small: &RgbImage) -> Hsla {
    let (mut sum, mut weight) = ([0f32; 3], 0f32);
    for p in small.pixels() {
        let c = p.0.map(|c| f32::from(c) / 255.);
        let (max, min) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        let w = (max - min).powi(2) * max;
        for i in 0..3 {
            sum[i] += c[i] * w;
        }
        weight += w;
    }
    let mut colour: Hsla = if weight > 0.5 {
        Rgba { r: sum[0] / weight, g: sum[1] / weight, b: sum[2] / weight, a: 1. }.into()
    } else {
        gpui::white()
    };
    colour.s = colour.s.min(0.85);
    colour.l = colour.l.max(0.76);
    colour
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn playing(app: &str, title: &str, artist: &str, duration: f64) -> NowPlaying {
        NowPlaying {
            app: app.into(),
            title: title.into(),
            artist: artist.into(),
            duration,
            ..Default::default()
        }
    }

    #[test]
    fn what_to_look_for() {
        let song = Query::Song { title: "Teardrop".into(), artist: "Massive Attack".into() };
        assert_eq!(queries(&playing("Music", "Teardrop", "Massive Attack", 0.)), [song.clone()]);
        assert_eq!(queries(&playing("", "Teardrop", "Massive Attack", 330.)), [song]);
        let show = Query::Show { name: "Severance".into() };
        let episode = playing("Apple TV", "Woe's Hollow", "Severance S2E4", 2940.);
        assert_eq!(queries(&episode), [show]);
        assert_eq!(
            queries(&playing("Max", "Dune: Part Two", "", 9960.)),
            [
                Query::Film { title: "Dune: Part Two".into(), minutes: 166 },
                Query::Show { name: "Dune: Part Two".into() },
            ]
        );
        assert!(queries(&playing("YouTube", "My holiday", "Someone", 300.)).is_empty());
        assert!(queries(&playing("Music", "", "", 0.)).is_empty());
    }

    #[test]
    fn only_the_same_name_is_a_match() {
        let cover = "https://example.com/a/100x100bb.jpg";
        let films = json!({"results": [
            {"kind": "song", "trackName": "Dune", "artworkUrl100": cover},
            {"kind": "feature-movie", "trackName": "Dune World", "artworkUrl100": cover},
            {"kind": "feature-movie", "trackName": "Dune (1984)", "artworkUrl100": cover,
             "trackTimeMillis": 8_220_000},
            {"kind": "feature-movie", "trackName": "Dune", "trackTimeMillis": 9_300_000,
             "artworkUrl100": "https://example.com/b/100x100bb.jpg"},
        ]});
        let url = |name: &str| Some(format!("https://example.com/{name}/{COVER}x{COVER}bb.jpg"));
        assert_eq!(pick_film(&films, "Dune", 155), url("b"));
        assert_eq!(pick_film(&films, "DUNE", 0), url("a"));
        assert_eq!(pick_film(&films, "Dune", 30), None);
        assert_eq!(pick_film(&films, "Arrakis", 0), None);

        let songs = json!({"results": [
            {"trackName": "Teardrop", "artistName": "José González", "artworkUrl100": cover},
            {"trackName": "Teardrop (Remastered 2019)", "artistName": "Massive Attack",
             "artworkUrl100": "https://example.com/b/100x100bb.jpg"},
        ]});
        assert_eq!(pick_song(&songs, "Teardrop", "Massive Attack"), url("b"));
        assert_eq!(pick_song(&songs, "Teardrop", ""), None);

        let shows = json!([
            {"show": {"name": "Severance: After", "image": {"original": "x"}}},
            {"show": {"name": "Severance", "image": {"original": "y"}}},
        ]);
        assert_eq!(pick_show(&shows, "Severance").as_deref(), Some("y"));
        assert_eq!(pick_show(&json!([{"show": {"name": "Severance", "image": null}}]), "Severance"), None);
        assert_eq!(pick_show(&json!({"error": 1}), "Severance"), None);
    }

    #[test]
    fn a_bright_cover_makes_a_dark_backdrop() {
        let white = RgbImage::from_pixel(1500, 1000, image::Rgb([255, 250, 250]));
        let mut bytes = Cursor::new(Vec::new());
        white.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        let art = art(bytes.get_ref()).unwrap();
        assert!((art.aspect - 1.5).abs() < 0.01);
        assert!(art.accent.l >= 0.76);
        let brightest = art.backdrop.as_bytes(0).unwrap().chunks(4).map(|p| p[0].max(p[1]).max(p[2]));
        assert!(brightest.max().unwrap() < 90);
        assert!(super::art(b"not a picture").is_err());
        assert!(glow(0x163953).is_some());
    }
}
