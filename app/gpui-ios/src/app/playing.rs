//! What the running activity plays, for every layout that names it.

use gpui::{AppContext, Context, SharedString};

use super::HngApp;
use crate::hub::{NowPlaying, Playback};

impl HngApp {
    /// What the running activity plays: what the Hub resolved, else a Home Assistant player's.
    pub(super) fn media(&self) -> Option<NowPlaying> {
        if self.reported.has_media() {
            return Some(self.reported.clone());
        }
        let activity = self.running_activity()?;
        activity.device_ids.iter().find_map(|id| self.now_players.get(id)).cloned()
    }

    pub(super) fn now_playing_reported(&mut self, n: NowPlaying, cx: &mut Context<Self>) {
        self.reported = n;
        #[cfg(not(target_os = "android"))]
        self.find_cover(cx);
        #[cfg(target_os = "android")]
        cx.notify();
    }

    /// Asks the Hub once, when the event stream comes up: the stream only says what changes.
    pub(super) fn read_now_playing(&mut self, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.clone() else { return };
        self.tasks.push(cx.spawn(async move |this, cx| {
            let asked = cx.background_spawn(async move { hub.now_playing() }).await;
            // An older Hub has no answer, and the screen then shows the clock.
            let n = asked.unwrap_or_default();
            this.update(cx, |this, cx| {
                this.now_playing_reported(n, cx);
                cx.notify();
            })
            .ok();
        }));
    }

    /// What plays, in one line for a phone's remote and overview.
    pub(super) fn playing_line(&self) -> Option<SharedString> {
        let media = self.media().filter(|m| m.state == Playback::Playing)?;
        let (title, second, _) = media.lines();
        Some(if second.is_empty() { title } else { format!("{title} · {second}") }.into())
    }
}
