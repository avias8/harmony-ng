//! A tablet or an unfolded phone: the Hub and its remote on one screen. They sit side by
//! side in landscape. A tall tablet puts the remote below, within reach of both thumbs.
use super::{HngApp, Mode, Tab, activity_cards::panel, home_screen::Change, theme, ui};
use crate::{
    assets,
    platform_actions::{Control, control},
};
use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, Hsla, KeyDownEvent, KeyUpEvent, ObjectFit,
    SharedString, WindowInsets, div, img, linear_color_stop, linear_gradient, prelude::*, px, relative,
};

/// The remote keeps a phone's proportions. The Hub takes what is left.
pub(super) fn remote_width(available: f32) -> f32 {
    (available * 0.36).clamp(404., 460.)
}

/// A portrait tablet, tall enough for the activities above a whole remote.
pub(super) fn stacked((w, h): (f32, f32)) -> bool {
    w >= 600. && h >= 1000. && h > w
}

/// The room the Hub's own pane gets.
pub(super) fn hub_width(viewport: (f32, f32)) -> f32 {
    if stacked(viewport) { viewport.0 } else { viewport.0 - remote_width(viewport.0) }
}

/// The height of the page or pane that holds the remote.
pub(super) fn remote_height(viewport: (f32, f32), dual: bool) -> f32 {
    if dual && stacked(viewport) { stacked_height(viewport.1) } else { viewport.1 }
}

fn stacked_height(available: f32) -> f32 {
    (available * 0.5).clamp(700., 780.)
}

impl HngApp {
    /// The page takes a little of the running activity's colour.
    pub(super) fn page_glow(&self) -> Div {
        let running = self
            .running_activity()
            .map(|a| theme::activity_colours(ui::activity_icon(a)).0);
        let colour: Hsla = gpui::rgb(running.unwrap_or(0x122033)).into();
        div().absolute().top_0().left_0().right_0().h(relative(0.7)).bg(linear_gradient(
            180.,
            linear_color_stop(colour.opacity(0.55), 0.),
            linear_color_stop(colour.opacity(0.), 1.),
        ))
    }

    pub(super) fn dual_view(
        &mut self,
        scroll_id: &'static str,
        hub: AnyElement,
        snack: Option<impl IntoElement>,
        insets: WindowInsets,
        cx: &mut Context<Self>,
    ) -> Div {
        let safe = insets.safe_area;
        let bottom = safe.bottom.max(insets.ime.bottom);
        let typing = insets.ime.bottom > safe.bottom;
        let stacked = stacked(self.viewport);
        let remote_w = if stacked { 480. } else { remote_width(self.viewport.0) };
        // Short on a small tablet, so nothing needs scrolling to reach.
        let gap = if self.compact_remote() { 6. } else { 16. };

        let remote = match self.tab {
            Tab::Activity if self.loaded && self.resting() => self.resting_view(),
            _ => self.tab_view(remote_w, cx),
        };
        let remote_id = match (self.tab, self.mode) {
            (Tab::Favorites, _) => "pane-favorites",
            (Tab::Devices, _) => "pane-devices",
            (_, Mode::Buttons) => "pane-remote",
            _ => "pane-mode",
        };
        let dock = (!typing && self.sheet.is_none())
            .then(|| self.receiver_dock(cx))
            .flatten();
        let tabs = (!typing).then(|| self.tab_bar(safe.bottom, cx));
        let light = self.home_light();
        let sheet = self
            .sheet
            .map(|sheet| {
                let width = if stacked { self.viewport.0 } else { remote_w };
                self.sheet_view(sheet, width, safe.bottom, cx)
            });

        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                if this.focus.is_focused(window) {
                    this.hardware_key(&e.keystroke, true, e.is_held, cx);
                }
            }))
            .capture_any_mouse_down(cx.listener(|this, _, _, _| this.now_playing_touched()))
            .on_key_up(cx.listener(|this, e: &KeyUpEvent, window, cx| {
                if this.focus.is_focused(window) {
                    this.hardware_key(&e.keystroke, false, false, cx);
                }
            }))
            .size_full()
            .flex()
            .when(stacked, |d| d.flex_col())
            .bg(theme::canvas())
            .text_color(theme::text())
            .text_size(px(theme::size::ROW))
            .child(
                div()
                    .id("hub-pane")
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .when(!stacked, |d| d.h_full())
                    .flex()
                    .flex_col()
                    .items_center()
                    .pt(safe.top + px(8.))
                    .pl(safe.left + px(8.))
                    .pr_2()
                    .child(light)
                    .child(self.top_bar(true, cx).w_full().max_w(px(860.)))
                    .children(self.banner().map(|b| div().w_full().max_w(px(860.)).child(b)))
                    .child(
                        div()
                            .id(scroll_id)
                            .w_full()
                            .flex_1()
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .items_center()
                            .child(
                                div()
                                    .w_full()
                                    .max_w(px(860.))
                                    .px_4()
                                    .pt_2()
                                    .pb(if stacked { px(16.) } else { bottom + px(16.) })
                                    .child(hub),
                            ),
                    )
                    .children(snack),
            )
            .child(
                div()
                    .id("remote-pane")
                    .relative()
                    .flex_none()
                    .map(|d| {
                        if stacked {
                            d.w_full()
                                .h(px(stacked_height(self.viewport.1)) + safe.bottom)
                                .border_t_1()
                                .rounded_t(px(28.))
                        } else {
                            d.w(px(remote_w) + safe.right)
                                .pr(safe.right)
                                .h_full()
                                .border_l_1()
                                .pt(safe.top + px(8.))
                        }
                    })
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .bg(theme::nav())
                    .border_color(theme::border())
                    // The pane's round corners do not clip it.
                    .child(self.page_glow().when(stacked, |d| d.rounded_t(px(28.))))
                    .child(
                        div().id(remote_id).flex_1().overflow_y_scroll().child(
                            div()
                                .min_h_full()
                                .when(stacked, |d| d.w(px(remote_w)).mx_auto().pt_2())
                                .flex()
                                .flex_col()
                                .px_4()
                                .pt_2()
                                .pb(if typing { bottom + px(16.) } else { px(gap) })
                                .child(remote),
                        ),
                    )
                    .children(dock)
                    .children(tabs)
                    .when(sheet.is_some(), |d| {
                        d.children(crate::platform_actions::modal_start())
                    })
                    .children(sheet),
            )
    }

    /// The activities beside the remote, to change over without opening the carousel: small
    /// posters of its scenes.
    pub(super) fn activity_tiles(&self, editing: bool, cx: &mut Context<Self>) -> Div {
        let running = self.running_activity();
        let going = self.target.as_ref().or(self.pending.as_ref());
        let white = |alpha: f32| gpui::white().opacity(alpha);
        let mut tiles = div()
            .grid()
            .grid_cols(if hub_width(self.viewport) >= 700. { 3 } else { 2 })
            .gap_3();
        for (a, scene) in self.activities.iter().zip(self.scenes()) {
            let panel = panel(scene);
            let on = going.is_none() && running.is_some_and(|r| r.id == a.id);
            let starting = going == Some(&a.id);
            let line = if on {
                self.playing_line().unwrap_or_else(|| "On now".into())
            } else if starting {
                "Starting…".into()
            } else {
                self.used_devices(a)
            };
            let (id, name) = (a.id.clone(), a.name.clone());
            let change = Change::Activity { id: a.id.clone(), order: a.order.map(|o| o as u8) };
            let lit = on || starting;
            tiles = tiles.child(
                div()
                    .id(SharedString::from(format!("tile-{}", a.id)))
                    .children(control(&a.name, if on { Control::Selected } else { Control::Button }))
                    .relative()
                    .min_w_0()
                    // Two rows fit above the remote of an upright tablet.
                    .h(px(if stacked(self.viewport) { 150. } else { 188. }))
                    .p_4()
                    .flex()
                    .flex_col()
                    .rounded(px(24.))
                    .active(|s| s.opacity(0.7))
                    .child(
                        img(assets::scene(scene, "-square"))
                            .absolute()
                            .inset_0()
                            .size_full()
                            .rounded(px(24.))
                            .object_fit(ObjectFit::Cover),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .rounded(px(24.))
                            .border_1()
                            .border_color(white(if lit { 0.75 } else { 0.16 }))
                            .bg(linear_gradient(
                                180.,
                                linear_color_stop(panel.opacity(0.), 0.36),
                                linear_color_stop(panel.opacity(0.96), 0.8),
                            )),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .truncate()
                            .text_size(px(theme::size::ROW))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(a.name.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_size(px(theme::size::SUBTITLE))
                            .text_color(white(0.76))
                            .when(on, |d| d.child(ui::dot(theme::live())))
                            .when(starting, |d| d.child(ui::dot(theme::warning())))
                            .child(div().min_w_0().truncate().child(line)),
                    )
                    .when(editing, |d| {
                        d.child(
                            div()
                                .absolute()
                                .top(px(12.))
                                .right(px(12.))
                                .size(px(36.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .bg(panel.opacity(0.8))
                                .child(ui::icon("sliders", 20., gpui::white())),
                        )
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        crate::haptics::tap();
                        if editing {
                            this.edit_from_card(&name, change.clone(), cx);
                        } else {
                            this.activity_chosen(&id, cx);
                        }
                    })),
            );
        }
        tiles
    }

    /// Nothing is on and nothing is starting.
    fn resting(&self) -> bool {
        self.pending.is_none()
            && !matches!(self.current.state, 1 | 3)
            && self.running_activity().is_none()
    }

    /// The activities are already on the left, so the remote only says where to start.
    fn resting_view(&self) -> AnyElement {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_2()
            .child(
                div()
                    .size(px(88.))
                    .mb_3()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(theme::key())
                    .child(ui::icon("remote", 38., theme::muted())),
            )
            .child(
                div()
                    .text_size(px(theme::size::SHEET_TITLE))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .child("Everything’s off"),
            )
            .child(ui::subtitle("Choose an activity to bring up its remote."))
            .into_any_element()
    }
}
