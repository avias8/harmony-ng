//! What plays, on a phone's remote: a card in the free room above the keys. A phone has no full
//! screen for it as an iPad has (`now_playing_screen.rs`), and looks up no covers.
use super::{HngApp, Tab, now_playing_screen::clock};
use crate::{
    hub::Playback,
    theme::{self, activity_colours, size},
    ui,
};
use gpui::{
    Context, Div, FontWeight, canvas, div, linear_color_stop, linear_gradient, prelude::*, px,
    relative, rgba,
};

/// The least room for the title, for a bar of the position too, and for everything.
const TITLE_ROOM: f32 = 74.;
const BAR_ROOM: f32 = 86.;
const FULL_ROOM: f32 = 128.;

impl HngApp {
    /// Whether the card moves on by itself, once a second.
    pub(super) fn phone_card_moves(&self) -> bool {
        self.phone_card_possible()
            && self.sheet.is_none()
            && self.phone_room >= BAR_ROOM
            && self.media().is_some_and(|m| m.state == Playback::Playing && m.duration > 0.)
    }

    fn phone_card_possible(&self) -> bool {
        self.phone_remote()
            && self.screen == super::Screen::Remote
            && !self.home_open
            && self.tab == Tab::Activity
            && self.running_activity().is_some()
    }

    /// Takes the room there is, and draws the card that fits in it.
    pub(super) fn phone_room(&self, cx: &mut Context<Self>) -> Div {
        let this = cx.entity().downgrade();
        let known = self.phone_room;
        // The room does not depend on what is in it, so this settles after one frame.
        let measure = canvas(
            move |bounds, _, cx| {
                let room = f32::from(bounds.size.height);
                if (room - known).abs() >= 1. {
                    cx.defer(move |cx| {
                        this.update(cx, |this, cx| {
                            this.phone_room = room;
                            cx.notify();
                        })
                        .ok();
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        div()
            .relative()
            .flex_1()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .justify_end()
            .items_center()
            .overflow_hidden()
            .child(measure)
            .child(self.phone_card().unwrap_or_else(|| self.sent_line()))
    }

    fn phone_card(&self) -> Option<Div> {
        if !self.phone_card_possible() || self.phone_room < TITLE_ROOM {
            return None;
        }
        let media = self.media()?;
        let now = self.now_summary()?;
        let icon = ui::activity_icon(self.running_activity()?);
        let (tint, accent) = activity_colours(icon);
        // A key just sent takes the place of the state for a moment, so nothing moves.
        let full = self.phone_room >= FULL_ROOM;
        let state = self.last_sent.clone().unwrap_or_else(|| {
            let state = match media.state {
                Playback::Paused => "Paused",
                Playback::Loading => "Loading…",
                _ => "Playing",
            };
            // Without room for its own line, the artist or app goes here.
            if full || now.detail.is_empty() {
                state.into()
            } else {
                format!("{state}  ·  {}", now.detail).into()
            }
        });
        let one_line = |d: Div| d.w_full().truncate();
        let position = now.progress.filter(|_| self.phone_room >= BAR_ROOM).map(|at| {
            let time = |s: String| {
                full.then(|| div().text_size(px(size::CAPTION)).text_color(theme::muted()).child(s))
            };
            div()
                .w_full()
                .pt_2()
                .flex()
                .items_center()
                .gap_3()
                .children(time(clock(media.position())))
                .child(
                    div().flex_1().h(px(4.)).rounded_full().bg(rgba(0xffffff24)).child(
                        div().h_full().w(relative(at)).rounded_full().bg(gpui::rgb(accent)),
                    ),
                )
                .children(time(format!("-{}", clock(media.duration - media.position()))))
        });
        Some(
            div()
                .w_full()
                .px_4()
                .py_3()
                .flex()
                .flex_col()
                .gap_0p5()
                .rounded(px(22.))
                .border_1()
                .border_color(rgba(0xffffff14))
                .bg(linear_gradient(
                    160.,
                    linear_color_stop(gpui::rgb(tint), 0.),
                    linear_color_stop(theme::card(), 1.),
                ))
                .child(
                    one_line(div())
                        .text_size(px(size::CAPTION))
                        .text_color(gpui::rgb(accent))
                        .child(state),
                )
                .child(
                    one_line(div())
                        .text_size(px(20.))
                        .line_height(px(26.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(now.title),
                )
                .when(full && !now.detail.is_empty(), |d| {
                    d.child(
                        one_line(div())
                            .text_size(px(size::SUBTITLE))
                            .text_color(theme::muted())
                            .child(now.detail),
                    )
                })
                .children(position),
        )
    }
}
