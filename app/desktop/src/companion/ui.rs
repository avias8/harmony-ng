use super::*;
use crate::{
    icons::*,
    model::{number, text, Activity, Device},
};
use gpui::{
    linear_color_stop, linear_gradient, relative, rgba, Animation, AnimationExt, ElementId, Rgba,
};

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum Style {
    Normal,
    Accent,
    Danger,
    Selected,
    /// No fill until the pointer is over it, for the actions that matter least.
    Quiet,
}

pub fn line() -> Div {
    div().flex().items_center().min_w_0()
}
pub fn stack() -> Div {
    div().flex().flex_col().min_w_0()
}
pub fn fill() -> Div {
    div().flex_1().min_w_0()
}
pub fn small(label: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(13.))
        .line_height(px(19.))
        .text_color(theme::text_variant())
        .child(label.into())
}
pub fn title(label: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(20.))
        .line_height(px(27.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(label.into())
}
/// The name of the whole page, once at its top.
pub fn heading(label: impl Into<SharedString>) -> Div {
    title(label).text_size(px(26.)).line_height(px(36.))
}
pub fn caption(label: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(13.))
        .line_height(px(18.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::text_variant())
        .child(label.into())
}
pub fn card() -> Div {
    stack()
        .flex_none()
        .p(px(18.))
        .rounded(px(18.))
        .bg(theme::card())
        .border_1()
        .border_color(theme::divider())
        .gap_3()
}
pub fn dot(color: Rgba) -> Div {
    div().flex_none().size(px(7.)).rounded_full().bg(color)
}
/// An icon on a square of its own colour, at the start of a row or card.
pub fn icon_tile(name: &'static str, size: f32) -> Div {
    let tint = theme::tone(icon_tone(name));
    line()
        .flex_none()
        .justify_center()
        .size(px(size))
        .rounded(px(size * 0.3))
        .bg(theme::alpha(tint, 0.14))
        .child(glyph(name, theme::hex(tint), size * 0.52))
}
struct Hint(SharedString);

impl Render for Hint {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .font_family(hng_desktop::ui_font::family(cx))
            .max_w(px(330.))
            .rounded(px(8.))
            .px(px(10.))
            .py(px(6.))
            .shadow_lg()
            .bg(theme::key_raised())
            .border_1()
            .border_color(theme::border_subtle())
            .text_color(theme::text())
            .text_size(px(12.))
            .child(self.0.clone())
    }
}

pub fn hint(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> gpui::AnyView {
    let text = text.into();
    move |_, cx| cx.new(|_| Hint(text.clone())).into()
}

pub fn control(
    layout: Div,
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    enabled: bool,
    cx: &mut Context<Companion>,
    action: impl Fn(&mut Companion, &mut Window, &mut Context<Companion>) + 'static,
) -> scroll::Control {
    scroll::Control::new(ElementId::Name(id.into()), layout)
        .role(Role::Button)
        .aria_label(label.into())
        .border_1()
        .border_color(rgba(0))
        .when(enabled, |v| {
            v.tab()
                .cursor_pointer()
                .focus_visible(|s| s.border_color(theme::primary()))
                .active(|s| s.opacity(0.72))
                .on_click(cx.listener(move |this, _, window, cx| action(this, window, cx)))
        })
        .when(!enabled, |v| v.opacity(0.4))
}
pub fn button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    style: Style,
    enabled: bool,
    cx: &mut Context<Companion>,
    action: impl Fn(&mut Companion, &mut Window, &mut Context<Companion>) + 'static,
) -> AnyElement {
    icon_label_button(id, None, label, style, enabled, cx, action)
}
/// A button with an icon in front of its words.
pub fn icon_label_button(
    id: impl Into<SharedString>,
    icon: Option<&'static str>,
    label: impl Into<SharedString>,
    style: Style,
    enabled: bool,
    cx: &mut Context<Companion>,
    action: impl Fn(&mut Companion, &mut Window, &mut Context<Companion>) + 'static,
) -> AnyElement {
    let label = label.into();
    // Dark words on a faded bright fill can't be read.
    let style = if enabled || style != Style::Accent {
        style
    } else {
        Style::Normal
    };
    let (bg, fg, hover) = match style {
        Style::Normal => (theme::key(), theme::text(), theme::key_raised()),
        Style::Selected => (
            theme::primary_container(),
            theme::on_primary_container(),
            theme::mix(theme::primary_container(), theme::primary(), 0.16),
        ),
        Style::Accent => (
            theme::primary(),
            theme::on_primary(),
            theme::primary_hover(),
        ),
        Style::Danger => (
            theme::power_container(),
            theme::error(),
            theme::mix(theme::power_container(), theme::error(), 0.16),
        ),
        Style::Quiet => (rgba(0), theme::text_variant(), theme::key()),
    };
    let layout = line()
        .justify_center()
        .flex_none()
        .gap(px(7.))
        .h(px(36.))
        .px(px(14.))
        .rounded(px(10.))
        .map(|v| {
            if style == Style::Accent {
                v.bg(theme::ok_face())
            } else {
                v.bg(bg)
            }
        })
        .text_color(fg)
        .font_weight(FontWeight::MEDIUM)
        .text_size(px(13.))
        .when_some(icon, |v, icon| v.child(glyph(icon, theme::hex(fg), 15.)))
        .child(label.clone())
        .when(enabled, |v| v.hover(|s| s.bg(hover)));
    control(layout, id, label, enabled, cx, action)
        // The usual ring can't be seen around the same colour.
        .when(enabled && style == Style::Accent, |v| {
            v.focus_visible(|s| s.border_color(theme::text()))
        })
        .into_any_element()
}
/// The track that holds the [`segment`]s of one choice.
pub fn segments() -> Div {
    line()
        .flex_none()
        .p(px(3.))
        .gap(px(2.))
        .rounded(px(11.))
        .bg(theme::key())
}
pub fn segment(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    selected: bool,
    enabled: bool,
    cx: &mut Context<Companion>,
    action: impl Fn(&mut Companion, &mut Window, &mut Context<Companion>) + 'static,
) -> AnyElement {
    let label = label.into();
    let layout = line()
        .justify_center()
        .flex_1()
        .h(px(30.))
        .px(px(14.))
        .rounded(px(8.))
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if selected {
            theme::on_primary_container()
        } else {
            theme::text_variant()
        })
        .when(selected, |v| v.bg(theme::primary_container()))
        .when(!selected && enabled, |v| {
            v.hover(|s| s.bg(theme::key_raised()).text_color(theme::text()))
        })
        .child(div().whitespace_nowrap().child(label.clone()));
    control(layout, id, label, enabled, cx, action)
        .aria_selected(selected)
        .into_any_element()
}
pub fn icon_button(
    id: impl Into<SharedString>,
    name: &'static str,
    label: &'static str,
    enabled: bool,
    cx: &mut Context<Companion>,
    action: impl Fn(&mut Companion, &mut Window, &mut Context<Companion>) + 'static,
) -> AnyElement {
    control(
        line()
            .size(px(34.))
            .justify_center()
            .rounded(px(10.))
            .flex_none()
            .when(enabled, |v| v.hover(|s| s.bg(theme::key_raised())))
            .child(glyph(name, MUTED, 17.)),
        id,
        label,
        enabled,
        cx,
        action,
    )
    .tooltip(hint(match crate::leave::key_name(label) {
        Some(key) => format!("{label}  ({key})"),
        None => label.into(),
    }))
    .into_any_element()
}
pub fn warning(message: &str) -> Div {
    div()
        .flex()
        .flex_none()
        .items_start()
        .gap(px(10.))
        .rounded(px(12.))
        .bg(theme::warning_container())
        .border_1()
        .border_color(theme::alpha(theme::warning(), 0.25))
        .px(px(14.))
        .py(px(11.))
        .text_size(px(13.))
        .line_height(px(19.))
        .child(div().flex_none().pt(px(2.)).child(glyph(
            "alert",
            theme::hex(theme::warning()),
            15.,
        )))
        .child(div().flex_1().min_w_0().child(message.to_owned()))
}
/// A [`warning`] under the bar of a screen.
pub fn notice(message: &str) -> Div {
    div()
        .flex_none()
        .px(px(16.))
        .pt(px(12.))
        .child(warning(message))
}
/// The bar of a screen that covers the main window: the way back, what it is, and its actions.
pub fn page_bar(
    back: AnyElement,
    name: impl Into<SharedString>,
    about: impl Into<SharedString>,
) -> Div {
    let about = about.into();
    line()
        .flex_none()
        .h(px(64.))
        .px(px(14.))
        .gap(px(8.))
        .bg(theme::bar())
        .border_b_1()
        .border_color(theme::divider())
        .child(back)
        .child(
            stack()
                .flex_1()
                .pl(px(4.))
                .child(
                    div()
                        .truncate()
                        .text_size(px(17.))
                        .line_height(px(23.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name.into()),
                )
                .when(!about.is_empty(), |v| {
                    v.child(
                        small(about)
                            .text_size(px(12.))
                            .line_height(px(17.))
                            .truncate(),
                    )
                }),
        )
}
/// The app's own icon, as its launcher shows it.
fn mark(size: f32) -> impl IntoElement {
    static MARK: std::sync::LazyLock<std::sync::Arc<gpui::RenderImage>> =
        std::sync::LazyLock::new(|| {
            hng_desktop::bundled_image(
                gpui::ImageFormat::Svg,
                include_bytes!("../../linux/harmony-ng-companion.svg"),
            )
        });
    gpui::img(MARK.clone()).size(px(size)).flex_none()
}
fn label_row(name: &str, icon: &'static str, selected: bool) -> Div {
    line()
        .flex_none()
        .gap(px(10.))
        .rounded(px(10.))
        .px(px(7.))
        .h(px(38.))
        .w_full()
        .text_color(if selected {
            theme::on_primary_container()
        } else {
            theme::text()
        })
        .when(selected, |v| {
            v.bg(theme::running()).font_weight(FontWeight::MEDIUM)
        })
        .when(!selected, |v| v.hover(|s| s.bg(theme::key())))
        .child(icon_tile(icon, 26.))
        .child(div().flex_1().truncate().child(name.to_owned()))
}
/// Light that fades from the key just used, whether by mouse or keyboard. `count` starts it again.
fn glow(count: usize) -> AnyElement {
    div()
        .absolute()
        .inset_0()
        .rounded_full()
        .bg(theme::alpha(theme::text(), 0.28))
        .with_animation(
            ("glow", count),
            Animation::new(Duration::from_millis(420)).with_easing(gpui::ease_out_quint()),
            |light, t| light.opacity(1. - t),
        )
        .into_any_element()
}
/// Breathes while `active`, for something the Hub is still busy with.
fn breathe(id: &'static str, active: bool, what: Div) -> AnyElement {
    if !active {
        return what.into_any_element();
    }
    what.with_animation(
        id,
        Animation::new(Duration::from_millis(1600))
            .repeat()
            .with_max_fps(30.)
            .with_easing(gpui::pulsating_between(0.45, 1.)),
        |what, t| what.opacity(t),
    )
    .into_any_element()
}
/// A thin bar that moves while the Hub works.
fn progress(active: bool) -> Div {
    let track = div()
        .relative()
        .w_full()
        .h(px(2.))
        .flex_none()
        .overflow_hidden();
    track.when(active, |v| {
        v.child(
            div()
                .absolute()
                .top_0()
                .h_full()
                .w(relative(0.3))
                .rounded_full()
                .bg(theme::primary())
                .with_animation(
                    "progress",
                    Animation::new(Duration::from_millis(1300))
                        .repeat()
                        .with_max_fps(40.)
                        .with_easing(gpui::ease_in_out),
                    |bar, t| bar.left(relative(-0.3 + 1.3 * t)),
                ),
        )
    })
}
/// A command as words: "InputHDMI2" reads "Input HDMI2" and "PowerOn" reads "Power on".
pub fn command_words(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let before = i.checked_sub(1).map(|n| chars[n]);
        let after = chars.get(i + 1);
        // HDMI1, but not F1: a letter alone and its number are one name.
        let words =
            i >= 2 && chars[i - 1].is_ascii_alphabetic() && chars[i - 2].is_ascii_alphabetic();
        if c == '_' {
            out.push(' ');
        } else if c.is_ascii_digit() && words {
            out.push(' ');
            out.push(c);
        } else if c.is_ascii_uppercase()
            && before.is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        {
            out.push(' ');
            if after.is_some_and(char::is_ascii_lowercase) {
                out.push(c.to_ascii_lowercase());
            } else {
                out.push(c);
            }
        } else {
            out.push(c);
        }
    }
    let mut chars = out.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => out,
    }
}
#[test]
fn commands_read_as_words() {
    for (name, words) in [
        ("PowerOn", "Power on"),
        ("DirectionUp", "Direction up"),
        ("InputHDMI2", "Input HDMI 2"),
        ("Number10", "Number 10"),
        ("F1", "F1"),
        ("vol_up", "Vol up"),
        ("HDMI 1", "HDMI 1"),
        ("Netflix", "Netflix"),
        ("", ""),
    ] {
        assert_eq!(command_words(name), words);
    }
}

/// An input after the word "Input", which many of their commands start with.
pub fn input_words(name: &str) -> String {
    let words = command_words(name);
    match words.strip_prefix("Input ") {
        Some(rest) => command_words(rest),
        None => words,
    }
}
#[test]
fn an_input_is_not_called_input_twice() {
    assert_eq!(input_words("InputMedia"), "Media");
    assert_eq!(input_words("InputHDMI1"), "HDMI 1");
    assert_eq!(input_words("HDMI 1"), "HDMI 1");
    assert_eq!(input_words("Input"), "Input");
}

/// Whether a search finds this command: by its name as the Hub or as the app writes it, or by how
/// it is sent. `query` is in lower case.
fn found(cmd: &crate::model::Command, query: &str) -> bool {
    query.is_empty()
        || format!(
            "{} {} {}",
            cmd.name,
            command_words(&cmd.name),
            cmd.subtitle()
        )
        .to_lowercase()
        .contains(query)
}

/// The sidebar's width.
const SIDEBAR: f32 = 256.;
/// The remote's size at scale 1.
const PAD: (f32, f32) = (420., 540.);
/// Every key of the remote.
const PAD_KEYS: [&str; 24] = [
    "Back",
    "Home",
    "Menu",
    "VolumeUp",
    "VolumeMute",
    "VolumeDown",
    "ChannelUp",
    "Exit",
    "ChannelDown",
    "DirectionUp",
    "DirectionDown",
    "DirectionLeft",
    "DirectionRight",
    "Select",
    "Rewind",
    "Play",
    "PlayPause",
    "Pause",
    "Stop",
    "FastForward",
    "SkipBack",
    "Guide",
    "Info",
    "SkipForward",
];

/// The running activity's state, in the words the web app uses.
impl Companion {
    /// What the running activity is up to. Without a connection that is only what was last heard.
    fn phase(&self, hub: &Hub) -> (&'static str, Rgba) {
        if !self.online {
            return ("Last seen running", theme::text_variant());
        }
        let words = match hub.state.phase {
            1 => "Starting…",
            3 => "Turning off…",
            _ => "Running",
        };
        let color = if hub.state.phase == 2 {
            theme::live()
        } else {
            theme::warning()
        };
        (words, color)
    }
    /// Whether the Hub is starting or turning off what runs.
    fn switching(&self, hub: &Hub) -> bool {
        self.online && matches!(hub.state.phase, 1 | 3)
    }
    fn phase_dot(&self, id: &'static str, hub: &Hub) -> AnyElement {
        breathe(id, self.switching(hub), dot(self.phase(hub).1))
    }
    pub fn connect_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let enabled = self.pending.is_none();
        let narrow = self.width < 810.;
        let mut content = stack().w_full().max_w(px(444.)).gap_4().flex_none();
        let mut info = stack().w(px(286.)).flex_none().gap_3();
        if self.login.is_some() {
            content = content
                .child(title("Sign in to your Hub"))
                .child(small(self.form.title()))
                .child(self.form.render(!enabled, cx));
            #[cfg(target_os = "macos")]
            if enabled
                && !self.preview_only
                && self
                    .form
                    .selection
                    .as_ref()
                    .and_then(|s| s.target.as_ref())
                    .is_some_and(|t| t.identified())
            {
                content = content.child(line().child(account_form::action(
                    "companion-autofill",
                    "AutoFill with Passwords",
                    cx,
                    |this, cx| {
                        let origin = this.login.clone();
                        let session = this.session;
                        let attempt = this.form.attempt.clone();
                        cx.spawn(async move |this, cx| {
                            let result = hng_apple_passwords::pick().await;
                            let _ = this.update(cx, |s, cx| {
                                if s.session != session
                                    || s.login != origin
                                    || s.pending.is_some()
                                    || s.hub.is_some()
                                    || !s.form.attempt.current(&attempt)
                                {
                                    return;
                                }
                                match result {
                                    Ok(Some(login)) => {
                                        s.form.autofill(&login.username, &login.password, cx);
                                        s.problem = None;
                                    }
                                    Ok(None) => return,
                                    Err(help) => s.problem = Some(help.into()),
                                }
                                cx.notify();
                            });
                        })
                        .detach();
                    },
                )));
            }
        } else {
            let mut found = stack().gap_2().child(
                line()
                    .justify_between()
                    .child(caption(if self.searching {
                        "Searching this network…"
                    } else {
                        "Nearby Hubs"
                    }))
                    .child(icon_button(
                        "scan",
                        "refresh",
                        "Search again",
                        !self.searching && enabled,
                        cx,
                        |this, _, cx| this.discover(cx),
                    )),
            );
            if self.nearby.is_empty() {
                found = found.child(
                    line()
                        .gap_3()
                        .p_3()
                        .rounded(px(14.))
                        .border_1()
                        .border_dashed()
                        .border_color(theme::border_subtle())
                        .child(glyph("hub", MUTED, 24.))
                        .child(
                            small(if self.searching {
                                "Hubs on this network appear here."
                            } else {
                                "No Hubs found yet. Check Wi-Fi or enter the address below."
                            })
                            .flex_1()
                            .min_w_0(),
                        ),
                );
            }
            for (n, hub) in self.nearby.iter().enumerate() {
                let address = hub.address.to_string();
                let ram = hng_core::hub::account::ram::label(
                    self.confirmed.lookup(&hub.id, std::slice::from_ref(hub)),
                );
                let detail = match &hub.version {
                    Some(v) => format!("{address} · v{v}"),
                    None => address.clone(),
                };
                let row = line()
                    .p_3()
                    .flex_none()
                    .rounded(px(14.))
                    .bg(theme::key())
                    .hover(|s| s.bg(theme::key_raised()))
                    .gap_3()
                    .child(
                        line()
                            .flex_none()
                            .justify_center()
                            .size(px(42.))
                            .rounded(px(12.))
                            .bg(theme::alpha(theme::primary(), 0.14))
                            .child(glyph("hub", BLUE, 23.)),
                    )
                    .child(
                        stack()
                            .flex_1()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(hub.name.clone()),
                            )
                            .child(small(detail.clone()).truncate()),
                    )
                    .child(small(ram).flex_none())
                    .child(glyph("DirectionRight", MUTED, 15.));
                found = found.child(control(
                    row,
                    format!("found-{n}"),
                    format!("Connect to {} · {ram} · {detail}", hub.name),
                    enabled,
                    cx,
                    move |this, _, cx| {
                        set(&this.address, &address, cx);
                        this.connect(cx);
                    },
                ));
            }
            content = content
                .child(title("Connect to a Hub"))
                .child(found)
                .when(enabled, |v| {
                    v.child(
                        stack()
                            .gap_2()
                            .child(caption("Address"))
                            .child(self.address.clone())
                            .child(small(
                                "A Hub on this network, or an HTTPS address you trust. \
                                 Add a port if it isn’t 8089 for HTTP or 443 for HTTPS.",
                            )),
                    )
                })
                .when(!enabled, |v| v.child(small("Checking the selected Hub…")));
            if account_form::supports_saved(CLIENT) && enabled {
                content = content.child(line().child(account_form::action(
                    "saved-hubs",
                    if self.saved.is_some() {
                        "Hide saved accounts"
                    } else {
                        "Saved accounts on this computer"
                    },
                    cx,
                    |this, cx| this.saved_accounts(cx),
                )));
                if let Some(saved) = &self.saved {
                    content=content.child(small(if saved.is_empty(){"No accounts remembered by Companion."}
                        else{"Forget removes access from this computer only. Connect and sign out to request revocation on the Hub."}));
                    for (i, p) in saved.iter().cloned().enumerate() {
                        let confirm = self.forget.as_ref() == Some(&p);
                        let mut actions = line().gap_2().child(account_form::action(
                            ("forget-profile", i),
                            if confirm {
                                "Confirm local removal"
                            } else {
                                "Forget this Hub"
                            },
                            cx,
                            {
                                let item = p.clone();
                                move |this, cx| this.forget_account(item.clone(), cx)
                            },
                        ));
                        if confirm {
                            actions = actions.child(account_form::action(
                                "cancel-removal",
                                "Cancel",
                                cx,
                                |this, cx| {
                                    this.forget = None;
                                    cx.notify()
                                },
                            ))
                        }
                        content = content
                            .child(small(format!(
                                "{} · {} · {}",
                                p.name, p.address, p.username
                            )))
                            .child(actions);
                    }
                }
            }
        }
        content = content
            .when_some(self.problem.as_ref(), |v, m| v.child(warning(m)))
            .child(
                line()
                    .justify_between()
                    .gap_2()
                    .child(button(
                        "connect-back",
                        if self.login.is_some() {
                            "Back"
                        } else {
                            "Try the demo"
                        },
                        Style::Quiet,
                        enabled,
                        cx,
                        |this, w, cx| {
                            if this.login.is_some() {
                                this.disconnect(cx)
                            } else {
                                this.open_demo(w, cx)
                            }
                        },
                    ))
                    .child(button(
                        "connect",
                        self.pending.unwrap_or(if self.login.is_some() {
                            "Sign in once"
                        } else {
                            "Connect"
                        }),
                        Style::Accent,
                        enabled,
                        cx,
                        |this, _, cx| this.connect(cx),
                    )),
            );
        info = info
            .child(mark(52.))
            .child(
                heading("Harmony-NG Companion")
                    .text_size(px(30.))
                    .line_height(px(37.)),
            )
            .child(
                small("Control activities, devices and remotes on a Hub running Harmony-NG.")
                    .text_size(px(15.))
                    .line_height(px(23.)),
            )
            .child(div().my_2().child(hub_art()))
            .child(small(
                "For a stock Logitech Hub, use Harmony-NG Setup first.",
            ));
        scroll::area(
            "connect-scroll",
            div().size_full(),
            line()
                .w_full()
                .min_h_full()
                .justify_center()
                .p(px(if narrow { 20. } else { 38. }))
                .gap(px(72.))
                .when(!narrow, |v| v.child(info))
                .child(
                    stack()
                        .w_full()
                        .max_w(px(472.))
                        .gap_5()
                        .when(narrow, |v| {
                            v.child(
                                line()
                                    .gap_3()
                                    .child(mark(36.))
                                    .child(title("Harmony-NG Companion")),
                            )
                        })
                        .child(
                            card()
                                .rounded(px(24.))
                                .p(px(if narrow { 19. } else { 28. }))
                                .child(content),
                        ),
                ),
        )
        .into_any_element()
    }

    fn compact(&self) -> bool {
        self.width < 760.
    }
    pub fn split(&self) -> bool {
        self.width >= 1000.
    }
    /// The space beside the sidebar.
    fn content_width(&self) -> f32 {
        if self.compact() {
            self.width
        } else {
            self.width - SIDEBAR
        }
    }
    fn connection(&self) -> (&'static str, Rgba) {
        if self.demo() {
            ("Demo", theme::warning())
        } else if !self.online {
            ("Offline", theme::error())
        } else if self.live {
            ("Connected", theme::live())
        } else {
            ("Connected, checking for changes", theme::primary())
        }
    }
    /// The Hub's name and connection. It opens the menu with everything about the connection.
    fn hub_button(&self, hub: &Hub, cx: &mut Context<Self>) -> AnyElement {
        let (status, color) = self.connection();
        let row = line()
            .flex_1()
            .gap(px(11.))
            .h(px(52.))
            .px(px(8.))
            .rounded(px(12.))
            .hover(|s| s.bg(theme::key()))
            .when(self.menu, |v| v.bg(theme::key()))
            .child(mark(32.))
            .child(
                stack()
                    .flex_1()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(15.))
                            .line_height(px(21.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(hub.name.clone()),
                    )
                    .child(
                        line()
                            .gap(px(6.))
                            .child(dot(color))
                            .child(small(status).text_size(px(12.)).truncate()),
                    ),
            )
            .child(glyph("DirectionDown", MUTED, 14.));
        control(
            row,
            "hub-menu",
            format!("{}, {status}. Hub menu", hub.name),
            true,
            cx,
            |this, _, cx| {
                this.menu = !this.menu;
                cx.notify()
            },
        )
        .aria_expanded(self.menu)
        .into_any_element()
    }
    fn hub_menu(&self, hub: &Hub, cx: &mut Context<Self>) -> Div {
        let can_leave = self.pending.is_none();
        let about = match hub.ram_mb {
            None if hub.version.is_empty() => "Version unknown".into(),
            None => format!("v{}", hub.version),
            Some(_) => hub.subtitle(true),
        };
        let item = |id: &'static str,
                    icon: &'static str,
                    label: &'static str,
                    cx: &mut Context<Self>,
                    action: fn(&mut Self, &mut Context<Self>)| {
            control(
                line()
                    .gap(px(11.))
                    .h(px(36.))
                    .px(px(10.))
                    .rounded(px(8.))
                    .when(can_leave, |v| v.hover(|s| s.bg(theme::key_raised())))
                    .child(glyph(icon, MUTED, 16.))
                    .child(div().flex_1().child(label))
                    .children(
                        crate::leave::key_name(label).map(|key| small(key).text_size(px(12.))),
                    ),
                id,
                label,
                can_leave,
                cx,
                move |this, _, cx| {
                    this.menu = false;
                    action(this, cx);
                    cx.notify()
                },
            )
        };
        let rule = || div().my(px(6.)).h(px(1.)).bg(theme::divider());
        let mut looks = segments().w_full().bg(theme::canvas());
        for look in [Look::System, Look::Dark, Look::Light] {
            looks = looks.child(segment(
                look.label(),
                look.label(),
                self.look == look,
                true,
                cx,
                move |this, w, cx| this.set_look(look, w, cx),
            ));
        }
        stack()
            .occlude()
            .w(px(268.))
            .p(px(7.))
            .rounded(px(14.))
            .bg(theme::card())
            .border_1()
            .border_color(theme::border_subtle())
            .shadow_lg()
            .child(
                stack()
                    .px(px(10.))
                    .py(px(6.))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .child("Harmony-NG Hub"),
                    )
                    .child(small(about).text_size(px(12.))),
            )
            .child(rule())
            .when(!self.demo(), |v| {
                v.child(item("refresh", "refresh", "Refresh", cx, |this, cx| {
                    this.refresh(cx)
                }))
            })
            .when(self.client.as_ref().is_some_and(Client::remembered), |v| {
                v.child(item(
                    "choose-another",
                    "switch",
                    "Switch Hub",
                    cx,
                    |this, cx| this.switch_hub(cx),
                ))
            })
            .when(!self.preview_only, |v| {
                let (icon, label) = if self.demo() {
                    ("Exit", "Exit demo")
                } else if self.client.as_ref().is_some_and(Client::signed_in) {
                    ("Exit", "Sign out")
                } else {
                    ("switch", "Switch Hub")
                };
                v.child(item("disconnect", icon, label, cx, |this, cx| {
                    this.disconnect(cx)
                }))
            })
            .when(!(self.demo() && self.preview_only), |v| v.child(rule()))
            .child(
                stack()
                    .gap(px(7.))
                    .px(px(6.))
                    .pb(px(5.))
                    .child(small("Appearance").text_size(px(12.)).px(px(4.)))
                    .child(looks),
            )
    }
    /// The bar of a narrow window, which has no room for the sidebar.
    fn header(&self, hub: &Hub, cx: &mut Context<Self>) -> Div {
        line()
            .h(px(64.))
            .flex_none()
            .px(px(10.))
            .gap(px(4.))
            .bg(theme::nav())
            .border_b_1()
            .border_color(theme::divider())
            .child(icon_button(
                "drawer",
                if self.sidebar { "close" } else { "Menu" },
                if self.sidebar {
                    "Close the list"
                } else {
                    "Browse Hub"
                },
                true,
                cx,
                |this, _, cx| {
                    this.sidebar = !this.sidebar;
                    cx.notify();
                },
            ))
            .child(self.hub_button(hub, cx))
    }
    /// What is on now, with the button that turns it off.
    fn now_card(&self, hub: &Hub, cx: &mut Context<Self>) -> Div {
        let selected = hub.selected();
        let running = hub
            .activity(&hub.state.activity)
            .filter(|_| hub.state.phase != 0);
        let Some(activity) = running else {
            let on = self.page == Page::Home;
            return stack().child(control(
                label_row("Everything’s off", "Home", on).h(px(44.)),
                "current",
                "Everything’s off. Choose an activity",
                true,
                cx,
                move |this, w, cx| this.choose(selected.clone(), w, cx),
            ));
        };
        let icon = activity_icon(&activity.name);
        let tint = theme::tone(icon_tone(icon));
        let card = line()
            .gap(px(11.))
            .p(px(11.))
            .rounded(px(14.))
            .bg(linear_gradient(
                120.,
                linear_color_stop(theme::mix(theme::card(), tint, 0.24), 0.),
                linear_color_stop(theme::mix(theme::card(), tint, 0.06), 1.),
            ))
            .child(
                stack()
                    .flex_1()
                    .child(
                        line()
                            .gap(px(6.))
                            .child(self.phase_dot("now-dot", hub))
                            .child(small(self.phase(hub).0).text_size(px(12.))),
                    )
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(activity.name.clone()),
                    ),
            )
            .child(
                control(
                    line()
                        .size(px(38.))
                        .flex_none()
                        .justify_center()
                        .rounded_full()
                        .bg(theme::power_container())
                        .hover(|s| s.bg(theme::mix(theme::power_container(), theme::error(), 0.2)))
                        .child(glyph("power", RED, 17.)),
                    "all-off",
                    "Turn everything off",
                    self.may_operate(),
                    cx,
                    |this, w, cx| {
                        cx.stop_propagation();
                        this.switch(None, w, cx)
                    },
                )
                .tooltip(hint("Turn everything off")),
            );
        stack().child(control(
            card,
            "current",
            format!("Go to {}", activity.name),
            true,
            cx,
            move |this, w, cx| this.choose(selected.clone(), w, cx),
        ))
    }
    fn navigation(&self, hub: &Hub, cx: &mut Context<Self>) -> AnyElement {
        let section = |label: &'static str| {
            line()
                .pl(px(10.))
                .mt(px(14.))
                .h(px(34.))
                .justify_between()
                .child(caption(label).text_size(px(12.)))
        };
        let mut items = stack()
            .gap(px(2.))
            .px(px(10.))
            .pt(px(6.))
            .pb(px(14.))
            .child(self.now_card(hub, cx))
            .child(section("Activities").when(hub.admin, |v| {
                v.child(icon_button(
                    "create",
                    "plus",
                    "Create activity",
                    self.may_operate(),
                    cx,
                    |this, w, cx| this.open_editor(true, w, cx),
                ))
            }));
        for (i, a) in hub.activities.iter().enumerate() {
            let page = Page::Activity(a.id.clone());
            let row = label_row(&a.name, activity_icon(&a.name), self.page == page)
                .when(hub.state.activity == a.id && hub.state.phase != 0, |r| {
                    r.child(self.phase_dot("nav-dot", hub))
                });
            items = items.child(control(
                row,
                format!("a{i}"),
                a.name.clone(),
                true,
                cx,
                move |this, w, cx| this.choose(page.clone(), w, cx),
            ));
        }
        if hub.activities.is_empty() {
            items = items.child(small("No activities yet").px(px(10.)).py(px(6.)));
        }
        items = items.child(section("Devices").when(hub.admin, |v| {
            v.child(icon_button(
                "add-device",
                "plus",
                "Add or manage devices",
                self.may_operate(),
                cx,
                |this, _, cx| this.open_equipment(Area::Devices, cx),
            ))
        }));
        for (i, d) in hub.devices.iter().enumerate() {
            let page = Page::Device(d.id.clone());
            let row = label_row(
                &d.name,
                device_icon(text(&d.raw, "type")),
                self.page == page,
            );
            items = items.child(control(
                row,
                format!("d{i}"),
                d.name.clone(),
                true,
                cx,
                move |this, w, cx| this.choose(page.clone(), w, cx),
            ));
        }
        if hub.devices.is_empty() {
            items = items.child(small("No devices yet").px(px(10.)).py(px(6.)));
        }
        items = items.child(section("This Hub")).child(control(
            label_row("Remotes", "remote", self.page == Page::Remotes),
            "remotes",
            "Remotes",
            true,
            cx,
            |this, w, cx| this.choose(Page::Remotes, w, cx),
        ));
        if hub.admin {
            for (full, icon, label) in [(true, "plugin", "Plugins"), (false, "matter", "Matter")] {
                items = items.child(control(
                    label_row(label, icon, false),
                    label,
                    label,
                    self.may_operate(),
                    cx,
                    move |this, _, cx| this.open_plugins(full, cx),
                ));
            }
            items = items.child(control(
                label_row("Theme Studio", "palette", false),
                "theme-studio",
                "Theme Studio",
                true,
                cx,
                |this, w, cx| this.open_theme_studio(w, cx),
            ));
        }
        stack()
            .flex_none()
            .h_full()
            .when(self.compact(), |v| v.w_full())
            .when(!self.compact(), |v| {
                v.w(px(SIDEBAR))
                    .border_r_1()
                    .border_color(theme::divider())
                    .child(
                        line()
                            .flex_none()
                            .p(px(10.))
                            .child(self.hub_button(hub, cx)),
                    )
            })
            .bg(theme::nav())
            .child(scroll::area("nav-scroll", div().flex_1().min_h_0(), items))
            .into_any_element()
    }
    pub fn console(&self, hub: &Hub, cx: &mut Context<Self>) -> AnyElement {
        let compact = self.compact();
        let nav = !compact || self.sidebar;
        let show = !compact || !self.sidebar;
        let (body, key) = match &self.page {
            Page::Home => (self.home(hub, cx), "home".to_owned()),
            Page::Activity(k) => (
                self.control_page(hub, hub.activity(k), None, cx),
                format!("activity-{k}"),
            ),
            Page::Device(k) => (
                self.control_page(hub, None, hub.device(k), cx),
                format!("device-{k}"),
            ),
            Page::Remotes => (self.remotes_view(hub, cx), "remotes".to_owned()),
        };
        let working = self.pending.is_some_and(|p| p != SENDING) || hub.state.busy;
        // The colour of what runs lies over the page that shows it.
        let shown = match &self.page {
            Page::Activity(k) => hub
                .activity(k)
                .filter(|_| hub.state.activity == *k && hub.state.phase != 0)
                .map(|a| icon_tone(activity_icon(&a.name))),
            _ => None,
        };
        let page = stack()
            .flex_1()
            .h_full()
            .bg(shown.map_or(theme::canvas().into(), |tone| {
                theme::wash(theme::tone(tone))
            }))
            .child(progress(working))
            .when_some(self.problem.as_ref(), |v, p| {
                let retry = (!self.online).then(|| {
                    button(
                        "retry",
                        "Try again",
                        Style::Normal,
                        self.pending.is_none(),
                        cx,
                        |this, _, cx| this.refresh(cx),
                    )
                });
                v.child(
                    div().flex_none().px(px(16.)).pt(px(12.)).child(
                        warning(p)
                            .when(retry.is_some(), |v| v.items_center())
                            .children(retry),
                    ),
                )
            })
            .child(scroll::area(
                format!("view-{key}"),
                div().flex_1().min_h_0(),
                // A new page fades in, so that the eye notices the change.
                div().w_full().child(body).with_animation(
                    ElementId::Name(key.into()),
                    Animation::new(Duration::from_millis(160)).with_easing(gpui::ease_out_quint()),
                    |page, t| page.opacity(0.25 + 0.75 * t),
                ),
            ));
        stack()
            .relative()
            .size_full()
            .when(compact, |v| v.child(self.header(hub, cx)))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .when(nav, |v| v.child(self.navigation(hub, cx)))
                    .when(show, |v| v.child(page)),
            )
            .when(self.menu, |v| {
                v.child(
                    div()
                        .id("menu-away")
                        .absolute()
                        .inset_0()
                        .occlude()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.menu = false;
                            cx.notify()
                        })),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(66.))
                        .left(px(if compact { 48. } else { 10. }))
                        .child(self.hub_menu(hub, cx)),
                )
            })
            .into_any_element()
    }
    fn home(&self, hub: &Hub, cx: &mut Context<Self>) -> AnyElement {
        let empty = hub.activities.is_empty();
        let (head, about) = if empty && !hub.admin {
            (
                "Nothing here yet",
                "An administrator of this Hub can add devices and activities.",
            )
        } else if empty && hub.devices.is_empty() {
            (
                "Add your first device",
                "Then create an activity, such as Watch TV, that turns on what you need.",
            )
        } else if empty {
            (
                "Create your first activity",
                "An activity, such as Watch TV, turns on what you need and sets the inputs.",
            )
        } else if hub.state.phase == 0 {
            ("Everything’s off", "What do you want to do?")
        } else {
            ("Activities", "What do you want to do?")
        };
        let start = hub.admin.then(|| {
            if hub.devices.is_empty() {
                icon_label_button(
                    "first-device",
                    Some("plus"),
                    "Add a device",
                    Style::Accent,
                    self.may_operate(),
                    cx,
                    |this, _, cx| this.open_equipment(Area::Devices, cx),
                )
            } else {
                icon_label_button(
                    "new-activity",
                    Some("plus"),
                    "New activity",
                    if empty { Style::Accent } else { Style::Normal },
                    self.may_operate(),
                    cx,
                    |this, w, cx| this.open_editor(true, w, cx),
                )
            }
        });
        if empty {
            let icons = if hub.devices.is_empty() {
                ["audio", "tv", "games"]
            } else {
                ["music", "movie", "tv"]
            };
            return self.empty_page(icons, head, about, start);
        }
        let mut body = stack().gap(px(22.)).w_full().max_w(px(1080.)).child(
            stack()
                .gap(px(3.))
                .child(heading(head))
                .child(small(about).text_size(px(15.)).line_height(px(22.))),
        );
        let room = self.content_width() - 2. * self.gutter();
        let columns = if room < 520. {
            1
        } else if room < 960. || hub.activities.len() == 4 {
            2
        } else {
            3
        };
        let mut cards = div().grid().grid_cols(columns).gap(px(14.));
        for (i, a) in hub.activities.iter().enumerate() {
            cards = cards.child(self.activity_card(hub, i, a, cx));
        }
        body = body.child(cards).children(start.map(|b| line().child(b)));
        line()
            .justify_center()
            .px(px(self.gutter()))
            .py(px(self.gutter() + 4.))
            .child(body)
            .into_any_element()
    }
    /// A page with nothing on it yet: what belongs here, and the button that starts it.
    fn empty_page(
        &self,
        icons: [&'static str; 3],
        head: &'static str,
        about: &'static str,
        start: Option<AnyElement>,
    ) -> AnyElement {
        stack()
            .min_h(px((self.height - 100.).max(320.)))
            .items_center()
            .justify_center()
            .gap(px(22.))
            .p(px(self.gutter()))
            .child(
                line()
                    .gap(px(10.))
                    .child(icon_tile(icons[0], 48.))
                    .child(icon_tile(icons[1], 72.))
                    .child(icon_tile(icons[2], 48.)),
            )
            .child(
                stack()
                    .items_center()
                    .gap(px(6.))
                    .max_w(px(420.))
                    .child(heading(head))
                    .child(
                        small(about)
                            .text_size(px(15.))
                            .line_height(px(22.))
                            .text_center(),
                    ),
            )
            .children(start)
            .into_any_element()
    }
    fn gutter(&self) -> f32 {
        if self.compact() {
            16.
        } else {
            30.
        }
    }
    /// Opens the activity, or starts it at once with its round button.
    fn activity_card(
        &self,
        hub: &Hub,
        i: usize,
        a: &Activity,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let page = Page::Activity(a.id.clone());
        let icon = activity_icon(&a.name);
        let tint = theme::tone(icon_tone(icon));
        let key = a.id.clone();
        let running = hub.state.running(&a.id);
        let start = control(
            line()
                .size(px(40.))
                .flex_none()
                .justify_center()
                .rounded_full()
                .bg(theme::alpha(tint, 0.18))
                .hover(|s| s.bg(theme::alpha(tint, 0.34)))
                .child(glyph("Play", theme::hex(tint), 15.)),
            format!("start{i}"),
            format!("Start {}", a.name),
            self.may_operate(),
            cx,
            move |this, w, cx| {
                cx.stop_propagation();
                this.page = Page::Activity(key.clone());
                this.switch(Some(key.clone()), w, cx)
            },
        )
        .tooltip(hint(format!("Start {}", a.name)));
        let layout = stack()
            .justify_between()
            .h(px(138.))
            .p(px(16.))
            .rounded(px(18.))
            .bg(linear_gradient(
                135.,
                linear_color_stop(theme::mix(theme::card(), tint, 0.17), 0.),
                linear_color_stop(theme::mix(theme::card(), tint, 0.03), 1.),
            ))
            .hover(|s| s.border_color(theme::alpha(tint, 0.55)))
            .child(
                line()
                    .justify_between()
                    .child(icon_tile(icon, 42.))
                    .when(!running, |v| v.child(start))
                    .when(running, |v| {
                        v.child(
                            line()
                                .gap(px(6.))
                                .child(dot(self.phase(hub).1))
                                .child(small(self.phase(hub).0)),
                        )
                    }),
            )
            .child(
                stack()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(17.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(a.name.clone()),
                    )
                    .child(small(members(hub, a)).truncate()),
            );
        control(
            layout,
            format!("choose{i}"),
            format!("Open {}", a.name),
            true,
            cx,
            move |this, w, cx| this.choose(page.clone(), w, cx),
        )
        .border_color(theme::alpha(tint, 0.2))
        .into_any_element()
    }

    fn control_page(
        &self,
        hub: &Hub,
        activity: Option<&Activity>,
        device: Option<&Device>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let split = self.split();
        let on = activity.is_some_and(|a| hub.state.activity == a.id && hub.state.phase != 0);
        let (name, sub, icon) = if let Some(a) = activity {
            let sub = if on {
                self.phase(hub).0.to_owned()
            } else {
                "Not running".into()
            };
            (&a.name, sub, activity_icon(&a.name))
        } else if let Some(d) = device {
            (&d.name, d.detail(), device_icon(text(&d.raw, "type")))
        } else {
            return self.home(hub, cx);
        };
        let mut head = line()
            .gap(px(8.))
            .w_full()
            .flex_none()
            .child(breathe(
                "page-icon",
                on && self.switching(hub),
                icon_tile(icon, 46.),
            ))
            .child(
                stack()
                    .flex_1()
                    .pl(px(6.))
                    .child(
                        title(name.clone())
                            .text_size(px(22.))
                            .line_height(px(30.))
                            .truncate(),
                    )
                    .when(!sub.is_empty(), |v| {
                        v.child(
                            line()
                                .gap(px(6.))
                                .when(on, |v| v.child(self.phase_dot("page-dot", hub)))
                                .child(small(sub).truncate()),
                        )
                    }),
            );
        if hub.admin {
            head = head.child(icon_button(
                "edit",
                "edit",
                "Edit configuration",
                self.may_operate(),
                cx,
                |this, w, cx| this.open_editor(false, w, cx),
            ));
        }
        if let Some(a) = activity {
            let key = a.id.clone();
            head = head.child(if on {
                icon_label_button(
                    "stop-all",
                    Some("power"),
                    // Leaves a narrow window room for the activity's name.
                    if self.width < 460. { "Off" } else { "Turn off" },
                    Style::Danger,
                    self.may_operate(),
                    cx,
                    |this, w, cx| this.switch(None, w, cx),
                )
            } else {
                icon_label_button(
                    "start",
                    Some("Play"),
                    "Start",
                    Style::Accent,
                    self.may_operate(),
                    cx,
                    move |this, w, cx| this.switch(Some(key.clone()), w, cx),
                )
            });
        }
        // Beside each other, the remote and its panel are as wide as the heading.
        let widest = if split && !(device.is_some() && self.padless(hub)) {
            PAD.0 * self.pad_scale() + 24. + self.side_panel() + 2. * self.gutter()
        } else {
            1240.
        };
        let mut body = stack()
            .w_full()
            .max_w(px(widest))
            .mx_auto()
            .gap(px(20.))
            .px(px(self.gutter()))
            .py(px(if self.compact() { 16. } else { 24. }))
            .child(head);
        if let Some(d) = device.filter(|_| self.padless(hub)) {
            return body.child(self.command_tiles(d, cx)).into_any_element();
        }
        if !split {
            let (aux, label) = if activity.is_some() {
                (Tab::Details, "Devices & steps")
            } else {
                (Tab::Commands, "Commands")
            };
            body = body.child(
                line().justify_center().child(
                    segments()
                        .w_full()
                        .max_w(px(420.))
                        .child(segment(
                            "show-pad",
                            "Remote",
                            self.tab == Tab::Pad,
                            true,
                            cx,
                            |this, w, cx| {
                                this.tab = Tab::Pad;
                                this.pressed = None;
                                w.focus(&this.pad, cx);
                                cx.notify()
                            },
                        ))
                        .child(segment(
                            "show-side",
                            label,
                            self.tab == aux,
                            true,
                            cx,
                            move |this, _, cx| {
                                this.tab = aux;
                                cx.notify()
                            },
                        )),
                ),
            );
        }
        let mut sections = div().flex().w_full().gap(px(24.)).items_start();
        if split || self.tab == Tab::Pad {
            let pad = self.pad_view(hub, cx);
            sections = sections.child(line().flex_1().justify_center().child(pad));
        }
        if split || self.tab != Tab::Pad {
            let details = if let Some(a) = activity {
                self.details(hub, a, cx)
            } else {
                self.commands(device.unwrap(), cx)
            };
            sections = sections.child(
                stack()
                    .when(split, |v| v.w(px(self.side_panel())).flex_none())
                    .when(!split, |v| v.flex_1())
                    .child(details),
            );
        }
        body.child(sections).into_any_element()
    }
    /// Whether this is a device with next to nothing for the remote, such as a console that only
    /// turns on. Its commands get the room instead of keys that do nothing.
    pub fn padless(&self, hub: &Hub) -> bool {
        matches!(self.page, Page::Device(_))
            && PAD_KEYS
                .iter()
                .filter(|key| hub.resolve(&self.page, key).is_some())
                .count()
                < 3
    }
    fn command_tiles(&self, d: &Device, cx: &mut Context<Self>) -> AnyElement {
        if d.commands.is_empty() {
            return card()
                .child(caption("Commands"))
                .child(small("This device has no commands yet."))
                .into_any_element();
        }
        let query = self.filter.read(cx).text().trim().to_lowercase();
        let mut tiles = div().flex().flex_wrap().gap(px(10.));
        let mut none = true;
        for (i, cmd) in d.commands.iter().enumerate() {
            if !found(cmd, &query) {
                continue;
            }
            none = false;
            let enabled = (self.pad_enabled() || self.pending == Some(SENDING)) && d.distinct(cmd);
            let layout = line()
                .justify_center()
                .flex_none()
                .h(px(52.))
                .min_w(px(132.))
                .max_w_full()
                .px(px(18.))
                .rounded(px(14.))
                .bg(theme::pad_face())
                .font_weight(FontWeight::MEDIUM)
                .when(enabled, |v| v.hover(|s| s.bg(theme::pad_key_hover())))
                .child(div().truncate().child(command_words(&cmd.name)));
            let command = cmd.clone();
            tiles = tiles.child(control(
                layout,
                format!("tile{i}"),
                cmd.name.clone(),
                enabled,
                cx,
                move |this, _, cx| this.send(command.clone(), cx),
            ));
        }
        card()
            .gap(px(14.))
            .child(
                line()
                    .justify_between()
                    .child(caption("Commands"))
                    .child(small(if self.demo() {
                        "Demo controls stay on this computer."
                    } else {
                        "Click a command to send it at once."
                    })),
            )
            .when(d.commands.len() > 12, |v| v.child(self.filter.clone()))
            .when(none, |v| v.child(small("No matching commands.")))
            .child(tiles)
            .into_any_element()
    }
    /// The width of the panel beside the remote.
    fn side_panel(&self) -> f32 {
        (self.content_width() * 0.36).clamp(280., 440.)
    }
    /// How large the remote is drawn: it follows the window, within reason.
    fn pad_scale(&self) -> f32 {
        let mut room = self.content_width() - 2. * self.gutter();
        let mut above = 134.;
        if self.split() {
            room -= self.side_panel() + 24.;
        } else {
            above += 56.;
        }
        if self.compact() {
            above += 48.;
        }
        (room / PAD.0)
            .min((self.height - above) / PAD.1)
            .clamp(0.76, 1.5)
    }

    fn pad_view(&self, hub: &Hub, cx: &mut Context<Self>) -> AnyElement {
        // A key press takes a moment on the Hub. The remote stays lit for it.
        let sending = self.pending == Some(SENDING);
        let enabled = self.pad_enabled();
        let lit = enabled || sending;
        let z = self.pad_scale();
        let u = move |v: f32| px(v * z);
        let key = |k: &'static str, layout: Div, size: f32, cx: &mut Context<Companion>| {
            let cmd = hub.resolve(&self.page, k);
            let bound = lit && cmd.is_some();
            let label = cmd
                .and_then(|c| {
                    hub.device(&c.device)
                        .map(|d| format!("{} · {}", command_words(&c.name), d.name))
                })
                .unwrap_or_else(|| format!("{} unavailable", command_words(k)));
            let ok = k == "Select";
            let edged = !ok
                && ![
                    "Direction",
                    "VolumeUp",
                    "VolumeDown",
                    "ChannelUp",
                    "ChannelDown",
                ]
                .iter()
                .any(|part| k.starts_with(part));
            let flash = self
                .pressed
                .as_ref()
                .filter(|last| *last == k)
                .map(|_| glow(self.presses));
            let shape = layout
                .flex_none()
                .justify_center()
                .items_center()
                .when(bound, |v| {
                    v.hover(|s| {
                        s.bg(if ok {
                            theme::primary_hover()
                        } else {
                            theme::pad_key_hover()
                        })
                    })
                })
                .when(!ok, |v| v.child(glyph(k, LIGHT, size * z)))
                .when(ok, |v| v.child("OK"))
                .children(flash);
            control(shape, k, label.clone(), bound, cx, move |this, w, cx| {
                this.press(k, w, cx)
            })
            // The arrows, OK and the rockers have the edge of what they lie on.
            .when(edged, |v| v.border_color(theme::pad_edge()))
            .tooltip(hint(label))
            .into_any_element()
        };
        let pill = |width: f32, height: f32| {
            line()
                .relative()
                .w(u(width))
                .h(u(height))
                .rounded_full()
                .bg(theme::pad_face())
        };
        let mut top = line().justify_between().w_full();
        for k in ["Back", "Home", "Menu"] {
            top = top.child(
                stack()
                    .items_center()
                    .gap(u(5.))
                    .child(key(k, pill(92., 44.), 20., cx))
                    .child(small(k).text_size(px(12.)).line_height(px(16.))),
            );
        }
        let side = |volume: bool, cx: &mut Context<Companion>| {
            let (up, aux, down, label) = if volume {
                ("VolumeUp", "VolumeMute", "VolumeDown", "VOL")
            } else {
                ("ChannelUp", "Exit", "ChannelDown", "CH")
            };
            stack()
                .items_center()
                .gap(u(10.))
                .flex_none()
                .child(
                    stack()
                        .items_center()
                        .w(u(56.))
                        .bg(theme::pad_face())
                        .border_1()
                        .border_color(theme::pad_edge())
                        .rounded_full()
                        .child(key(
                            up,
                            line().relative().size(u(56.)).rounded_full(),
                            21.,
                            cx,
                        ))
                        .child(
                            small(label)
                                .text_size(px(11.))
                                .line_height(u(24.))
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(key(
                            down,
                            line().relative().size(u(56.)).rounded_full(),
                            21.,
                            cx,
                        )),
                )
                .child(key(aux, pill(56., 44.), 18., cx))
        };
        let circle = 212.;
        let arrow = 58.;
        let ok = 78.;
        let mut ring = div()
            .relative()
            .flex_none()
            .size(u(circle))
            .rounded_full()
            .bg(theme::pad_face())
            .border_1()
            .border_color(theme::pad_edge());
        for (k, x, y) in [
            ("DirectionLeft", -1., 0.),
            ("DirectionRight", 1., 0.),
            ("DirectionUp", 0., -1.),
            ("DirectionDown", 0., 1.),
        ] {
            let layout = line()
                .absolute()
                .left(u((circle - arrow) / 2. + x * 72.))
                .top(u((circle - arrow) / 2. + y * 72.))
                .size(u(arrow))
                .rounded_full();
            ring = ring.child(key(k, layout, 24., cx));
        }
        ring = ring.child(key(
            "Select",
            line()
                .absolute()
                .left(u((circle - ok) / 2.))
                .top(u((circle - ok) / 2.))
                .size(u(ok))
                .rounded_full()
                .bg(theme::ok_face())
                .text_color(theme::on_primary())
                .text_size(u(17.))
                .font_weight(FontWeight::SEMIBOLD),
            20.,
            cx,
        ));
        let middle = line()
            .justify_between()
            .w_full()
            .child(side(true, cx))
            .child(ring)
            .child(side(false, cx));
        let mut transport = line().w_full().justify_between();
        let play = if hub.resolve(&self.page, "Play").is_some() {
            "Play"
        } else {
            "PlayPause"
        };
        for k in ["Rewind", play, "Pause", "Stop", "FastForward"] {
            transport = transport.child(key(
                k,
                pill(56., 56.),
                if k == "Stop" { 15. } else { 19. },
                cx,
            ));
        }
        let mut extra = line().w_full().justify_between();
        for k in ["SkipBack", "Guide", "Info", "SkipForward"] {
            extra = extra.child(key(k, pill(76., 42.), 17., cx));
        }
        let footer = if let Some((s, _)) = self.feedback.as_ref().filter(|_| lit) {
            s.clone()
        } else if let Some(msg) = self.pending {
            msg.into()
        } else if !self.online {
            "Reconnect to use the controls.".to_owned()
        } else if hub.state.busy {
            "Waiting for the activity to finish switching…".to_owned()
        } else if !enabled {
            "Start this activity to use its remote.".to_owned()
        } else if self.demo() {
            "Demo controls stay on this computer.".to_owned()
        } else {
            "Click a key to use the arrow keys and Enter.".to_owned()
        };
        let pad = stack()
            .w(u(PAD.0))
            .flex_none()
            .items_center()
            .px(u(22.))
            .pt(u(22.))
            .pb(u(16.))
            .gap(u(20.))
            .rounded(u(30.))
            .bg(theme::card())
            .border_1()
            .border_color(theme::divider())
            .child(top)
            .child(middle)
            .child(transport)
            .child(extra)
            .child(
                small(footer)
                    .text_center()
                    .text_size(px(12.))
                    .when(self.feedback.is_some(), |v| v.text_color(theme::primary())),
            );
        div()
            .id("pad")
            .track_focus(&self.pad)
            .rounded(u(30.))
            .child(pad)
            .on_click(cx.listener(|this, _, w, cx| w.focus(&this.pad, cx)))
            .into_any_element()
    }
    fn details(&self, hub: &Hub, a: &Activity, cx: &mut Context<Self>) -> AnyElement {
        let mut devices = card().gap(px(4.)).child(caption("Devices").pb(px(4.)));
        let mut warnings = stack().gap_2();
        for (i, k) in a.members.iter().enumerate() {
            let Some(d) = hub.device(k) else { continue };
            let layout = line()
                .w_full()
                .rounded(px(12.))
                .gap_3()
                .p(px(8.))
                .mx(px(-8.))
                .hover(|s| s.bg(theme::key()))
                .child(icon_tile(device_icon(text(&d.raw, "type")), 38.))
                .child(
                    stack()
                        .flex_1()
                        .child(
                            div()
                                .truncate()
                                .font_weight(FontWeight::MEDIUM)
                                .child(d.name.clone()),
                        )
                        .child(small(d.detail()).text_size(px(12.)).truncate())
                        .when_some(
                            hng_desktop::inputs::target(&a.raw, k).filter(|_| {
                                !hng_desktop::inputs::names(&d.raw, editor::input_shape(hub))
                                    .is_empty()
                            }),
                            |v, input| {
                                v.child(
                                    small(format!("Input · {}", input_words(input)))
                                        .text_size(px(12.))
                                        .text_color(theme::live())
                                        .truncate(),
                                )
                            },
                        ),
                )
                .child(glyph("DirectionRight", MUTED, 15.));
            if let Some(message) =
                editor::input_warning(&a.raw, d, editor::input_shape(hub)).filter(|_| hub.admin)
            {
                warnings = warnings.child(warning(&format!("{}: {message}", d.name)));
            }
            let key = k.clone();
            devices = devices.child(control(
                layout,
                format!("member{i}"),
                d.name.clone(),
                true,
                cx,
                move |this, w, cx| this.choose(Page::Device(key.clone()), w, cx),
            ));
        }
        if a.members.is_empty() {
            devices = devices.child(small("No devices assigned."));
        }
        let mut steps = card().gap(px(18.));
        let mut any = false;
        for (name, seq) in [
            ("When it starts", edit::START),
            ("When it stops", edit::STOP),
        ] {
            let Some(rows) = a.raw[seq].as_array() else {
                continue;
            };
            any = true;
            let mut list = stack().gap(px(9.)).child(caption(name));
            if rows.is_empty() {
                list = list.child(small("Nothing extra."));
            }
            for i in 0..rows.len() {
                list = list.child(step_row(rows, i, hub));
            }
            steps = steps.child(list);
        }
        let help = self.help_card(hub, a, cx);
        let first = self.help.is_some();
        stack()
            .gap_4()
            .when(first, |v| v.children(help))
            .child(devices.child(warnings))
            .when(any, |v| v.child(steps))
            .when(!first, |v| v.children(self.help_card(hub, a, cx)))
            .into_any_element()
    }

    fn commands(&self, d: &Device, cx: &mut Context<Self>) -> AnyElement {
        let query = self.filter.read(cx).text().trim().to_lowercase();
        let mut list = stack().gap(px(1.));
        let mut count = 0;
        for (i, cmd) in d.commands.iter().enumerate() {
            let sub = cmd.subtitle();
            if !found(cmd, &query) {
                continue;
            }
            let group = SharedString::from(format!("cmd{i}"));
            let layout = line()
                .group(group.clone())
                .flex_none()
                .gap_2()
                .rounded(px(9.))
                .min_h(px(36.))
                .px(px(10.))
                .py(px(5.))
                .hover(|s| s.bg(theme::key()))
                .child(
                    stack()
                        .flex_1()
                        .child(div().truncate().child(command_words(&cmd.name)))
                        .when(!sub.is_empty(), |v| {
                            v.child(small(sub).text_size(px(12.)).truncate())
                        }),
                )
                .child(
                    div()
                        .opacity(0.)
                        .group_hover(group, |s| s.opacity(1.))
                        .child(glyph("send", BLUE, 14.)),
                );
            let command = cmd.clone();
            count += 1;
            list = list.child(control(
                layout,
                format!("cmd{i}"),
                cmd.name.clone(),
                (self.pad_enabled() || self.pending == Some(SENDING)) && d.distinct(cmd),
                cx,
                move |this, _, cx| this.send(command.clone(), cx),
            ));
        }
        if count == 0 {
            list = list.child(small("No matching commands."));
        }
        let above = if self.split() { 262. } else { 366. };
        card()
            .child(
                line()
                    .justify_between()
                    .child(caption("Commands"))
                    .child(small(d.commands.len().to_string())),
            )
            .child(self.filter.clone())
            .child(small(if self.demo() {
                "Try any command in the demo."
            } else {
                "Click a command to send it at once."
            }))
            .child(scroll::area(
                "command-scroll",
                div().mx(px(-8.)).max_h(px((self.height - above).max(225.))),
                list,
            ))
            .into_any_element()
    }
    fn remotes_view(&self, hub: &Hub, cx: &mut Context<Self>) -> AnyElement {
        let now = self.now();
        let lights = &self.remote_feedback.lights;
        let height = (self.height - 384.).clamp(260., 500.);
        let list = hub.remotes.list();
        // As many beside each other as fit, and never one stretched across the page.
        let room = (self.content_width() - 2. * self.gutter()).min(1080.);
        let columns = ((room + 16.) / 248.).floor().max(1.);
        let columns = columns.min(list.len().max(3) as f32);
        let width = (room - 16. * (columns - 1.)) / columns;
        let mut tiles = div().grid().grid_cols(columns as u16).gap_4();
        for (i, r) in list.into_iter().enumerate() {
            let battery = r
                .battery
                .map(|b| {
                    format!(
                        "{}%{}",
                        b.percent,
                        if b.charging { " · Charging" } else { "" }
                    )
                })
                .unwrap_or_default();
            let display = r.display_model();
            let last = self
                .remote_feedback
                .last
                .as_ref()
                .filter(|(name, _)| *name == r.name)
                .map(|(_, key)| key.clone());
            let image = remote_art::remote_image(
                display,
                display.design().fit((width - 50.).min(240.), height).1,
                |k| k.names.iter().any(|n| lights.lit(&r.id, n, now)),
                lights.glow(&r.id, now),
                false,
            );
            let mut tile = card()
                .items_center()
                .gap_3()
                .child(
                    stack()
                        .w_full()
                        .items_center()
                        .gap(px(2.))
                        .child(
                            div()
                                .max_w_full()
                                .truncate()
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(r.name.clone()),
                        )
                        .child(
                            line()
                                .gap(px(6.))
                                .child(dot(if r.connected {
                                    theme::live()
                                } else {
                                    theme::text_variant()
                                }))
                                .child(small(if r.connected { "Connected" } else { "Paired" }))
                                .when(!battery.is_empty(), |v| v.child(small(battery))),
                        ),
                )
                .child(line().h(px(height + 16.)).justify_center().child(image))
                // Always there, so that a press doesn't move the buttons below it.
                .child(
                    small(last.unwrap_or_default())
                        .h(px(19.))
                        .max_w_full()
                        .truncate()
                        .text_color(theme::live()),
                );
            if hub.admin && crate::mapper::supported(r) {
                let remote = r.clone();
                tile = tile.child(button(
                    format!("map{i}"),
                    "Map buttons",
                    Style::Normal,
                    self.may_operate(),
                    cx,
                    move |this, _, cx| this.open_map(remote.clone(), cx),
                ));
            }
            if self.demo() {
                let remote = r.clone();
                tile = tile.child(button(
                    format!("test{i}"),
                    "Simulate press",
                    Style::Quiet,
                    true,
                    cx,
                    move |this, _, cx| {
                        let key = remotes::KeyPress {
                            slot: None,
                            button: if remote.kind == remotes::Kind::Ps3 {
                                "play"
                            } else {
                                "VolumeUp"
                            }
                            .into(),
                            press: true,
                            source: remotes::KeySource::Rf,
                        };
                        this.remote_feedback.key(&remote, &key, this.now());
                        cx.notify()
                    },
                ));
            }
            tiles = tiles.child(tile);
        }
        let none = hub.remotes.list().is_empty();
        let add = hub.admin.then(|| {
            icon_label_button(
                "add-remotes",
                Some("plus"),
                if none {
                    "Add a remote"
                } else {
                    "Add or manage"
                },
                Style::Accent,
                self.may_operate(),
                cx,
                |this, _, cx| this.open_equipment(Area::Remotes, cx),
            )
        });
        if none {
            return self.empty_page(
                ["tv", "remote", "audio"],
                "No remotes yet",
                "Remotes paired with this Hub show up here, with the buttons you press on them.",
                add,
            );
        }
        let about = if self.demo() {
            "Simulate a key to see live feedback."
        } else if !self.live {
            "Live key feedback needs the Hub’s event connection."
        } else {
            "Press any button on a paired remote to test it."
        };
        let body = stack()
            .w_full()
            .max_w(px(1080.))
            .gap(px(22.))
            .child(
                line()
                    .flex_wrap()
                    .gap_3()
                    .justify_between()
                    .child(
                        stack()
                            .gap(px(3.))
                            .child(heading("Remotes"))
                            .child(small(about).text_size(px(15.)).line_height(px(22.))),
                    )
                    .children(add),
            )
            .child(tiles);
        line()
            .justify_center()
            .px(px(self.gutter()))
            .py(px(self.gutter() + 4.))
            .child(body)
            .into_any_element()
    }
}

/// The picture of an on and off switch. The row around it is the control.
pub fn switch(on: bool) -> Div {
    // A light knob in both states of the light theme: a dark one looks pressed.
    let (track, knob) = match (on, theme::is_light()) {
        (true, _) => (theme::primary(), theme::on_primary()),
        (false, true) => (
            theme::mix(theme::card(), theme::text_variant(), 0.7),
            theme::card(),
        ),
        (false, false) => (theme::key_raised(), theme::text_variant()),
    };
    div()
        .flex_none()
        .flex()
        .items_center()
        .w(px(38.))
        .h(px(22.))
        .p(px(3.))
        .rounded_full()
        .when(on, |v| v.justify_end())
        .bg(track)
        .child(div().size(px(16.)).rounded_full().bg(knob))
}

fn bullet() -> Div {
    line()
        .justify_center()
        .flex_none()
        .size(px(22.))
        .rounded_full()
        .bg(theme::key_raised())
        .text_size(px(11.))
        .text_color(theme::text_variant())
}
/// A line of a numbered list.
pub fn numbered(i: usize, text: impl Into<SharedString>) -> Div {
    listed(bullet().child((i + 1).to_string()), text)
}
fn listed(bullet: Div, text: impl Into<SharedString>) -> Div {
    line().items_start().gap_3().child(bullet).child(
        div()
            .flex_1()
            .min_w_0()
            .text_size(px(13.))
            .line_height(px(21.))
            .child(text.into()),
    )
}
/// One step of a sequence: its number among the commands, or a clock when it only waits.
pub fn step_row(rows: &[Value], i: usize, hub: &Hub) -> Div {
    let waits = |row: &Value| row["type"] == "Delay";
    let text = step_text(&rows[i], hub);
    if waits(&rows[i]) {
        listed(bullet().child(glyph("clock", MUTED, 13.)), text)
    } else {
        numbered(rows[..i].iter().filter(|row| !waits(row)).count(), text)
    }
}

fn members(hub: &Hub, a: &Activity) -> String {
    a.members
        .iter()
        .filter_map(|k| hub.device(k).map(|d| d.name.clone()))
        .collect::<Vec<_>>()
        .join(", ")
}
/// A time as people say it: 1500 ms is "1.5 s".
fn duration(ms: i64) -> String {
    if ms < 1000 {
        return format!("{ms} ms");
    }
    let text = format!("{:.2}", ms as f64 / 1000.);
    format!("{} s", text.trim_end_matches('0').trim_end_matches('.'))
}
#[test]
fn durations_read_as_people_say_them() {
    for (ms, text) in [
        (0, "0 ms"),
        (250, "250 ms"),
        (1000, "1 s"),
        (1500, "1.5 s"),
        (10_000, "10 s"),
        (1250, "1.25 s"),
    ] {
        assert_eq!(duration(ms), text);
    }
}
pub fn step_text(row: &Value, hub: &Hub) -> String {
    let delay = number(&row["delay"]).unwrap_or_default();
    let hold = number(&row["hold"]).unwrap_or_default();
    if row["type"] == "Delay" {
        return format!("Wait {}", duration(delay));
    }
    if row["type"] == "Switched" {
        return "Activity switched".into();
    }
    let name = model::id(&row["deviceId"])
        .and_then(|k| hub.device(&k))
        .map(|d| d.name.as_str())
        .unwrap_or("Device");
    let mut title = format!("{name} · {}", command_words(text(row, "command")));
    if hold > 0 {
        title.push_str(&format!(" · hold {}", duration(hold)));
    }
    if delay > 0 {
        title.push_str(&format!(" · wait {}", duration(delay)));
    }
    title
}
