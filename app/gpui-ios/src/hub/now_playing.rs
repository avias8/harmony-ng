//! What the running activity plays, as a plugin or Home Assistant reports it to the Hub
//! (docs/PLUGINS.md, "Optional Media / Now Playing Datagram").

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::DeviceState;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Playback {
    #[default]
    Stopped,
    Playing,
    Paused,
    Loading,
}

impl Playback {
    fn from_name(name: &str) -> Self {
        match name.to_ascii_lowercase().as_str() {
            "playing" => Self::Playing,
            "paused" => Self::Paused,
            "loading" | "seeking" | "buffering" => Self::Loading,
            _ => Self::Stopped,
        }
    }
}

#[derive(Clone, Debug)]
pub struct NowPlaying {
    pub state: Playback,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub app: String,
    /// Seconds into the item at `at`.
    pub elapsed: f64,
    pub at: Instant,
    /// Seconds; 0 for a live stream or when not known.
    pub duration: f64,
}

impl Default for NowPlaying {
    fn default() -> Self {
        Self {
            state: Playback::Stopped,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            app: String::new(),
            elapsed: 0.,
            at: Instant::now(),
            duration: 0.,
        }
    }
}

fn wall_seconds() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0., |d| d.as_secs_f64())
}

/// How old a report is. A clock that disagrees by more than the Hub keeps a report says nothing.
fn age(now: f64, then: f64) -> f64 {
    let age = now - then;
    if then > 0. && (0. ..=900.).contains(&age) { age } else { 0. }
}

impl NowPlaying {
    pub fn parse(v: &Value) -> Self {
        let text = |k: &str| v[k].as_str().unwrap_or_default().trim().to_owned();
        let state = Playback::from_name(v["state"].as_str().unwrap_or_default());
        let mut elapsed = v["elapsed_s"].as_f64().unwrap_or(0.).max(0.);
        if state == Playback::Playing {
            // The event carries the Hub's clock; the plain answer does not.
            let now = v["ts"].as_f64().unwrap_or_else(wall_seconds);
            elapsed += age(now, v["updated_ts"].as_f64().unwrap_or(0.));
        }
        Self {
            state,
            title: text("title"),
            artist: text("artist"),
            album: text("album"),
            app: text("app"),
            elapsed,
            at: Instant::now(),
            duration: v["duration_s"].as_f64().unwrap_or(0.).max(0.),
        }
    }

    /// The same from a device's state (a Home Assistant media player), when it names something.
    pub fn from_device(s: &DeviceState) -> Option<Self> {
        let text = |t: &Option<String>| t.as_deref().unwrap_or_default().trim().to_owned();
        let state = Playback::from_name(s.playing.as_deref().unwrap_or_default());
        let title = text(&s.title);
        if s.available == Some(false) || state == Playback::Stopped || title.is_empty() {
            return None;
        }
        let mut elapsed = s.elapsed.unwrap_or(0.).max(0.);
        if state == Playback::Playing {
            elapsed += age(wall_seconds(), s.elapsed_at.unwrap_or(0.) / 1000.);
        }
        Some(Self {
            state,
            title,
            artist: text(&s.artist),
            album: text(&s.album),
            app: text(&s.app),
            elapsed,
            at: Instant::now(),
            duration: s.duration.unwrap_or(0.).max(0.),
        })
    }

    /// Something worth a full screen: it plays or waits, and has a name.
    pub fn has_media(&self) -> bool {
        self.state != Playback::Stopped && !self.title.is_empty()
    }

    /// Where the item is now, in seconds, counted on while it plays.
    pub fn position(&self) -> f64 {
        let since = if self.state == Playback::Playing {
            self.at.elapsed()
        } else {
            Duration::ZERO
        };
        let at = self.elapsed + since.as_secs_f64();
        if self.duration > 0. { at.min(self.duration) } else { at }
    }

    /// Title, line under it and a quieter third, whichever way round an episode was reported.
    pub fn lines(&self) -> (String, String, String) {
        match self.episode() {
            Some(e) => {
                let number = format!("Season {}, Episode {}", e.season, e.number);
                if e.name.is_empty() {
                    (e.series, number, String::new())
                } else {
                    (e.series, e.name, number)
                }
            }
            None => {
                let album = if self.album == self.title { String::new() } else { self.album.clone() };
                (self.title.clone(), self.artist.clone(), album)
            }
        }
    }

    /// The series and episode, when this is one. The Apple TV plugin sends the episode as the
    /// title and `Severance S2E4` as the artist; others send the series and `S2E4 · Woe's Hollow`.
    pub fn episode(&self) -> Option<Episode> {
        if let Some((series, last)) = self.artist.rsplit_once(' ')
            && let Some((season, number)) = season_episode(last)
        {
            return Some(Episode {
                series: series.trim().to_owned(),
                season,
                number,
                name: self.title.clone(),
            });
        }
        let (first, rest) = self.artist.split_once(' ').unwrap_or((&self.artist, ""));
        let (season, number) = season_episode(first)?;
        Some(Episode {
            series: self.title.clone(),
            season,
            number,
            name: rest
                .trim_start_matches(|c: char| c.is_whitespace() || "·-–—:".contains(c))
                .to_owned(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Episode {
    pub series: String,
    pub season: u32,
    pub number: u32,
    pub name: String,
}

/// `S2E4` → (2, 4)
fn season_episode(word: &str) -> Option<(u32, u32)> {
    let rest = word.strip_prefix(['S', 's'])?;
    let (season, number) = rest.split_once(['E', 'e'])?;
    Some((season.parse().ok()?, number.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reports_from_a_plugin() {
        let n = NowPlaying::parse(&json!({"type": "now_playing", "ts": 1030, "state": "playing",
            "device_id": "3", "title": "Teardrop", "artist": "Massive Attack", "app": "Music",
            "elapsed_s": 60, "duration_s": 330, "updated_ts": 1000}));
        assert!(n.has_media());
        assert!((90. ..91.).contains(&n.position()), "{}", n.position());
        // Paused stays where it was, and a report never runs past the end.
        let n = NowPlaying::parse(&json!({"state": "paused", "title": "x", "ts": 1030,
            "updated_ts": 1000, "elapsed_s": 60, "duration_s": 330}));
        assert_eq!(n.position(), 60.);
        let n = NowPlaying::parse(&json!({"state": "playing", "title": "x", "ts": 1030,
            "updated_ts": 1000, "elapsed_s": 320, "duration_s": 330}));
        assert_eq!(n.position(), 330.);
        // A Hub whose clock is not set
        let n = NowPlaying::parse(&json!({"state": "paused", "title": "x", "updated_ts": 5}));
        assert_eq!(n.position(), 0.);
        assert!(!NowPlaying::parse(&Value::Null).has_media());
        assert!(!NowPlaying::parse(&json!({"state": "stopped", "title": "x"})).has_media());
    }

    #[test]
    fn a_home_assistant_player() {
        let mut s = DeviceState {
            device: "9".into(),
            playing: Some("paused".into()),
            title: Some("Teardrop".into()),
            elapsed: Some(12.),
            duration: Some(330.),
            ..Default::default()
        };
        let n = NowPlaying::from_device(&s).unwrap();
        assert_eq!((n.title.as_str(), n.position()), ("Teardrop", 12.));
        s.available = Some(false);
        assert!(NowPlaying::from_device(&s).is_none());
    }

    #[test]
    fn episodes_either_way_round() {
        let named = |title: &str, artist: &str| NowPlaying {
            title: title.into(),
            artist: artist.into(),
            ..Default::default()
        };
        let episode = Some(Episode {
            series: "Severance".into(),
            season: 2,
            number: 4,
            name: "Woe's Hollow".into(),
        });
        assert_eq!(named("Woe's Hollow", "Severance S2E4").episode(), episode);
        assert_eq!(named("Severance", "S2E4 · Woe's Hollow").episode(), episode);
        assert_eq!(named("Severance", "S2E4").episode().unwrap().name, "");
        assert_eq!(named("Teardrop", "Massive Attack").episode(), None);
        assert_eq!(named("Dune", "").episode(), None);
    }
}
