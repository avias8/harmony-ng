//! Choosing an activity: large cards with the artwork of assets/activities, what is on now or on
//! its way above them, and the light of its colour behind the page.

use super::home_screen::Change;
use super::{HngApp, haptics, ui};
use crate::{
    hub::{Activity, activity_devices},
    platform_actions::{Control, control},
    theme::{self, size},
};
use gpui::{
    Animation, AnimationExt as _, AnyElement, ClickEvent, Context, Div, FontWeight, Hsla, ObjectFit, SharedString, Stateful, div,
    img, linear_color_stop, linear_gradient, prelude::*, px, rgb,
};
use std::time::Duration;

const GAP: f32 = 12.;

/// A card's colours, light corner first. The text on them is white.
pub(super) fn poster(art: &str) -> (u32, u32) {
    match art {
        "stream" => (0x4a56ea, 0x15184f),
        "movie" => (0x9a45d6, 0x33104f),
        "game" => (0x0fa277, 0x053a33),
        "vinyl" => (0xe9793a, 0x6d2013),
        "speaker" => (0xe0457a, 0x5c1035),
        _ => (0x1a7fdc, 0x0b2a66),
    }
}

/// How many cards go in each row: as even as they can be, the longer rows first, so that a row
/// of fewer has wider cards instead of a hole.
fn rows(count: usize, columns: usize) -> Vec<usize> {
    if count == 0 {
        return Vec::new();
    }
    let rows = count.div_ceil(columns.max(1));
    (0..rows)
        .map(|i| count / rows + usize::from(i < count % rows))
        .collect()
}

fn white(alpha: f32) -> Hsla {
    gpui::white().opacity(alpha)
}

fn face(art: &str) -> gpui::Background {
    let (light, dark) = poster(art);
    linear_gradient(
        150.,
        linear_color_stop(rgb(light), 0.),
        linear_color_stop(rgb(dark), 1.),
    )
}

/// The artwork in a soft light of its own, `side` wide and high. The light ends inside that, as
/// GPUI does not clip to a card's round corners.
pub(super) fn artwork(art: &'static str, side: f32) -> Div {
    div()
        .relative()
        .flex_none()
        .size(px(side))
        .child(img(crate::assets::ACTIVITY_LIGHT).absolute().inset_0().size_full().opacity(0.5))
        .child(
            img(crate::assets::activity(art))
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(ObjectFit::Contain),
        )
}

/// The artwork on a small tile of its card's colours, for a row of a list.
pub(super) fn small(art: &'static str, side: f32) -> Div {
    div()
        .flex_none()
        .size(px(side))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(side * 0.3))
        .bg(face(art))
        .child(artwork(art, side * 0.84))
}

/// The artwork of what is starting, large, with its light going out from it.
pub(super) fn starting(art: &'static str) -> Div {
    const SIDE: f32 = 200.;
    let mut view = div().relative().flex_none().size(px(SIDE));
    for i in 0..2usize {
        view = view.child(
            div().absolute().rounded_full().bg(rgb(poster(art).0)).with_animation(
                ("starting", i),
                Animation::new(Duration::from_millis(2600)).repeat(),
                move |el, t| {
                    let t = (t + i as f32 / 2.) % 1.;
                    let side = SIDE * (0.7 + 0.8 * t);
                    el.left(px((SIDE - side) / 2.))
                        .top(px((SIDE - side) / 2.))
                        .size(px(side))
                        .opacity(0.34 * (1. - t) * (t * 6.).min(1.))
                },
            ),
        );
    }
    view.child(artwork(art, SIDE).absolute().inset_0())
}

impl HngApp {
    /// The names of what an activity uses.
    fn used_devices(&self, a: &Activity) -> SharedString {
        // What tells it apart comes first: a TV and receiver are in almost every activity.
        let mut used = activity_devices(a, &self.devices);
        used.sort_by_key(|d| {
            self.activities.iter().filter(|a| a.device_ids.contains(&d.id)).count()
        });
        let names: Vec<_> = used.into_iter().map(|d| d.name).collect();
        if !names.is_empty() {
            names.join(", ").into()
        } else if a.device_ids.is_empty() {
            // Older configurations can have command sequences with devices but no deviceIds list.
            "Start activity".into()
        } else if a.device_ids.len() == 1 {
            "1 device".into()
        } else {
            format!("{} devices", a.device_ids.len()).into()
        }
    }

    /// The width and height for the overview's own things, inside the page's margins.
    pub(super) fn home_room(&self) -> (f32, f32) {
        let (w, _) = self.viewport;
        let w = if self.wide_panel() && !self.roomy() {
            (w - 48.) * 0.58
        } else {
            w.min(if crate::wall::is_ipad() { super::HOME_WIDTH } else { 640. }) - 32.
        };
        // Less the bar and the page's own margins.
        let bar = if self.roomy() { 20. } else { 52. };
        (w, self.page_height() - bar - 24.)
    }

    /// Every activity but `hidden` as a card. They fill `height` where they can, and scroll where
    /// they can't.
    pub(super) fn activity_cards(
        &self,
        hidden: Option<&str>,
        (width, height): (f32, f32),
        editing: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let shown: Vec<&Activity> =
            self.activities.iter().filter(|a| Some(a.id.as_str()) != hidden).collect();
        // A third card in a row where there is the width for it and two would not fit the height.
        let two = (height + GAP) / shown.len().div_ceil(2).max(1) as f32 - GAP;
        let columns = if width >= 560. && two < width * 0.28 && shown.len() > 4 { 3 } else { 2 };
        let rows = rows(shown.len(), columns);
        let fill = (height + GAP) / rows.len().max(1) as f32 - GAP;
        let narrowest = (width + GAP) / columns as f32 - GAP;
        let tall = fill.clamp(144., (narrowest * 0.98).clamp(176., 320.));
        let mut left = shown.into_iter();
        let mut list = div().flex().flex_col().gap(px(GAP));
        for n in rows {
            let wide = (width + GAP) / n as f32 - GAP;
            let mut line = div().flex().gap(px(GAP));
            for a in left.by_ref().take(n) {
                line = line.child(self.poster_card(a, wide, tall, editing, cx));
            }
            list = list.child(line);
        }
        list
    }

    fn poster_card(
        &self,
        a: &Activity,
        width: f32,
        height: f32,
        editing: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let art = ui::activity_art(a);
        let on = self.running_activity().is_some_and(|r| r.id == a.id);
        let large = height >= 210.;
        // Beside the text on a wide card, above it on others.
        let beside = width > height * 1.9;
        let text = if large && width >= 250. { 24. } else if large { 21. } else if width < 172. { 17. } else { 18. };
        // Long names take two lines, and the artwork makes room.
        let lines = if a.name.chars().count() as f32 * text * 0.5 > width - 28. { 2. } else { 1. };
        let side = if beside {
            height - 16.
        } else {
            (height - text * 1.2 * lines - if large { 52. } else { 40. }).min(width * 0.76)
        };
        let id = a.id.clone();
        let name = a.name.clone();
        let change = Change::Activity { id: a.id.clone(), order: a.order.map(|o| o as u8) };
        div()
            .id(SharedString::from(format!("activity-{}", a.id)))
            .children(control(&a.name, if on { Control::Selected } else { Control::Button }))
            .relative()
            .flex_1()
            .min_w_0()
            .h(px(height))
            .rounded(px(if large { 28. } else { 24. }))
            .bg(face(art))
            .border_1()
            .border_color(white(if on { 0.7 } else { 0.1 }))
            .hover(|s| s.border_color(white(0.3)))
            .active(|s| s.opacity(0.75))
            .child(
                div()
                    .absolute()
                    .top(px(if beside { 8. } else { 6. }))
                    .right(px(if beside { width * 0.06 } else { 8. }))
                    .child(artwork(art, side)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(if large { 20. } else { 14. }))
                    .bottom(px(if large { 18. } else { 12. }))
                    .right(px(if beside { side + width * 0.06 + 8. } else { 14. }))
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .text_size(px(text))
                            .line_height(px(text * 1.2))
                            .font_weight(FontWeight::BOLD)
                            .text_color(gpui::white())
                            .line_clamp(2)
                            .text_ellipsis()
                            .overflow_hidden()
                            .child(a.name.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(if large { size::BODY } else { size::SUBTITLE }))
                            .text_color(white(0.72))
                            .child(if on { "On now".into() } else { self.used_devices(a) }),
                    ),
            )
            .when(editing, |d| {
                d.child(
                    div()
                        .absolute()
                        .left(px(12.))
                        .top(px(12.))
                        .size(px(34.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(gpui::black().opacity(0.35))
                        .child(ui::icon("sliders", 18., gpui::white())),
                )
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                haptics::tap();
                if editing {
                    this.edit_from_card(&name, change.clone(), cx);
                } else {
                    this.activity_chosen(&id, cx);
                }
            }))
    }

    /// What is on now or on its way, with its artwork; with nothing on, what the page is for.
    /// `height` is what it takes.
    pub(super) fn home_top(
        &self,
        caption: SharedString,
        title: SharedString,
        activity: Option<&Activity>,
        starting: bool,
        controls: Div,
        width: f32,
    ) -> (Div, f32) {
        let large = width >= 560.;
        let Some(a) = activity else {
            let height = if large { 84. } else { 62. };
            return (
                div()
                    .h(px(height))
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(if large { 17. } else { size::BODY }))
                                    .text_color(white(0.62))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(caption),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(if large { 40. } else { 28. }))
                                    .line_height(px(if large { 50. } else { 36. }))
                                    .font_weight(FontWeight::BOLD)
                                    .child(title),
                            ),
                    )
                    .child(controls),
                height,
            );
        };
        let art = ui::activity_art(a);
        let height = if large { 264. } else { 212. };
        let side = (height - 16_f32).min(width * if large { 0.5 } else { 0.44 });
        let pad = if large { 28. } else { 18. };
        // A long name gets smaller letters and a third line.
        let long = title.chars().count() > if large { 34 } else { 18 };
        let (text, lines) = match (large, long) {
            (true, false) => (44., 2),
            (true, true) => (34., 3),
            (false, false) => (28., 2),
            (false, true) => (21., 3),
        };
        let view = div()
            .relative()
            .h(px(height))
            .rounded(px(if large { 32. } else { 28. }))
            .bg(face(art))
            .border_1()
            .border_color(white(0.14))
            .child(
                div()
                    .absolute()
                    .right(px(if large { width * 0.06 } else { 8. }))
                    .top(px(if large { 8. } else { 2. }))
                    .child(artwork(art, side)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(pad))
                    .top(px(pad))
                    .w(px((width - side - pad * 2.).max(width * 0.46)))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_size(px(if large { 17. } else { 14. }))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(white(0.82))
                            .child(ui::dot(if starting { theme::warning() } else { theme::live() }))
                            .child(div().min_w_0().truncate().child(caption)),
                    )
                    .child(
                        div()
                            .text_size(px(text))
                            .line_height(px(text * 1.17))
                            .font_weight(FontWeight::BOLD)
                            .text_color(gpui::white())
                            .line_clamp(lines)
                            .text_ellipsis()
                            .overflow_hidden()
                            .child(title),
                    ),
            )
            .child(div().absolute().left(px(pad)).bottom(px(pad)).child(controls));
        (view, height)
    }

    /// The light behind the page, in the colour of what is on or on its way.
    pub(super) fn home_light(&mut self) -> Div {
        let going = self.target.as_deref().or(self.pending.as_deref());
        let tint = match going {
            Some(id) => self.activities.iter().find(|a| a.id == id),
            None => self.running_activity(),
        }
        .map_or(0x3a4fd0, |a| poster(ui::activity_art(a)).0);
        let light = div().absolute().inset_0().overflow_hidden();
        #[cfg(not(target_os = "android"))]
        {
            if self.home.light.as_ref().is_none_or(|(of, _)| *of != tint) {
                self.home.light = crate::artwork::glow(tint).map(|image| (tint, image));
            }
            light.children(self.home.light.clone().map(|(_, image)| {
                img(image).size_full().object_fit(ObjectFit::Fill).opacity(0.62)
            }))
        }
        #[cfg(target_os = "android")]
        {
            let colour: Hsla = rgb(tint).into();
            light.bg(linear_gradient(
                160.,
                linear_color_stop(colour.opacity(0.34), 0.),
                linear_color_stop(colour.opacity(0.04), 0.75),
            ))
        }
    }

    /// 7.1: the remote's page with nothing running.
    pub(super) fn off_view(&mut self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let empty = self.activities.is_empty();
        let width = width - 32.;
        let (top, used) = self.home_top(
            "Everything’s off".into(),
            if empty { "Nothing to start yet" } else { "Choose an activity" }.into(),
            None,
            false,
            div(),
            width,
        );
        // Less both bars.
        let height = self.page_height() - 52. - 68. - 24. - used - 12.;
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(top)
            .child(if empty {
                ui::empty("tv", "No activities yet", "Make your first one on the Hub's web page.")
            } else {
                self.activity_cards(None, (width, height), false, cx)
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_leave_no_holes() {
        assert!(rows(0, 2).is_empty());
        assert_eq!(rows(1, 2), [1]);
        assert_eq!(rows(5, 2), [2, 2, 1]);
        assert_eq!(rows(4, 3), [2, 2]);
        assert_eq!(rows(5, 3), [3, 2]);
        assert_eq!(rows(7, 3), [3, 2, 2]);
    }
}
