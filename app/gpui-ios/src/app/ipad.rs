//! The iPad's own arrangement: with room for it, a sidebar with everything the Hub has stays on
//! the left, and the page beside it uses the whole height. Narrower windows keep the phone's tabs.

use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, Hsla, ObjectFit, Stateful, StyledImage, div,
    img, linear_color_stop, linear_gradient, prelude::*, px, relative, rgba,
};

use super::home_screen::activity_colours;
use super::navigation::{Tab, device_icon};
use super::{HngApp, Link, Mode, Screen};
use crate::haptics;
use crate::hub::Device;
use crate::platform_actions::{Control, control};
use crate::profiles::{self, Kind};
use crate::theme::{self, size};
use crate::ui;
use crate::wall;

/// How much of an upright iPad's height the touchpad takes.
pub(super) const PAD_SHARE: f32 = 0.38;
/// The narrowest window with a sidebar.
const ROOMY: f32 = 1000.;
/// What `transport_and_keypad` draws at a scale of 1: its width and height.
const KEYPAD: (f32, f32) = (416., 308.);

/// The sidebar's width in a window this wide; 0 without one.
pub(super) fn sidebar_width(window: f32) -> f32 {
    if window >= ROOMY { (window * 0.25).clamp(272., 320.) } else { 0. }
}

/// How much larger than a phone's the keys are, in this much room.
fn keypad_scale(w: f32, h: f32) -> f32 {
    (w / KEYPAD.0).min(h / KEYPAD.1).clamp(1., 1.4)
}

impl HngApp {
    /// Whether this screen, in this window, has the sidebar.
    pub(super) fn sidebar_for(&self, window: f32) -> f32 {
        let has = matches!(
            self.screen,
            Screen::Remote | Screen::HubPage | Screen::Remotes | Screen::Plugins
        );
        if has && wall::is_ipad() { sidebar_width(window) } else { 0. }
    }

    /// The remote, from whichever page is open. An install under way is not left.
    fn to_remote(&mut self, cx: &mut Context<Self>) -> bool {
        if self.plugins.installing() || !self.home.close_editor() {
            return false;
        }
        if self.screen != Screen::Remote {
            self.remotes.stop();
            self.show_remote(cx);
        }
        self.sheet = None;
        self.home_open = false;
        true
    }

    fn side_tab(&mut self, tab: Tab, device: Option<String>, cx: &mut Context<Self>) {
        if self.to_remote(cx) {
            self.tab = tab;
            self.open_device_page(device, cx);
        }
    }

    pub(super) fn sidebar(&mut self, top: gpui::Pixels, bottom: gpui::Pixels, cx: &mut Context<Self>) -> Div {
        let remote = self.screen == Screen::Remote;
        let page = remote && !self.home_open;
        let running = self.current.running_id().map(str::to_owned);
        let going = self.pending.as_ref().or(self.target.as_ref()).cloned();
        let open_device = (page && self.tab == Tab::Devices)
            .then(|| self.device_page.clone())
            .flatten();

        // The open row's place among the list's children.
        let mut row = 2;
        let mut open_row = 0;
        let mut list = div().flex().flex_col().px_3().pb_4().gap_0p5();
        list = list
            .child(
                side_row("side-overview", "home", "Overview", remote && self.home_open).on_click(
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        if this.to_remote(cx) {
                            this.open_home(cx);
                        }
                    }),
                ),
            )
            .child(
                side_row("side-favorites", "star", "Favorites", page && self.tab == Tab::Favorites)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.side_tab(Tab::Favorites, None, cx)
                    })),
            );

        if !self.activities.is_empty() {
            list = list.child(side_label("Activities"));
            row += 1;
        }
        let scenes = self.scenes();
        for (i, a) in self.activities.iter().enumerate() {
            let accent = activity_colours(ui::activity_icon(a)).1;
            let on = running.as_deref() == Some(a.id.as_str());
            if on && page && self.tab == Tab::Activity {
                open_row = row;
            }
            row += 1;
            let starting = going.as_deref() == Some(a.id.as_str()) && !on;
            let id = a.id.clone();
            list = list.child(
                side_item(("side-activity", i), &a.name, page && self.tab == Tab::Activity && on)
                    .child(super::activity_cards::small(scenes[i], 32.))
                    .child(div().flex_1().min_w_0().truncate().child(a.name.clone()))
                    .when(on, |d| d.child(ui::dot(theme::live())))
                    .when(starting, |d| {
                        d.child(
                            div()
                                .text_size(px(size::CAPTION))
                                .text_color(gpui::rgb(accent))
                                .child("Starting"),
                        )
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if !this.to_remote(cx) {
                            return;
                        }
                        this.tab = Tab::Activity;
                        this.open_device_page(None, cx);
                        if this.current.running_id() != Some(id.as_str()) && this.pending.is_none() {
                            this.start_activity(id.clone(), cx);
                        }
                    })),
            );
        }

        let devices: Vec<&Device> = self
            .devices
            .iter()
            .filter(|d| !d.hide_on_remote && !d.hide_in_devices_tab)
            .collect();
        if !devices.is_empty() {
            list = list.child(side_label("Devices"));
            row += 1;
        }
        for (i, d) in devices.into_iter().enumerate() {
            let id = d.id.clone();
            let on = open_device.as_deref() == Some(d.id.as_str());
            if on {
                open_row = row;
            }
            row += 1;
            list = list.child(
                side_item(("side-device", i), &d.name, on)
                    .child(side_icon(device_icon(d), 0x1c2739, 0x9fb0c8))
                    .child(div().flex_1().min_w_0().truncate().child(d.name.clone()))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.side_tab(Tab::Devices, Some(id.clone()), cx)
                    })),
            );
        }

        if self.side_scroll.0 != open_row {
            self.side_scroll.0 = open_row;
            self.side_scroll.1.scroll_to_item(open_row);
        }
        let side_scroll = self.side_scroll.1.clone();
        div()
            .flex()
            .flex_col()
            .bg(theme::nav())
            .border_r_1()
            .border_color(rgba(0xffffff0d))
            .pt(top)
            .child(self.side_header(cx))
            .child(
                list.id("sidebar")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&side_scroll),
            )
            .child(
                div()
                    .flex_none()
                    .px_3()
                    .pt_2()
                    .pb(bottom + px(12.))
                    .border_t_1()
                    .border_color(rgba(0xffffff0d))
                    .child(
                        side_row("side-hub", "sliders", "Hub settings", !remote)
                            .when(self.hubs.update_ready().is_some(), |d| {
                                d.child(
                                    div()
                                        .text_size(px(size::CAPTION))
                                        .text_color(theme::accent())
                                        .child("Update"),
                                )
                            })
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                if this.screen != Screen::HubPage
                                    && !this.plugins.installing()
                                    && this.home.close_editor()
                                {
                                    haptics::tap();
                                    this.remotes.stop();
                                    this.open_hub_page(cx);
                                }
                            })),
                    ),
            )
    }

    pub(super) fn page_glow(&self) -> Div {
        let running = self.running_activity().map(|a| activity_colours(ui::activity_icon(a)).0);
        let colour: Hsla = gpui::rgb(running.unwrap_or(0x122033)).into();
        div().absolute().top_0().left_0().right_0().h(relative(0.7)).bg(linear_gradient(
            180.,
            linear_color_stop(colour.opacity(0.55), 0.),
            linear_color_stop(colour.opacity(0.), 1.),
        ))
    }

    /// The Hub's name, which opens the Hubs screen, as in the phone's top bar.
    fn side_header(&self, cx: &mut Context<Self>) -> Div {
        let (colour, state) = match self.link {
            Link::Live => (theme::live(), "Connected"),
            Link::Connecting => (theme::warning(), "Connecting…"),
            Link::Lost(_) => (theme::warning(), "Reconnecting…"),
        };
        // The pages besides the remote do not follow the Hub.
        let follows = self.screen == Screen::Remote;
        let state = if follows {
            state.to_owned()
        } else {
            self.hub.as_ref().map(|h| crate::store::shown_address(&h.origin)).unwrap_or_default()
        };
        // In a window, iPadOS shows its buttons here.
        #[cfg(target_os = "ios")]
        let clear = f32::from(gpui_platform_ios::ios::window_controls_inset()) > 0.;
        #[cfg(not(target_os = "ios"))]
        let clear = false;
        div().px_3().pt(px(if clear { 44. } else { 10. })).pb_2().child(
            div()
                .id("side-hubs")
                .children(control("Choose another Hub", Control::Button))
                .flex()
                .items_center()
                .gap_3()
                .p_2()
                .rounded(px(16.))
                .hover(|s| s.bg(rgba(0xffffff0a)))
                .active(|s| s.opacity(0.7))
                .child(ui::hub_photo(44.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(18.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .truncate()
                                .child(self.hub_name.clone()),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .text_size(px(size::SUBTITLE))
                                .text_color(theme::muted())
                                .when(follows, |d| d.child(ui::dot(colour)))
                                .child(div().truncate().child(state)),
                        ),
                )
                .child(ui::icon("chevron-down", 16., theme::muted()))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    if !this.plugins.installing() {
                        this.remotes.stop();
                        this.show_hubs(cx)
                    }
                })),
        )
    }

    /// The remote beside the sidebar: what runs on the left, the keys large on the right, and
    /// both in the middle of the height.
    pub(super) fn roomy_controls(
        &mut self,
        header: Div,
        device_row: Option<Vec<Device>>,
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let page = self.page_device();
        let inner = width - 32.;
        let height = self.now.size.1 - 210.;
        let scale = keypad_scale(inner * 0.52, height * 0.8);
        let keys_w = KEYPAD.0 * scale;
        let left_w = inner - keys_w - 48.;

        let tabs = self.mode_tabs(cx);
        // A device has no row of devices, so its name takes that place.
        let (header, title) =
            if page.is_some() { (None, Some(header)) } else { (Some(header), None) };
        let bar = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .when(device_row.is_none(), |d| d.child(div().flex_1().min_w_0().children(title)))
            .when_some(device_row, |d, devices| {
                d.child(div().flex_1().min_w_0().child(self.device_row(&devices, cx)))
            })
            .when_some(tabs, |d, tabs| d.child(tabs.w(px(keys_w)).flex_none()));
        let status = div()
            .h(px(20.))
            .flex()
            .justify_center()
            .text_size(px(size::SUBTITLE))
            .text_color(theme::muted())
            .children(self.last_sent.clone());

        let mode = self.shown_mode();
        let body = if mode == Mode::Keyboard {
            div()
                .flex_1()
                .flex()
                .justify_center()
                .pt_8()
                .child(div().w_full().max_w(px(640.)).child(self.keyboard_view(cx)))
        } else {
            let (transport, keypad) = self.transport_and_keypad(keys_w + 32., scale, cx);
            let receiver = page.as_ref().filter(|d| profiles::kind(d) == Kind::Receiver).cloned();
            let right = match (mode, receiver) {
                (Mode::Touchpad, _) => self.touchpad_view(keys_w + 32., cx),
                (Mode::Gestures, _) => self.gestures_view(keys_w + 32., cx),
                (_, Some(device)) => self.volume_card(&device, cx),
                _ => keypad,
            };
            let left = match &page {
                Some(device) => div()
                    .child(self.device_panel(device, transport, None, left_w + 32., cx)),
                None => div()
                    .flex()
                    .flex_col()
                    .gap_5()
                    .child(self.now_card(left_w, (height * 0.42).min(height - 240.), cx))
                    .child(transport)
                    .children(self.quick_strip(left_w + 32., cx)),
            };
            div()
                .flex_1()
                .flex()
                // A device can have more commands than the height, and its keys stay at the top.
                .map(|d| if page.is_some() { d.items_start() } else { d.items_center() })
                .justify_between()
                .child(left.w(px(left_w)).flex_none())
                .child(div().w(px(keys_w)).flex_none().child(right))
        };
        div()
            .flex_1()
            .flex()
            .flex_col()
            .gap_5()
            .children(header)
            .child(bar)
            .child(body)
            .child(status)
            .into_any_element()
    }

    /// In one column on an iPad, how much larger the keys are, and the height left for a cover
    /// in the card above them. None where the phone's layout fills the height.
    pub(super) fn upright(&self, width: f32) -> Option<(f32, f32)> {
        if !wall::is_ipad() || width < 560. {
            return None;
        }
        let h = self.now.size.1;
        let scale = keypad_scale(width - 32., h * 0.34);
        // The bars, header, device row, tabs and transport, then the card's own text.
        let room = h - KEYPAD.1 * scale - 430. - 170.;
        (room >= 0.).then_some((scale, room))
    }

    /// The same for the touchpad of an activity: the height left for a cover above it.
    pub(super) fn over_pad(&self, width: f32) -> Option<f32> {
        if self.page_device().is_some() || self.wide_panel() {
            return None;
        }
        self.upright(width)?;
        // The bars, header, device row, tabs and the keys below, then the card's own text.
        let room = self.now.size.1 * (1. - PAD_SHARE) - 430. - 170.;
        (room >= 0.).then_some(room)
    }

    /// What plays, small, by the remote's keys: a tap opens it full screen. A cover is at most
    /// `cover_h` high.
    pub(super) fn now_card(&mut self, w: f32, cover_h: f32, cx: &mut Context<Self>) -> AnyElement {
        let Some(activity) = self.running_activity().cloned() else {
            return div().into_any_element();
        };
        let icon = ui::activity_icon(&activity);
        let (tint, accent) = activity_colours(icon);
        let card = div()
            .id("now-card")
            .relative()
            .children(control("Show full screen", Control::Button))
            .w_full()
            .flex()
            .flex_col()
            .rounded(px(26.))
            .overflow_hidden()
            .border_1()
            .border_color(rgba(0xffffff14))
            .bg(linear_gradient(
                160.,
                linear_color_stop(gpui::rgb(tint), 0.),
                linear_color_stop(theme::card(), 1.),
            ))
            .hover(|s| s.border_color(rgba(0xffffff30)))
            .active(|s| s.opacity(0.85))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                haptics::tap();
                this.open_now_playing(cx)
            }));
        let expand = div()
            .absolute()
            .top_4()
            .right_4()
            .child(ui::icon("expand", 18., gpui::white().opacity(0.6)));
        match self.now_summary() {
            Some(now) => {
                let accent = now.accent.unwrap_or(gpui::rgb(accent).into());
                // With the width for it, the text goes beside the cover, which then is larger.
                let beside = w >= 520.;
                let cover_h = if beside { cover_h + 110. } else { cover_h };
                let cover = now.art.filter(|_| cover_h >= 100.).map(|(image, aspect)| {
                    let widest = if beside { w * 0.5 } else { w - 40. };
                    let high = cover_h.min(420.).min(widest / aspect);
                    div().flex_none().flex().justify_center().map(|d| {
                        if beside { d.p_5().pr_2() } else { d.pt_5() }
                    }).child(
                        div()
                            .w(px(high * aspect))
                            .h(px(high))
                            .rounded(px(16.))
                            .shadow(vec![
                                // Beside the text it must end before the card's round corners,
                                // which do not clip it.
                                gpui::BoxShadow::new(
                                    px(0.),
                                    px(if beside { 0. } else { 8. }),
                                    accent.opacity(0.35),
                                )
                                .blur_radius(px(if beside { 22. } else { 48. })),
                            ])
                            .child(
                                img(image)
                                    .size_full()
                                    .rounded(px(16.))
                                    .object_fit(ObjectFit::Cover),
                            ),
                    )
                });
                card.when(beside, |d| d.flex_row().items_center())
                    .children(cover)
                    .child(expand)
                    .child(
                        div()
                            .p_5()
                            .when(beside, |d| d.flex_1().min_w_0())
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(px(if beside { 28. } else { 22. }))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .line_height(relative(1.2))
                                    .line_clamp(if beside { 4 } else { 2 })
                                    .child(now.title),
                            )
                            .when(!now.detail.is_empty(), |d| {
                                d.child(
                                    div()
                                        .text_size(px(size::BODY))
                                        .text_color(theme::muted())
                                        .truncate()
                                        .child(now.detail),
                                )
                            })
                            .children(now.progress.map(|at| {
                                div()
                                    .mt_3()
                                    .w_full()
                                    .h(px(4.))
                                    .rounded_full()
                                    .bg(rgba(0xffffff24))
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative(at))
                                            .rounded_full()
                                            .bg(accent),
                                    )
                            })),
                    )
                    .into_any_element()
            }
            None => card
                .child(expand)
                .h(px(cover_h.clamp(150., 240.)))
                .items_center()
                .justify_center()
                .gap_4()
                .child(ui::icon(icon, 64., gpui::rgb(accent).into()))
                .child(
                    div()
                        .text_size(px(size::BODY))
                        .text_color(theme::muted())
                        .child("Nothing reported as playing"),
                )
                .into_any_element(),
        }
    }
}

fn side_label(text: &'static str) -> Div {
    div()
        .px_3()
        .pt_5()
        .pb_1()
        .text_size(px(size::SUBTITLE))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::muted())
        .child(text)
}

fn side_item(id: impl Into<gpui::ElementId>, name: &str, open: bool) -> Stateful<Div> {
    div()
        .id(id)
        .children(control(name, if open { Control::Selected } else { Control::Button }))
        .h(px(48.))
        .flex_none()
        .px_2p5()
        .flex()
        .items_center()
        .gap_3()
        .rounded(px(14.))
        .text_size(px(size::ROW))
        .map(|d| {
            if open {
                d.bg(theme::key_raised()).font_weight(FontWeight::MEDIUM)
            } else {
                d.hover(|s| s.bg(rgba(0xffffff0a)))
            }
        })
        .active(|s| s.opacity(0.7))
}

fn side_row(id: &'static str, icon: &'static str, name: &'static str, open: bool) -> Stateful<Div> {
    side_item(id, name, open)
        .child(
            div().size(px(32.)).flex_none().flex().items_center().justify_center().child(ui::icon(
                icon,
                22.,
                if open { theme::accent() } else { theme::muted() },
            )),
        )
        .child(div().flex_1().min_w_0().truncate().child(name))
}

fn side_icon(icon: &'static str, tint: u32, accent: u32) -> Div {
    let accent: Hsla = gpui::rgb(accent).into();
    div()
        .size(px(32.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(10.))
        .bg(gpui::rgb(tint))
        .child(ui::icon(icon, 19., accent))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sidebar_only_where_the_remote_still_fits_beside_it() {
        assert_eq!(sidebar_width(834.), 0.);
        assert_eq!(sidebar_width(999.), 0.);
        for window in [1024., 1133., 1194., 1376.] {
            let page = window - sidebar_width(window);
            assert!(page >= 720., "{window}: {page}");
        }
    }

    #[test]
    fn keys_grow_with_the_room_but_not_past_a_hand() {
        assert_eq!(keypad_scale(300., 900.), 1.);
        assert!(keypad_scale(480., 500.) > 1.);
        assert_eq!(keypad_scale(2000., 2000.), 1.4);
    }
}
