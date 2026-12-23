use super::*;
#[path = "map_view.rs"]
mod map_view;
#[path = "switching_view.rs"]
mod switching_view;
use super::switching::Exit;
use crate::scroll::Control;
use crate::platform_actions::{control as android_node, Control as AndroidRole};
use crate::{
    icons::{device_icon, glyph, icon_tone, LIGHT, MUTED},
    remote_art, theme,
};
use gpui::{
    div, linear_color_stop, linear_gradient, px, AnyElement, Div, ElementId, FontWeight, Role,
    SharedString,
};
fn line() -> Div {
    div().flex().items_center().min_w_0().gap_3()
}
fn row() -> Div {
    line().flex_none().flex_wrap().gap_2()
}
fn col() -> Div {
    div().flex().flex_col().min_w_0().gap_2()
}
fn card() -> Div {
    col()
        .flex_none()
        .rounded(px(16.))
        .p_4()
        .bg(theme::card())
        .border_1()
        .border_color(theme::divider())
}
fn title(s: impl Into<SharedString>) -> Div {
    let s: SharedString = s.into();
    div()
        .children(android_node(&s, AndroidRole::Heading))
        .text_size(px(21.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(s)
}
fn note(s: impl Into<SharedString>) -> Div {
    let s = s.into();
    div()
        .children(android_node(&s, AndroidRole::Text))
        .text_size(px(13.))
        .line_height(px(19.))
        .text_color(theme::text_variant())
        .child(s)
}
fn tag(s: impl Into<SharedString>, ready: bool) -> Div {
    let s: SharedString = s.into();
    div()
        .children(android_node(&s, AndroidRole::Text))
        .flex_none()
        .rounded_full()
        .px(px(9.))
        .py(px(3.))
        .text_size(px(12.))
        .line_height(px(17.))
        .font_weight(FontWeight::MEDIUM)
        .bg(if ready {
            theme::live_container()
        } else {
            theme::key()
        })
        .text_color(if ready {
            theme::live()
        } else {
            theme::text_variant()
        })
        .child(s)
}
fn icon(name: &'static str) -> Div {
    let tint = theme::tone(icon_tone(name));
    line()
        .flex_none()
        .justify_center()
        .size(px(42.))
        .rounded(px(12.))
        .bg(theme::alpha(tint, 0.14))
        .child(glyph(name, theme::hex(tint), 22.))
}
/// The backdrop of the card that leads a screen.
fn lead() -> gpui::Background {
    let tint = theme::tone(theme::Tone::Sky);
    linear_gradient(
        122.,
        linear_color_stop(theme::mix(theme::card(), tint, 0.2), 0.),
        linear_color_stop(theme::mix(theme::card(), tint, 0.03), 1.),
    )
}
/// Android's other pages are a little lighter at the top. The desktop apps have a plain page.
/// Android's window goes on behind the system bars, so there the app draws this around the panel.
pub fn page() -> gpui::Background {
    if !cfg!(target_os = "android") {
        return theme::canvas().into();
    }
    let top = theme::mix(theme::canvas(), theme::tone(theme::Tone::Sky), 0.13);
    linear_gradient(180., linear_color_stop(top, 0.), linear_color_stop(theme::canvas(), 0.7))
}
/// The words of a button that shows only an icon.
struct Tip(SharedString);
impl Render for Tip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .font_family(crate::ui_font::family(cx))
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
/// Android draws its buttons as pills. The desktop apps use small corners.
fn corner() -> gpui::Pixels {
    px(if cfg!(target_os = "android") { 24. } else { 10. })
}
const POPULAR: [&str; 12] = [
    "Samsung", "LG", "Sony", "Panasonic", "Philips", "TCL", "Hisense", "Vizio", "Denon", "Yamaha",
    "Onkyo", "Bose",
];
/// What a search finds, with the names that begin with it first.
pub(super) fn matching<'a>(items: &'a [Item], filter: &str) -> Vec<(usize, &'a Item)> {
    let mut found = items
        .iter()
        .enumerate()
        .filter_map(|(i, m)| {
            let at = archive::search_key(&m.title).find(filter)?;
            Some((at > 0, i, m))
        })
        .collect::<Vec<_>>();
    found.sort_by_key(|&(inside, ..)| inside);
    found.into_iter().map(|(_, i, m)| (i, m)).collect()
}
fn plural(count: usize, one: &str) -> String {
    format!("{count} {one}{}", if count == 1 { "" } else { "s" })
}
#[derive(Clone, Copy)]
enum Style {
    Main,
    Plain,
    Selected,
    Delete,
}
impl Panel {
    fn button(
        &self,
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        style: Style,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        self.button_for(key, label, None, style, cx, act)
    }

    fn button_for(
        &self,
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        subject: Option<&str>,
        style: Style,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let label = label.into();
        let accessible: SharedString = match subject {
            Some(subject) if label.as_ref() == "Map buttons" => format!("{label} for {subject}").into(),
            Some(subject) => format!("{label} {subject}").into(),
            None => label.clone(),
        };
        self.pressable(key, accessible, style, cx, act)
            .child(label)
            .into_any_element()
    }
    /// A button around whatever the caller puts in it.
    fn pressable(
        &self,
        key: impl Into<SharedString>,
        accessible: SharedString,
        style: Style,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> Control {
        let role = match (self.busy.is_some(), style) {
            (true, _) => AndroidRole::Disabled,
            (_, Style::Selected) => AndroidRole::Selected,
            _ => AndroidRole::Button,
        };
        let (bg, fg) = match style {
            Style::Main => (theme::primary(), theme::on_primary()),
            Style::Selected => (theme::primary_container(), theme::on_primary_container()),
            Style::Delete => (theme::power_container(), theme::error()),
            Style::Plain => (theme::key(), theme::text()),
        };
        let hover = match style {
            Style::Main => theme::primary_hover(),
            Style::Selected => theme::mix(bg, theme::primary(), 0.16),
            Style::Delete => theme::mix(bg, theme::error(), 0.16),
            Style::Plain => theme::key_raised(),
        };
        Control::new(ElementId::Name(key.into()), line())
            .role(Role::Button)
            .aria_label(accessible.clone())
            .children(android_node(&accessible, role))
            .min_h(px(if cfg!(target_os = "android") { 48. } else { 36. }))
            .flex_none()
            .justify_center()
            .rounded(corner())
            .px(px(if cfg!(target_os = "android") { 16. } else { 12. }))
            .py_1()
            .bg(bg)
            .text_color(fg)
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(13.))
            .border_1()
            .border_color(bg)
            .when(self.busy.is_none(), |v| {
                v.tab()
                    .cursor_pointer()
                    .focus_visible(|s| s.border_color(theme::text()))
                    .active(|s| s.opacity(0.72))
                    .hover(|s| s.bg(hover).border_color(hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.busy.is_none() {
                            act(this, cx)
                        }
                    }))
            })
            .when(self.busy.is_some(), |v| v.opacity(0.5))
    }
    /// The bar at the top of every screen here. A narrow one wraps instead.
    fn bar(&self) -> Div {
        if self.wide {
            line()
                .h(px(64.))
                .px(px(14.))
                .flex_none()
                .bg(theme::bar())
                .border_b_1()
                .border_color(theme::divider())
        } else {
            row().px_4().pt_4()
        }
    }
    /// Choices of which one is always on, as one strip across a narrow panel.
    fn segments<T: Copy + PartialEq + 'static>(
        &self,
        choices: &[(T, &'static str)],
        current: T,
        cx: &mut Context<Self>,
        act: fn(&mut Self, T, &mut Context<Self>),
    ) -> Div {
        let idle = self.busy.is_none();
        let mut strip = div()
            .flex()
            .flex_none()
            .w_full()
            .gap(px(2.))
            .p(px(4.))
            .rounded(px(24.))
            .bg(theme::key());
        for &(value, label) in choices {
            let on = value == current;
            let role = match (idle, on) {
                (false, _) => AndroidRole::Disabled,
                (_, true) => AndroidRole::Selected,
                _ => AndroidRole::Button,
            };
            strip = strip.child(
                line()
                    .id(label)
                    .role(Role::Button)
                    .aria_label(label)
                    .children(android_node(label, role))
                    .flex_1()
                    .h(px(40.))
                    .justify_center()
                    .rounded(px(20.))
                    .border_1()
                    .border_color(gpui::transparent_black())
                    .text_size(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if on {
                        theme::on_primary_container()
                    } else {
                        theme::text_variant()
                    })
                    .when(on, |v| v.bg(theme::primary_container()))
                    .when(idle, |v| {
                        v.focusable()
                            .tab_stop(true)
                            .cursor_pointer()
                            .focus_visible(|s| s.border_color(theme::text()))
                            .on_click(cx.listener(move |this, _, _, cx| act(this, value, cx)))
                    })
                    .when(!idle, |v| v.opacity(0.5))
                    .child(label),
            )
        }
        strip
    }
    fn icon_button(
        &self,
        key: impl Into<SharedString>,
        art: &'static str,
        label: impl Into<SharedString>,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let label: SharedString = label.into();
        let idle = self.busy.is_none();
        let role = if idle {
            AndroidRole::Button
        } else {
            AndroidRole::Disabled
        };
        Control::new(ElementId::Name(key.into()), line())
            .role(Role::Button)
            .aria_label(label.clone())
            .children(android_node(&label, role))
            .flex_none()
            .justify_center()
            .size(px(if cfg!(target_os = "android") { 48. } else { 36. }))
            .rounded(corner())
            .border_1()
            .border_color(gpui::transparent_black())
            .when(idle, |v| {
                v.tab()
                    .cursor_pointer()
                    .focus_visible(|s| s.border_color(theme::primary()))
                    .hover(|s| s.bg(theme::key_raised()))
                    .on_click(cx.listener(move |this, _, _, cx| act(this, cx)))
            })
            .when(!idle, |v| v.opacity(0.5))
            .tooltip(move |_, cx| cx.new(|_| Tip(label.clone())).into())
            // Round and filled with a bright sign, like Back in the rest of the Android app.
            .when(cfg!(target_os = "android") && matches!(art, "DirectionLeft" | "refresh"), |v| {
                v.rounded_full().bg(theme::key())
            })
            .child(if cfg!(target_os = "android") && art == "DirectionLeft" {
                glyph(art, LIGHT, 18.)
            } else {
                glyph(art, MUTED, 17.)
            })
            .into_any_element()
    }
    fn overview(&self, cx: &mut Context<Self>) -> Div {
        let devices = self.area == Area::Devices;
        let mut body = col().gap_4();
        let mut hero = line()
            .flex_none()
            .gap_5()
            .p_5()
            .rounded(px(19.))
            .border_1()
            .border_color(theme::alpha(theme::tone(theme::Tone::Sky), 0.22))
            .bg(lead());
        if devices {
            let mut intro=col().flex_1().gap_2().child(title("Add a device")).child(note("Search for a TV, receiver or player by brand and model. Infrared works without a plugin."));
            let find = self.button("add-ir", "Find infrared device", Style::Main, cx, |s, cx| {
                s.browse(None, cx)
            });
            #[cfg_attr(target_os = "windows", allow(unused_mut))]
            let mut ways = row();
            if self.wide {
                ways = ways.child(find)
            } else {
                intro = intro.child(col().pt_2().child(find))
            }
            ways = ways.child(
                        self.button("network", "Network plugins", Style::Plain, cx, |s, cx| {
                            s.go(Screen::Plugins, cx)
                        }),
                    );
            #[cfg(target_os = "macos")]
            if !self.link.demo {
                ways = ways.child(self.button(
                    "apple-library",
                    "Device Library · READYWARE JSON",
                    Style::Plain,
                    cx,
                    |s, cx| s.apple_sheet(-1, cx),
                ));
            }
            #[cfg(any(target_os = "linux", target_os = "android"))]
            {
                ways = ways.child(self.button(
                    "readyware",
                    "Import READYWARE JSON",
                    Style::Plain,
                    cx,
                    |s, cx| s.import_readyware(cx),
                ));
            }
            intro = intro.child(ways.when(self.wide, |v| v.pt_2()));
            hero = hero.child(intro).when(self.wide, |v| {
                v.child(
                    line()
                        .gap_2()
                        .child(icon("audio"))
                        .child(icon("tv").size(px(64.)).rounded(px(18.)))
                        .child(icon("games")),
                )
            });
        } else {
            let intro=col().flex_1().child(title("Pair a remote")).child(note("Harmony handsets pair directly. Other inputs, like the PS3 Blu-ray remote, use a remote plugin."))
        .child(row().pt_2().child(self.button("rf","Pair Harmony",Style::Main,cx,|s,cx|s.confirm(Action::Pair(false),cx)))
        .child(self.button("input","Remote plugins",Style::Plain,cx,|s,cx|s.go(Screen::Plugins,cx))));
            hero = hero.child(intro).when(self.wide, |v| {
                v.child(
                    line()
                        .pr_6()
                        .child(remote_art::remote_image(
                            r::Model::Elite,
                            124.,
                            |_| false,
                            0.,
                            false,
                        ))
                        .child(remote_art::remote_image(
                            r::Model::Companion,
                            111.,
                            |_| false,
                            0.,
                            false,
                        ))
                        .child(crate::input_art::thumbnail(118.)),
                )
            });
        }
        body = body.child(hero);
        if devices {
            if let Some(rows) = &self.devices {
                body = body.child(
                    row()
                        .child(title("Your devices"))
                        .child(tag(rows.len().to_string(), false)),
                );
                if rows.is_empty() {
                    body = body.child(card().child(note(
                        "No devices yet. Start with a model number or choose a network plugin.",
                    )))
                }
                for (i, d) in rows.iter().enumerate() {
                    let name = d["name"].as_str().unwrap_or("Device").to_string();
                    let mut detail = [d["manufacturer"].as_str(), d["model"].as_str()]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" ");
                    let count = d["commands"].as_array().map_or(0, Vec::len);
                    if !detail.is_empty() {
                        detail.push_str("   ·   ")
                    }
                    detail.push_str(&plural(count, "command"));
                    let kind = d["type"].as_str().unwrap_or("");
                    let plugin = d["plugin"]
                        .as_str()
                        .filter(|id| !id.is_empty())
                        .or_else(|| kind.strip_prefix("plugin:"));
                    let mut tags = row();
                    if d["hideOnRemote"] == true || d["hideInDevicesTab"] == true {
                        tags = tags.child(tag("Hidden", false))
                    }
                    let mut needs = false;
                    if let Some(cat) = &self.catalog {
                        for e in cat.entries.iter().filter(|e| io::uses(d, e.id())) {
                            let active = cat.installed.active(e.id());
                            needs |= !active;
                            tags = tags.child(tag(
                                format!(
                                    "{} · {}",
                                    e.name(),
                                    if active {
                                        "Plugin ready"
                                    } else {
                                        "Plugin needed"
                                    }
                                ),
                                active,
                            ));
                        }
                    }
                    if let Some(key) = plugin {
                        if !self
                            .catalog
                            .as_ref()
                            .is_some_and(|c| c.entries.iter().any(|e| e.id() == key))
                        {
                            tags = tags.child(tag(format!("Plugin · {key}"), false));
                            needs = !self.loading_catalog;
                        }
                    } else {
                        let transport = match kind.to_ascii_lowercase().as_str() {
                            "bt" | "bthid" | "bluetooth" => "Bluetooth",
                            "combined" => "Combined",
                            "http" | "tcp" | "mqtt" => "Network",
                            _ if d["transport"] == 32
                                || d["commands"].as_array().is_some_and(|cs| {
                                    cs.iter().any(|c| c["transport"] == "bt")
                                }) =>
                            {
                                "Bluetooth"
                            }
                            "ir" => "Infrared",
                            _ if d.get("controlPort").is_some() => "Infrared",
                            _ => "Custom",
                        };
                        tags = tags.child(tag(transport, false));
                    }
                    let device = d.clone();
                    let mut actions = row();
                    if needs {
                        actions = actions.child(self.button(
                            format!("resolve{i}"),
                            "Find plugin",
                            Style::Selected,
                            cx,
                            |s, cx| s.go(Screen::Plugins, cx),
                        ))
                    }
                    if let Some(key) = io::id(d).ok().filter(|_| crate::inputs::listed(d)) {
                        let inputs = crate::inputs::names(d, crate::inputs::Shape::Listed).len();
                        if inputs > 0 {
                            tags = tags.child(tag(plural(inputs, "input"), true));
                        }
                        actions = actions.child(self.button_for(
                            format!("inputs{i}"),
                            "Input switching",
                            Some(&format!("for {name}")),
                            Style::Plain,
                            cx,
                            move |s, cx| s.switching(key.clone(), false, cx),
                        ));
                    }
                    let extra = needs || crate::inputs::listed(d) && io::id(d).is_ok();
                    let mut bin = None;
                    if self.wide {
                        actions = actions.child(self.button_for(
                            format!("remove{i}"),
                            "Remove",
                            Some(&name),
                            Style::Plain,
                            cx,
                            move |s, cx| s.confirm(Action::Delete(device.clone()), cx),
                        ));
                    } else {
                        bin = Some(self.icon_button(
                            format!("remove{i}"),
                            "trash",
                            format!("Remove {name}"),
                            cx,
                            move |s, cx| s.confirm(Action::Delete(device.clone()), cx),
                        ));
                    }
                    let leading = line().flex_1().child(icon(device_icon(kind))).child(
                        col()
                            .flex_1()
                            .gap(px(2.))
                            .child(
                                div()
                                    .children(android_node(&name, AndroidRole::Heading))
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(name),
                            )
                            .child(note(detail).truncate()),
                    );
                    body = body.child(card().child(if self.wide {
                        line().child(leading).child(tags).child(actions)
                    } else {
                        // The tags and buttons line up with the name.
                        col()
                            .gap_3()
                            .child(leading.gap_3().children(bin))
                            .child(
                                row()
                                    .pl(px(54.))
                                    .justify_between()
                                    .child(tags)
                                    .when(extra, |v| v.child(actions)),
                            )
                    }));
                }
            } else if self.busy.is_none() {
                body = body.child(note("Inventory unavailable. Refresh to check this Hub."))
            }
            body = body.child(self.plugin_rows(false, cx))
        } else {
            if let Some(hands) = &self.hands {
                let remotes = hands.list.list();
                body = body.child(
                    row()
                        .child(title("Paired remotes"))
                        .child(tag(remotes.len().to_string(), false)),
                );
                if hands.bt.is_none() || hands.rf.is_none() {
                    body = body.child(note(
                        "One remote service is unavailable. This list may be incomplete.",
                    ))
                }
                for (i, rmt) in remotes.into_iter().enumerate() {
                    let mut text = col()
                        .flex_1()
                        .child(
                            div()
                                .children(android_node(&rmt.name, AndroidRole::Heading))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(rmt.name.clone()),
                        )
                        .child(note(r::text::status_line(rmt)));
                    if rmt.touchscreen.is_some() {
                        text = text.child(note(
                            "Touchscreen remotes need their own Harmony-NG firmware.",
                        ))
                    }
                    if rmt.kind == r::Kind::Ps3 {
                        text = text.child(row().child(tag("PS3 input plugin", true)))
                    }
                    let mut actions = row();
                    if rmt.kind == r::Kind::Ps3
                        || ((!self.setup || cfg!(target_os = "android") || (cfg!(target_os = "macos") && !self.link.demo))
                            && can_map(rmt))
                    {
                        let rmt = rmt.clone();
                        let subject = rmt.name.clone();
                        actions = actions.child(self.button_for(
                            format!("map{i}"),
                            "Map buttons",
                            Some(&subject),
                            Style::Selected,
                            cx,
                            move |s, cx| {
                                #[cfg(target_os = "macos")]
                                if !s.link.demo {
                                    let slot = match rmt.kind {
                                        r::Kind::Rf { slot } => i32::from(slot),
                                        _ => 0,
                                    };
                                    return s.apple_sheet(slot, cx);
                                }
                                if rmt.kind == r::Kind::Ps3 || cfg!(target_os = "android") {
                                    s.map_input(rmt.clone(), cx)
                                } else {
                                    cx.emit(Event::Map(rmt.clone()))
                                }
                            },
                        ));
                    }
                    if let Some(identity) = hands.identity(rmt) {
                        let rmt = rmt.clone();
                        let subject = rmt.name.clone();
                        actions = actions.child(self.button_for(
                            format!("unpair{i}"),
                            "Unpair",
                            Some(&subject),
                            Style::Plain,
                            cx,
                            move |s, cx| {
                                s.confirm(Action::Unpair(rmt.clone(), identity.clone()), cx)
                            },
                        ));
                    }
                    let art = if rmt.kind == r::Kind::Ps3 {
                        crate::input_art::thumbnail(116.)
                    } else {
                        remote_art::remote_image(rmt.display_model(), 116., |_| false, 0., false)
                    };
                    let picture = div().w(px(60.)).flex().justify_center().child(art);
                    body = body.child(card().child(if self.wide {
                        line().child(picture).child(text).child(actions)
                    } else {
                        line().child(picture).child(text.child(actions))
                    }));
                }
                if hands.list.list().is_empty() {
                    body = body.child(note("No paired remotes reported."))
                }
            } else if self.busy.is_none() {
                body = body.child(note(
                    "Couldn’t load paired remotes. Check the Hub and refresh.",
                ))
            }
            body = body.child(self.plugin_rows(false, cx));
        }
        body
    }
    fn plugin_rows(&self, all: bool, cx: &mut Context<Self>) -> Div {
        let device = self.area == Area::Devices;
        let mut list = col().gap_3().child(title(if device {
            "Device plugins"
        } else {
            "Remote plugins"
        }));
        let Some(cat) = &self.catalog else {
            return list.child(note(if self.loading_catalog {
                "Checking available plugins…"
            } else {
                "Plugin list unavailable. Check administrator access and refresh."
            }));
        };
        list = list.child(row().child(self.button(
            "hub-usage",
            if self.show_usage {
                "Hide details"
            } else {
                "Hub and plugin details"
            },
            Style::Plain,
            cx,
            |s, cx| {
                s.show_usage = !s.show_usage;
                cx.notify();
            },
        )));
        if self.show_usage {
            list = list.child(
                card()
                    .child(note(format!("Storage · {}", cat.installed.storage_usage())))
                    .child(note(format!(
                        "RAM · {}",
                        cat.installed.resources.memory_usage()
                    ))),
            );
        }
        if cat.offline {
            list = list.child(note(
                "The community catalog is offline. Showing built-in and installed plugins.",
            ))
        }
        let kind = if device {
            p::Kind::Device
        } else {
            p::Kind::Remote
        };
        let mut count = 0;
        let sony = p::PS3_BD_REMOTE_ID;
        if !device && cat.installed.bundled_action(sony).is_some() {
            let action = cat.installed.bundled_action(sony).unwrap();
            let (label, badge, detail) = if action == p::BundledAction::Restore {
                (
                    "Restore plugin",
                    "Bundled input",
                    "Enable the Hub’s built-in remote profile before pairing.",
                )
            } else {
                (
                    "Enable plugin",
                    "Turned off",
                    "Turn this plugin on before pairing the remote.",
                )
            };
            list = list.child(
                card()
                    .child(
                        row()
                            .child(icon("remote"))
                            .child("PS3 Blu-ray remote")
                            .child(tag(badge, false)),
                    )
                    .child(note(detail))
                    .child(row().child(self.button(
                        "restore",
                        label,
                        Style::Main,
                        cx,
                        move |s, cx| s.confirm(Action::Activate(action), cx),
                    ))),
            );
            count += 1
        }
        for (i, e) in cat
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.kind() == Some(kind))
        {
            if !all && count >= 3 {
                break;
            }
            if e.id() == sony && cat.installed.bundled_action(sony).is_some() {
                continue;
            }
            count += 1;
            let mut actions = row();
            let installed = e.installed.as_ref();
            let ready = cat.installed.active(e.id());
            let advice = cat.installed.advice(e);
            let version = installed
                .map(|p| p.version.as_str())
                .or_else(|| e.offer.as_ref().map(|o| o.version.as_str()))
                .unwrap_or("");
            let state = if e.protected_apple_tv() {
                "Protected pairing"
            } else if ready {
                "Installed"
            } else if installed.is_some() {
                "Inactive"
            } else if !e.can_install() {
                "Incompatible with this Hub"
            } else {
                "Plugin required"
            };
            let head = line()
                .child(if e.id() == sony {
                    crate::input_art::thumbnail(82.)
                } else {
                    icon(if !device {
                        "remote"
                    } else if e.id().starts_with("ps") {
                        "games"
                    } else {
                        device_icon(e.name())
                    })
                })
                .child(
                    col()
                        .flex_1()
                        .gap_1()
                        .child(
                            div()
                                .children(android_node(e.name(), AndroidRole::Heading))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(e.name().to_owned()),
                        )
                        .child(
                            note(format!("{state}   ·   {version}"))
                                .when(ready, |s| s.text_color(theme::live())),
                        ),
                );
            if !e.protected_apple_tv() {
                if let Some(label) =
                    p::text::install_button(e).filter(|_| e.can_install() && !advice.blocked)
                {
                    let entry = e.clone();
                    actions = actions.child(self.button_for(
                        format!("install{i}"),
                        label,
                        Some(e.name()),
                        Style::Main,
                        cx,
                        move |s, cx| s.confirm(Action::Install(entry.clone()), cx),
                    ));
                }
                if ready
                    && e.id() == sony
                    && self.hands.as_ref().is_some_and(|h| h.list.ps3.is_none())
                {
                    actions = actions.child(self.button(
                        "pair-sony",
                        "Pair remote",
                        Style::Main,
                        cx,
                        |s, cx| s.confirm(Action::Pair(true), cx),
                    ));
                }
                #[cfg(target_os = "macos")]
                if device && !self.link.demo && installed.is_some() && e.id() == p::matter::MATTER_ID {
                    actions = actions.child(self.button(
                        "matter-guide",
                        "Pair a home",
                        Style::Selected,
                        cx,
                        |s, cx| s.apple_sheet(super::apple::MATTER_GUIDE, cx),
                    ));
                }
                if ready && device && e.device_setup().is_some() {
                    let entry = e.clone();
                    actions = actions.child(self.button_for(
                        format!("configure{i}"),
                        "Set up",
                        Some(e.name()),
                        Style::Selected,
                        cx,
                        move |s, cx| s.configure(&entry, cx),
                    ));
                }
                if installed.is_some() {
                    let entry = e.clone();
                    actions = actions.child(self.button_for(
                        format!("uninstall{i}"),
                        "Remove plugin",
                        Some(e.name()),
                        Style::Plain,
                        cx,
                        move |s, cx| s.confirm(Action::Remove(entry.clone()), cx),
                    ));
                }
            }
            let has_actions = !e.protected_apple_tv()
                && (installed.is_some()
                    || !advice.blocked
                        && e.can_install()
                        && p::text::install_button(e).is_some());
            let detail = if e.protected_apple_tv() {
                "Keep this installation to preserve its private pairing."
            } else {
                e.description()
            };
            // A narrow card says what the plugin does before it offers its buttons.
            let mut below = None;
            list = list.child(
                card()
                    .child(if self.wide {
                        line().child(head.flex_1()).child(actions)
                    } else {
                        below = Some(actions);
                        col().child(head)
                    })
                    .when(!advice.label.is_empty(), |v| {
                        v.child(
                            note(advice.label)
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(match advice.label {
                                    "Likely to fit" => theme::live(),
                                    "Not enough space" => theme::error(),
                                    "Memory may be too low" => theme::warning(),
                                    _ => theme::text_variant(),
                                }),
                        )
                    })
                    .when(self.show_usage && !advice.detail.is_empty(), |v| {
                        v.child(note(advice.detail))
                    })
                    .when(!detail.is_empty(), |v| v.child(note(detail.to_owned())))
                    .children(
                        installed
                            .and_then(|i| i.output_hint())
                            .map(|hint| note(hint.to_owned())),
                    )
                    .children(below.filter(|_| has_actions).map(|v| v.pt_1())),
            );
        }
        if !device
            && !cat.entries.iter().any(|e| e.id() == sony)
            && cat.installed.bundled_action(sony).is_none()
            && self
                .hands
                .as_ref()
                .is_some_and(|h| h.list.ps3_supported && h.list.ps3.is_none())
        {
            count += 1;
            list = list.child(row().child(self.button(
                "legacy-sony",
                "Pair PS3 remote",
                Style::Selected,
                cx,
                |s, cx| s.confirm(Action::Pair(true), cx),
            )));
        }
        if count == 0 {
            list = list.child(note("No compatible plugins are listed."))
        }
        if !all
            && cat
                .entries
                .iter()
                .filter(|e| e.kind() == Some(kind))
                .count()
                > count
        {
            list = list.child(row().child(self.button(
                "all",
                "See all plugins",
                Style::Selected,
                cx,
                |s, cx| s.go(Screen::Plugins, cx),
            )));
        }
        list
    }
    fn network_view(&self, f: &network::Form, cx: &mut Context<Self>) -> Div {
        use network::Phase;
        use p::pair::{self, apple_tv::Choice};
        let (def, spec) = f.definition();
        let mut out = col().gap_4().child(
            row()
                .child(icon("box"))
                .child(title(format!("Set up {}", f.entry.name())))
                .child(tag("Plugin installed", true)),
        );
        let mut buttons = row();
        let add = self.button("save-net", "Add device", Style::Main, cx, |s, cx| {
            s.save_network(None, cx)
        });
        match &f.state {
            Phase::Fill => {
                if let Some(a) = &f.apple {
                    let mut existing = row();
                    for (i, (name, target)) in a.saved().enumerate() {
                        existing = existing.child(self.button(
                            format!("saved-{i}"),
                            format!("Use {name} · {}", target.address()),
                            Style::Selected,
                            cx,
                            move |s, cx| s.existing_tv(target.clone(), cx),
                        ))
                    }
                    if a.saved().next().is_some() {
                        out = out.child(card().child(title("Already paired")).child(existing))
                    }
                }
                let mut form = card()
                    .child(note("Name on this Hub"))
                    .child(self.name.clone());
                if let Some(help) =
                    spec.and_then(|s| s.instructions.as_ref().or(s.description.as_ref()))
                {
                    form = form.child(note(help.clone()))
                }
                for (field, input) in def.config_fields.iter().zip(&f.fields) {
                    form = form
                        .child(note(if field.label.is_empty() {
                            field.key.clone()
                        } else {
                            field.label.clone()
                        }))
                        .child(input.clone())
                }
                out = out.child(form);
                if let Some(spec) = spec {
                    buttons = buttons.child(
                        self.button(
                            "pair-device",
                            spec.button_label
                                .clone()
                                .unwrap_or_else(|| "Start pairing".into()),
                            Style::Main,
                            cx,
                            |s, cx| s.connect_network(cx),
                        ),
                    )
                }
                if !pair::must_pair(spec) {
                    buttons = buttons.child(add)
                }
            }
            Phase::Code(c) => {
                if let Some(target) = &c.target {
                    out = out.child(note(format!("Apple TV   ·   {}", target.address())))
                }
                out = out
                    .child(note(spec.and_then(|s| s.prompt.clone()).unwrap_or_else(
                        || "Enter the code shown on your device.".into(),
                    )))
                    .child(f.pin.clone());
                buttons = buttons.child(self.button(
                    "send-pin",
                    "Confirm code",
                    Style::Main,
                    cx,
                    |s, cx| s.connect_network(cx),
                ))
            }
            Phase::Ready(c) => {
                out = out
                    .child(note(
                        "Connection ready. Review the name and choose how to save it.",
                    ))
                    .child(self.name.clone());
                if let (Some(inv), Some(target)) = (&f.apple, &c.target) {
                    out=out.child(note(format!("{}   ·   Combining keeps the original infrared device and hides a matching network duplicate after verification.",target.address())));
                    match inv.choices(target) {
                        Err(msg) => out = out.child(note(msg).text_color(theme::error())),
                        Ok(choices) => {
                            for (i, choice) in choices.into_iter().enumerate() {
                                let label = match &choice {
                                    Choice::Use(id) => format!("Keep {}", inv.name(id)),
                                    Choice::Combine(id) => {
                                        format!("Combine with {} · #{id}", inv.name(id))
                                    }
                                    Choice::Finish(id) => {
                                        format!("Finish combining {}", inv.name(id))
                                    }
                                    Choice::New => "Add as separate device".to_owned(),
                                };
                                buttons = buttons.child(self.button(
                                    format!("apple-choice{i}"),
                                    label,
                                    Style::Selected,
                                    cx,
                                    move |s, cx| s.save_network(Some(choice.clone()), cx),
                                ));
                            }
                        }
                    }
                } else {
                    buttons = buttons.child(add)
                }
            }
        }
        out.child(buttons)
    }
    fn results(&self, brand: Option<&Item>, items: &[Item], cx: &mut Context<Self>) -> Div {
        let filter = archive::search_key(self.query.read(cx).text());
        let mut out = col()
            .gap_4()
            .child(title(
                brand
                    .map(|b| format!("Choose a {} model", b.title))
                    .unwrap_or_else(|| "Choose a brand".into()),
            ))
            .child(note(
                "Harmony IR Archive   ·   Infrared only   ·   No plugin required",
            ))
            .child(self.query.clone());
        let mut options = div().grid().grid_cols(3).gap(px(8.));
        let mut list = card().p_0().gap_0().overflow_hidden();
        let mut n = 0;
        // The makers most homes have, above a list of thousands that starts with "1 by one".
        let mut popular = card().p_0().gap_0().overflow_hidden();
        let mut known = 0;
        if !self.wide && brand.is_none() && filter.is_empty() {
            for name in POPULAR {
                let Some(item) = items
                    .iter()
                    .find(|m| archive::search_key(&m.title) == archive::search_key(name))
                    .cloned()
                else {
                    continue;
                };
                known += 1;
                popular = popular.child(self.pick(
                    format!("popular-{name}"),
                    format!("{}, {}", item.title, plural(item.number as usize, "model")),
                    item.title.clone(),
                    Some(item.number.to_string()),
                    known > 1,
                    cx,
                    move |s, cx| s.browse(Some(item.clone()), cx),
                ));
            }
        }
        for (i, item) in matching(items, &filter) {
            n += 1;
            if n > 60 {
                break;
            }
            let item = item.clone();
            let label = item.title.clone();
            // How many models a brand has. A model's own number says nothing to a person.
            let count = brand.is_none().then_some(item.number);
            let accessible = match count {
                Some(1) => format!("{label}, 1 model"),
                Some(n) => format!("{label}, {n} models"),
                None => label.clone(),
            };
            let b = brand.cloned();
            if !self.wide {
                list = list.child(self.pick(
                    format!("result{i}"),
                    accessible,
                    label,
                    count.map(|n| n.to_string()),
                    n > 1,
                    cx,
                    move |s, cx| match b.clone() {
                        Some(brand) => s.select(brand, item.clone(), cx),
                        None => s.browse(Some(item.clone()), cx),
                    },
                ));
                continue;
            }
            options = options.child(
                self.pressable(
                    format!("result{i}"),
                    accessible.into(),
                    Style::Plain,
                    cx,
                    move |s, cx| {
                        if let Some(brand) = b.clone() {
                            s.select(brand, item.clone(), cx)
                        } else {
                            s.browse(Some(item.clone()), cx)
                        }
                    },
                )
                .justify_between()
                .min_h(px(48.))
                .child(div().flex_1().min_w_0().truncate().child(label))
                .children(count.map(|n| note(n.to_string()))),
            );
        }
        if n == 0 {
            out = out.child(note("No matches. Try a shorter brand or model number."))
        }
        if n > 60 && known == 0 {
            out = out.child(note(
                "Showing the first 60 results. Type more to narrow the list.",
            ))
        }
        if self.wide {
            out.child(options)
        } else {
            out.when(known > 0, |v| {
                v.child(title("Popular"))
                    .child(popular)
                    .child(title("All brands"))
                    .when(n > 60, |v| {
                        v.child(note("The first 60 are here. Search to find any other."))
                    })
            })
            .when(n > 0, |v| v.child(list))
        }
    }
    /// One line of a list to choose from.
    #[allow(clippy::too_many_arguments)]
    fn pick(
        &self,
        key: String,
        label: String,
        name: String,
        detail: Option<String>,
        divided: bool,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let idle = self.busy.is_none();
        let role = if idle {
            AndroidRole::Button
        } else {
            AndroidRole::Disabled
        };
        line()
            .id(ElementId::Name(key.into()))
            .role(Role::Button)
            .aria_label(label.clone())
            .children(android_node(&label, role))
            .min_h(px(52.))
            .px_4()
            .when(divided, |v| {
                v.border_t_1().border_color(theme::divider())
            })
            .when(idle, |v| {
                v.focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .hover(|s| s.bg(theme::key()))
                    .active(|s| s.bg(theme::key_raised()))
                    .focus_visible(|s| s.bg(theme::key_raised()))
                    .on_click(cx.listener(move |this, _, _, cx| act(this, cx)))
            })
            .when(!idle, |v| v.opacity(0.5))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .py_2()
                    .text_size(px(15.))
                    .child(name),
            )
            .children(detail.map(note))
            .child(glyph("DirectionRight", MUTED, 15.))
            .into_any_element()
    }
    fn review(&self, p: &Profile, selected: &[bool], cx: &mut Context<Self>) -> Div {
        let count = selected.iter().filter(|v| **v).count();
        let mut head = row()
            .child(title(format!("{} {}", p.brand, p.model)))
            .child(tag("Infrared", true))
            .when(self.wide, |v| v.child(div().flex_1()));
        if count > 0 {
            head = head.child(self.button("add", "Add to Hub", Style::Main, cx, |s, cx| {
                s.install_ir(cx)
            }))
        }
        let mut out = col()
            .gap_4()
            .child(head)
            .child(note(
                "Creates a new device. Choose which commands to save. No signals will be sent.",
            ))
            .child(self.name.clone());
        if p.skipped != 0 {
            out = out.child(note(if p.skipped == 1 {
                "Skipped one unsupported or repeated entry.".to_owned()
            } else {
                format!("Skipped {} unsupported or repeated entries.", p.skipped)
            }))
        }
        let mut bar = row().child(title(format!("{count} of {} commands", selected.len())));
        for (label, value) in [("Select all", true), ("Clear", false)] {
            bar = bar.child(self.button(label, label, Style::Plain, cx, move |s, cx| {
                if let Screen::Review(_, v) = &mut s.screen {
                    v.fill(value);
                    cx.notify()
                }
            }))
        }
        let mut choices = row();
        for (i, (cmd, on)) in p.commands.iter().zip(selected).enumerate() {
            let name = cmd["name"].as_str().unwrap_or("");
            choices = choices.child(self.button(
                format!("cmd{i}"),
                if *on {
                    format!("✓  {name}")
                } else {
                    name.to_owned()
                },
                if *on { Style::Selected } else { Style::Plain },
                cx,
                move |s, cx| {
                    if let Screen::Review(_, v) = &mut s.screen {
                        v[i] = !v[i];
                        cx.notify()
                    }
                },
            ))
        }
        out.child(bar)
            .child(choices)
            .child(note(if self.model_list.is_some() {"Source · Harmony IR Archive by pickysysadmin"} else {"Source · Local READYWARE JSON. Only infrared command names and signals will be saved."}))
    }
    fn confirmation(&self, action: &Action, cx: &mut Context<Self>) -> Div {
        let (heading,warning,cta,danger)=match action{
 Action::Delete(row)=>(format!("Remove {}?",row["name"].as_str().unwrap_or("device")),"This deletes its commands, including learned infrared. Remove it from any activities first. Plugins stay installed.","Remove device",true),
 Action::Unpair(r,..)=>(format!("Unpair {}?",r.name),"The remote will stop controlling this Hub until you pair it again. Its plugin stays installed.","Unpair remote",true),
 Action::Install(e)=>(format!("Install {} on this Hub?",e.name()),"Plugins run code on your Hub. Only continue if you trust the source. Pairing is a separate step.","Install plugin",false),
 Action::Remove(e)=>(format!("Remove the {} plugin?",e.name()),"This can erase saved settings and pairings. Remove dependent devices or unpair the remote first. Reinstalling may require setup again.","Remove plugin",true),
 Action::Activate(_)=>("Enable the PS3 Blu-ray remote?".into(),"This uses the input plugin already on this Hub. You can pair the remote afterwards.","Enable plugin",false),
 Action::Pair(true)=>("Pair a PS3 Blu-ray remote".into(),"Start pairing, then hold START and ENTER together on the Sony remote until the Hub detects it.","Start pairing",false),
 Action::Pair(false)=>("Pair a Harmony remote".into(),"Keep the remote close to this Hub. After starting, hold Menu and Mute together or open RF Pairing in the touchscreen settings. Touchscreen handsets need compatible firmware.","Start pairing",false),
 };
        let mut card = card().gap_4().child(title(heading)).child(note(warning));
        if let Action::Install(e) = action {
            if let Some(o) = &e.offer {
                let source = match o.source {
                    p::Source::Hub => "Community catalog",
                    p::Source::Official => "Official catalog",
                    p::Source::BuiltIn | p::Source::Fork => "Pinned package",
                };
                let host = o
                    .download_url
                    .split('/')
                    .nth(2)
                    .unwrap_or_default()
                    .rsplit('@')
                    .next()
                    .unwrap_or_default();
                card = card.child(note(format!("{source}   ·   {}   ·   {host}", o.version)));
            }
        }
        card.child(
            row()
                .child(self.button(
                    "confirm",
                    cta,
                    if danger { Style::Delete } else { Style::Main },
                    cx,
                    |s, cx| s.apply(cx),
                ))
                .child(self.button("cancel", "Cancel", Style::Plain, cx, |s, cx| {
                    s.go(Screen::Overview, cx)
                })),
        )
    }
    pub(super) fn view(&self, cx: &mut Context<Self>) -> Div {
        let overview = matches!(self.screen, Screen::Overview);
        const AREAS: [(Area, &str); 2] = [(Area::Devices, "Devices"), (Area::Remotes, "Remotes")];
        let mut top = if self.wide {
            self.bar()
        } else {
            line().flex_none().gap_2().px_4().pt_3()
        };
        if !overview {
            top = top.child(self.icon_button(
                "back",
                "DirectionLeft",
                "Back",
                cx,
                |s, cx| match &s.screen {
                    Screen::Models(..) => s.browse(None, cx),
                    Screen::Review(..) => {
                        if let Some((b, rows)) = s.model_list.take() {
                            s.go(Screen::Models(b, rows), cx)
                        } else {
                            s.go(Screen::Overview, cx)
                        }
                    }
                    Screen::Switching(_) => s.leave(Exit::Back, cx),
                    _ => s.go(Screen::Overview, cx),
                },
            ))
        }
        if self.wide {
            let mut areas = line()
                .flex_none()
                .gap(px(2.))
                .p(px(3.))
                .rounded(corner() + px(3.))
                .bg(theme::key());
            for (a, label) in AREAS {
                areas = areas.child(self.button(
                    label,
                    label,
                    if self.area == a {
                        Style::Selected
                    } else {
                        Style::Plain
                    },
                    cx,
                    move |s, cx| s.leave(Exit::Area(a), cx),
                ))
            }
            top = top.child(areas);
        }
        if self.link.demo {
            let label = if self.wide {
                "Preview · Simulated Hub"
            } else {
                "Preview"
            };
            top = top.child(tag(label, false))
        } else if self.wide || !overview {
            top = top.child(note(self.hub.clone()).truncate())
        } else {
            top = top.child(title(self.hub.clone()).truncate())
        }
        top = top.child(div().flex_1());
        if overview {
            top = top.child(self.icon_button("refresh", "refresh", "Refresh", cx, |s, cx| {
                s.notice = None;
                s.reload(cx)
            }))
        }
        top = top.child(self.button("done", "Done", Style::Plain, cx, |s, cx| {
            s.leave(Exit::Close, cx)
        }));
        let (id, content) = match &self.screen {
            Screen::Overview => (
                if self.area == Area::Devices {
                    "devices"
                } else {
                    "remotes"
                },
                self.overview(cx),
            ),
            Screen::Input(e) => return self.input_view(e, cx),
            Screen::Switching(e) => ("switching", self.switching_view(e, cx)),
            Screen::Network(f) => ("network", self.network_view(f, cx)),
            Screen::Plugins => ("plugins", self.plugin_rows(true, cx)),
            Screen::Brands(rows) => ("brands", self.results(None, rows, cx)),
            Screen::Models(b, rows) => ("models", self.results(Some(b), rows, cx)),
            Screen::Review(p, v) => ("review", self.review(p, v, cx)),
            Screen::Confirm(action) => ("confirm-action", self.confirmation(action, cx)),
        };
        let mut frame = col()
            .flex_1()
            .min_h_0()
            .gap_0()
            .when(!self.wide && overview, |v| {
                v.child(div().flex_none().px_4().pt_4().child(
                    self.segments(&AREAS, self.area, cx, |s, area, cx| {
                        s.leave(Exit::Area(area), cx)
                    }),
                ))
            });
        let word = match (self.busy, &self.problem, &self.notice) {
            (Some(msg), ..) => Some(note(msg).text_color(theme::primary())),
            (_, Some(msg), _) => Some(note(msg.clone()).text_color(theme::error())),
            (_, _, Some(msg)) => Some(note(msg.clone()).text_color(theme::live())),
            _ => None,
        };
        // The gutter scrolls along, so that the bar stays beside the cards.
        frame = frame.children(word.map(|word| div().flex_none().px_4().pt_4().child(word)));
        let frame = frame.child(
            crate::scroll::area(
                id,
                div().min_h_0().flex_1(),
                div()
                    .px_4()
                    .pt_4()
                    .child(content.mx_auto().max_w(px(1024.)).w_full().pb_6()),
            ),
        )
        .children(match &self.screen {
            Screen::Switching(e) => self.switching_bar(e, cx).map(|bar| div().flex_none().px_4().pt_3().pb_4().child(bar)),
            _ => None,
        });
        col()
            .size_full()
            .min_h_0()
            .gap_0()
            .when(!cfg!(target_os = "android"), |d| d.bg(page()))
            .text_color(theme::text())
            .child(top)
            .child(frame)
    }
}
fn can_map(remote: &Remote) -> bool {
    remote.kind == r::Kind::Ps3
        || matches!(remote.kind, r::Kind::Rf { slot: 1..=6 })
            && matches!(
                remote.family,
                r::Family::Elite
                    | r::Family::Ultimate
                    | r::Family::Companion
                    | r::Family::SmartControl
            )
}
