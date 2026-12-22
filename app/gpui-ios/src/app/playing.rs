//! What the running activity plays, for every layout that names it.

use gpui::{AppContext, Context, SharedString};
#[cfg(target_os = "android")]
use gpui::{
    ClickEvent, Div, FontWeight, ObjectFit, Stateful, StyledImage, div, img, linear_color_stop,
    linear_gradient, prelude::*, px, relative, rgba,
};

use super::HngApp;
#[cfg(target_os = "android")]
use super::{Screen, Tab, size, theme, ui};
#[cfg(target_os = "android")]
use crate::platform_actions::{Control, control};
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
        self.find_cover(cx);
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

    /// A tall phone has room above its keys for a card of what plays.
    #[cfg(target_os = "android")]
    pub(super) fn playing_card_shown(&self) -> bool {
        self.screen == Screen::Remote
            && (!self.home_open || self.dual_pane())
            && self.tab == Tab::Activity
            && self.device_page.is_none()
            // Then the line above the keys says that the Hub is away.
            && !self.hub_lost()
            && self.keymap.setup().favorites.is_empty()
            && self.keymap.setup().buttons.is_empty()
            && super::tablet::remote_height(self.viewport, self.dual_pane()) 
                >= 800. + 48. * self.more_device_lines()
            && self.media().is_some()
    }

    /// How many more lines than one the devices above the keys take, going by their names' length.
    #[cfg(target_os = "android")]
    fn more_device_lines(&self) -> f32 {
        let Some(activity) = self.running_activity() else { return 0. };
        // The narrowest these get where the card can show: the remote's pane, or a phone.
        let width = self.viewport.0.min(400.) - 32.;
        let (mut lines, mut used) = (0., 46.);
        for d in super::activity_devices(activity, &self.devices) {
            let name = crate::profiles::chip_name(&d.name).chars().count() as f32;
            let chip = (name * 7. + 26.).min(width * 0.42);
            if used + chip > width {
                lines += 1.;
                used = 0.;
            }
            used += chip + 6.;
        }
        lines
    }

    #[cfg(target_os = "android")]
    pub(super) fn playing_card(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let media = self.media().filter(|_| self.playing_card_shown())?;
        let icon = ui::activity_icon(self.running_activity()?);
        let (tint, accent) = theme::activity_colours(icon);
        let art = self.now_summary().and_then(|now| now.art);
        // A tablet shows the same over its whole screen.
        let opens = self.now_playing_possible();
        let (title, second, third) = media.lines();
        let paused = (media.state == Playback::Paused).then(|| "Paused".to_owned());
        let detail = paused.into_iter().chain([second, third, media.app.clone()])
            .filter(|s| !s.is_empty()).take(2).collect::<Vec<_>>().join("  ·  ");
        let (spoken, role) = if opens {
            (format!("Now playing: {title}. {detail}. Show full screen"), Control::Button)
        } else {
            (format!("Now playing: {title}. {detail}"), Control::Text)
        };
        Some(div().id("playing-card").children(control(&spoken, role))
            .when(opens, |d| {
                d.active(|s| s.opacity(0.85)).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    crate::haptics::tap();
                    this.open_now_playing(cx)
                }))
            })
            .w_full().p_4().rounded(px(24.)).border_1().border_color(rgba(0xffffff14))
            .bg(linear_gradient(120., linear_color_stop(gpui::rgb(tint), 0.),
                linear_color_stop(theme::card(), 1.)))
            .flex().flex_col().gap_3()
            .child(div().flex().items_center().gap_3()
                .child(match art {
                    Some((cover, aspect)) => {
                        let high = if opens { 64. } else { 44. };
                        div().flex_none().h(px(high)).w(px(high * aspect))
                            .child(img(cover).size_full().rounded(px(10.)).object_fit(ObjectFit::Cover))
                    }
                    None => div().size(px(44.)).flex_none().rounded(px(14.)).bg(rgba(0xffffff14))
                        .flex().items_center().justify_center()
                        .child(ui::icon(icon, 24., gpui::rgb(accent).into())),
                })
                .child(div().flex_1().min_w_0().flex().flex_col()
                    .child(div().truncate().text_size(px(size::ROW))
                        .font_weight(FontWeight::SEMIBOLD).child(title))
                    .when(!detail.is_empty(), |d| d.child(div().truncate()
                        .text_size(px(size::SUBTITLE)).text_color(theme::muted()).child(detail))))
                .when(opens, |d| d.child(ui::icon("expand", 18., gpui::white().opacity(0.6)))))
            .when(media.duration > 0., |d| {
                let at = (media.position() / media.duration).clamp(0., 1.) as f32;
                d.child(div().w_full().h(px(4.)).rounded_full().bg(rgba(0xffffff24))
                    .child(div().h_full().w(relative(at)).rounded_full().bg(gpui::rgb(accent))))
            }))
    }
}
