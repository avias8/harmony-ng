// Sculpted hardware remote bezel + razor-sharp native 240×320 GPUI preview renderer.
// Mirrors payload/source/remote/remote_theme.c layout geometry for all 5 remote screens.

use super::color::{hex_to_rgba, quantize_565};
use super::model::{GridStyle, HomeLayout, KeypadStyle, NavigationMode, RowStyle, ThemeDocument};
use crate::theme;
use gpui::{div, prelude::*, px, AnyElement, Div, Rgba};

pub const REMOTE_W: f32 = 240.0;
pub const REMOTE_H: f32 = 320.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PreviewScreen {
    #[default]
    Home,
    Activity,
    Devices,
    Numpad,
    Settings,
}

impl PreviewScreen {
    pub const ALL: &[Self] = &[
        Self::Home,
        Self::Activity,
        Self::Devices,
        Self::Numpad,
        Self::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Activity => "Activity",
            Self::Devices => "Devices",
            Self::Numpad => "Numpad",
            Self::Settings => "Settings",
        }
    }
}

#[derive(Debug, Clone)]
pub struct PreviewItem {
    pub id: String,
    pub label: String,
    pub glyph: &'static str,
}

pub fn default_activities() -> Vec<PreviewItem> {
    vec![
        PreviewItem {
            id: "watch_tv".to_owned(),
            label: "Watch TV".to_owned(),
            glyph: "TV",
        },
        PreviewItem {
            id: "watch_movie".to_owned(),
            label: "Watch Movie".to_owned(),
            glyph: "MV",
        },
        PreviewItem {
            id: "listen_music".to_owned(),
            label: "Listen to Music".to_owned(),
            glyph: "AU",
        },
        PreviewItem {
            id: "play_ps5".to_owned(),
            label: "Play PS5".to_owned(),
            glyph: "GM",
        },
    ]
}

pub fn default_devices() -> Vec<PreviewItem> {
    vec![
        PreviewItem {
            id: "lg_oled".to_owned(),
            label: "LG OLED TV".to_owned(),
            glyph: "TV",
        },
        PreviewItem {
            id: "denon_avr".to_owned(),
            label: "Denon AVR-X3800H".to_owned(),
            glyph: "AV",
        },
        PreviewItem {
            id: "apple_tv".to_owned(),
            label: "Apple TV 4K".to_owned(),
            glyph: "ST",
        },
        PreviewItem {
            id: "sonos_arc".to_owned(),
            label: "Sonos Arc".to_owned(),
            glyph: "SP",
        },
    ]
}

fn col(doc: &ThemeDocument, key: &str, sim565: bool) -> Rgba {
    let raw = if key == "line_art" {
        doc.line_art.as_str()
    } else {
        doc.color(key)
    };
    if sim565 {
        hex_to_rgba(&quantize_565(raw))
    } else {
        hex_to_rgba(raw)
    }
}

fn mini_glyph(kind: &str, stroke: Rgba, size: f32) -> Div {
    let box_el = div()
        .w(px(size))
        .h(px(size))
        .flex()
        .items_center()
        .justify_center();
    match kind {
        "TV" | "MV" => box_el.child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(2.0))
                .child(
                    div()
                        .w(px(size * 0.88))
                        .h(px(size * 0.56))
                        .rounded(px(2.0))
                        .border_1()
                        .border_color(stroke),
                )
                .child(div().w(px(size * 0.48)).h(px(1.5)).bg(stroke)),
        ),
        "GM" => box_el.child(
            div()
                .w(px(size * 0.9))
                .h(px(size * 0.54))
                .rounded(px(size * 0.25))
                .border_1()
                .border_color(stroke)
                .flex()
                .items_center()
                .justify_between()
                .px(px(3.0))
                .child(div().w(px(3.5)).h(px(3.5)).rounded_full().bg(stroke))
                .child(div().w(px(3.5)).h(px(3.5)).rounded_full().bg(stroke)),
        ),
        "AU" | "SP" => box_el.child(
            div()
                .flex()
                .items_end()
                .gap(px(2.0))
                .child(div().w(px(2.5)).h(px(size * 0.35)).rounded(px(1.0)).bg(stroke))
                .child(div().w(px(2.5)).h(px(size * 0.68)).rounded(px(1.0)).bg(stroke))
                .child(div().w(px(2.5)).h(px(size * 0.48)).rounded(px(1.0)).bg(stroke)),
        ),
        _ => box_el.child(
            div()
                .w(px(size * 0.68))
                .h(px(size * 0.68))
                .rounded_full()
                .border_1()
                .border_color(stroke)
                .flex()
                .items_center()
                .justify_center()
                .child(div().w(px(3.5)).h(px(3.5)).rounded_full().bg(stroke)),
        ),
    }
}

pub fn render_remote_bezel(
    doc: &ThemeDocument,
    screen: PreviewScreen,
    sim565: bool,
    activities: &[PreviewItem],
    devices: &[PreviewItem],
) -> AnyElement {
    let accent = col(doc, "accent", sim565);
    let glow = theme::alpha(accent, 0.16);
    let rim_hi = gpui::rgb(0x2d3748);
    let chassis = gpui::rgb(0x10141c);
    let chassis_inner = gpui::rgb(0x090c11);

    // Outer ambient glow + sculpted aluminum bezel
    div()
        .p(px(6.0))
        .rounded(px(28.0))
        .bg(glow)
        .child(
            div()
                .w(px(REMOTE_W + 24.0))
                .rounded(px(22.0))
                .bg(chassis)
                .border_1()
                .border_color(rim_hi)
                .pt(px(14.0))
                .pb(px(14.0))
                .px(px(12.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(10.0))
                // Top IR/speaker sensor pill
                .child(
                    div()
                        .w(px(46.0))
                        .h(px(4.0))
                        .rounded_full()
                        .bg(gpui::rgb(0x202736)),
                )
                // Recessed 240×320 screen cavity
                .child(
                    div()
                        .p(px(2.0))
                        .rounded(px(10.0))
                        .bg(chassis_inner)
                        .border_1()
                        .border_color(gpui::rgb(0x1c2330))
                        .child(render_screen(doc, screen, sim565, activities, devices)),
                )
                // Bottom anodized LED indicator bar
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(6.0))
                        .child(div().w(px(18.0)).h(px(3.0)).rounded_full().bg(gpui::rgb(0x242c3b)))
                        .child(div().w(px(28.0)).h(px(3.5)).rounded_full().bg(accent))
                        .child(div().w(px(18.0)).h(px(3.0)).rounded_full().bg(gpui::rgb(0x242c3b))),
                ),
        )
        .into_any_element()
}

fn render_screen(
    doc: &ThemeDocument,
    screen: PreviewScreen,
    sim565: bool,
    activities: &[PreviewItem],
    devices: &[PreviewItem],
) -> Div {
    let bg = col(doc, "bg", sim565);
    let status_bg = col(doc, "status_bg", sim565);
    let header_bg = col(doc, "header", sim565);
    let divider = col(doc, "divider", sim565);
    let text = col(doc, "text", sim565);
    let muted = col(doc, "text_muted", sim565);
    let accent = col(doc, "accent", sim565);
    let footer_mode = doc.navigation == NavigationMode::Footer;

    let title = match screen {
        PreviewScreen::Home => "Activities",
        PreviewScreen::Activity => "Watch TV",
        PreviewScreen::Devices => "Devices",
        PreviewScreen::Numpad => "Keypad",
        PreviewScreen::Settings => "Settings",
    };

    let mut root = div()
        .w(px(REMOTE_W))
        .h(px(REMOTE_H))
        .rounded(px(8.0))
        .overflow_hidden()
        .bg(bg)
        .flex()
        .flex_col()
        // Status bar (20 px)
        .child(
            div()
                .h(px(20.0))
                .px(px(8.0))
                .bg(status_bg)
                .flex()
                .items_center()
                .justify_between()
                .text_size(px(9.5))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(muted)
                .child("9:41")
                .child("Wi-Fi  88%"),
        );

    if !footer_mode {
        root = root.child(
            div()
                .h(px(28.0))
                .px(px(10.0))
                .bg(header_bg)
                .border_b_1()
                .border_color(divider)
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(text)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(accent)
                        .child(if screen == PreviewScreen::Home {
                            "Devices ›"
                        } else {
                            "Back"
                        }),
                ),
        );
    }

    let body = match screen {
        PreviewScreen::Home => render_home(doc, sim565, activities),
        PreviewScreen::Activity => render_activity(doc, sim565),
        PreviewScreen::Devices => render_devices(doc, sim565, devices),
        PreviewScreen::Numpad => render_numpad(doc, sim565),
        PreviewScreen::Settings => render_settings(doc, sim565),
    };

    root = root.child(div().flex_1().overflow_hidden().p(px(6.0)).child(body));

    if footer_mode {
        let opacity = f32::from(doc.footer_opacity) / 100.0;
        let tabs = [
            ("Home", PreviewScreen::Home),
            ("Devices", PreviewScreen::Devices),
            ("Menu", PreviewScreen::Settings),
        ];
        root = root.child(
            div()
                .h(px(32.0))
                .bg(theme::alpha(header_bg, opacity))
                .border_t_1()
                .border_color(divider)
                .flex()
                .items_center()
                .children(tabs.into_iter().map(|(label, target)| {
                    let active = screen == target;
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(10.5))
                        .font_weight(if active {
                            gpui::FontWeight::SEMIBOLD
                        } else {
                            gpui::FontWeight::MEDIUM
                        })
                        .text_color(if active { accent } else { muted })
                        .child(label)
                })),
        );
    }

    root
}

fn render_home(doc: &ThemeDocument, sim565: bool, activities: &[PreviewItem]) -> Div {
    let card = col(doc, "card", sim565);
    let card_sel = col(doc, "card_sel", sim565);
    let card_border = col(doc, "card_border", sim565);
    let divider = col(doc, "divider", sim565);
    let outline = col(doc, "outline", sim565);
    let text = col(doc, "text", sim565);
    let muted = col(doc, "text_muted", sim565);
    let accent = col(doc, "accent", sim565);
    let success = col(doc, "success", sim565);
    let well = col(doc, "icon_well", sim565);
    let well_sel = col(doc, "icon_well_sel", sim565);
    let well_border = col(doc, "icon_well_border", sim565);
    let line_art = col(doc, "line_art", sim565);
    let large = doc.has_large_text("activities");

    let items: Vec<&PreviewItem> = activities.iter().take(4).collect();

    match doc.layout {
        HomeLayout::Grid => {
            let textured = doc.grid_style == GridStyle::Textured;
            let mut grid = div().flex().flex_col().gap(px(6.0)).pt(px(2.0));
            for chunk in items.chunks(2) {
                let mut row = div().flex().gap(px(6.0));
                for (local_idx, item) in chunk.iter().enumerate() {
                    let selected = std::ptr::eq(*item, items[0]) && local_idx == 0;
                    let override_lbl = doc
                        .grid_labels
                        .iter()
                        .find(|l| l.id == item.id && !l.label.is_empty())
                        .map(|l| l.label.as_str());
                    let raw = override_lbl.unwrap_or(&item.label);
                    let display = if doc.grid_uppercase {
                        raw.to_uppercase()
                    } else {
                        raw.to_owned()
                    };
                    let wide = doc.grid_wide_icons.iter().any(|id| id == &item.id);
                    let tile_bg = if textured {
                        theme::mix(if selected { card_sel } else { card }, accent, 0.14)
                    } else if selected {
                        card_sel
                    } else {
                        card
                    };
                    let icon_box = div()
                        .pt(px(f32::from(doc.grid_icon_offset_y)))
                        .child(if textured && doc.grid_art_outline {
                            div()
                                .p(px(4.0))
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(theme::alpha(accent, 0.5))
                                .child(mini_glyph(
                                    item.glyph,
                                    if selected { accent } else { line_art },
                                    if wide { 24.0 } else { 18.0 },
                                ))
                        } else {
                            div().child(mini_glyph(
                                item.glyph,
                                if selected { accent } else { line_art },
                                if wide { 26.0 } else { 20.0 },
                            ))
                        });

                    row = row.child(
                        div()
                            .w(px(110.0))
                            .h(px(86.0))
                            .rounded(px(8.0))
                            .bg(tile_bg)
                            .border_1()
                            .border_color(if selected { accent } else { card_border })
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_between()
                            .py(px(10.0))
                            .px(px(6.0))
                            .child(icon_box)
                            .child(
                                div()
                                    .w_full()
                                    .truncate()
                                    .text_center()
                                    .text_size(px(if large { 12.0 } else { 10.5 }))
                                    .font_weight(if selected {
                                        gpui::FontWeight::SEMIBOLD
                                    } else {
                                        gpui::FontWeight::MEDIUM
                                    })
                                    .text_color(text)
                                    .child(display),
                            ),
                    );
                }
                grid = grid.child(row);
            }
            grid
        }
        HomeLayout::Carousel => {
            let item = items[0];
            div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(14.0))
                .pt(px(18.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .w(px(18.0))
                                .h(px(136.0))
                                .rounded_r(px(10.0))
                                .bg(card)
                                .border_1()
                                .border_color(outline),
                        )
                        .child(
                            div()
                                .w(px(164.0))
                                .h(px(172.0))
                                .rounded(px(14.0))
                                .bg(card_sel)
                                .border_2()
                                .border_color(accent)
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap(px(14.0))
                                .child(
                                    div()
                                        .w(px(64.0))
                                        .h(px(64.0))
                                        .rounded(px(14.0))
                                        .bg(well_sel)
                                        .border_1()
                                        .border_color(well_border)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(mini_glyph(item.glyph, accent, 30.0)),
                                )
                                .child(
                                    div()
                                        .text_size(px(if large { 16.0 } else { 14.0 }))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(text)
                                        .child(item.label.clone()),
                                ),
                        )
                        .child(
                            div()
                                .w(px(18.0))
                                .h(px(136.0))
                                .rounded_l(px(10.0))
                                .bg(card)
                                .border_1()
                                .border_color(outline),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .children((0..4).map(|i| {
                            div()
                                .w(px(if i == 0 { 10.0 } else { 5.0 }))
                                .h(px(5.0))
                                .rounded_full()
                                .bg(if i == 0 { accent } else { outline })
                        })),
                )
        }
        HomeLayout::List => {
            let flat = doc.rows == RowStyle::Flat;
            let row_h = if large { 54.0 } else { 48.0 };
            div()
                .flex()
                .flex_col()
                .gap(px(if flat { 0.0 } else { 6.0 }))
                .children(items.iter().enumerate().map(|(idx, item)| {
                    let selected = idx == 0;
                    let mut row = div()
                        .h(px(row_h))
                        .px(px(8.0))
                        .flex()
                        .items_center()
                        .gap(px(10.0));
                    if flat {
                        row = row
                            .bg(if selected { card_sel } else { gpui::rgba(0) })
                            .border_b_1()
                            .border_color(divider);
                    } else {
                        row = row
                            .rounded(px(8.0))
                            .bg(if selected { card_sel } else { card })
                            .border_1()
                            .border_color(if selected { accent } else { card_border });
                    }
                    row.child(
                        div()
                            .w(px(30.0))
                            .h(px(30.0))
                            .rounded(px(7.0))
                            .bg(if selected { well_sel } else { well })
                            .border_1()
                            .border_color(well_border)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(mini_glyph(
                                item.glyph,
                                if selected { accent } else { line_art },
                                16.0,
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(if large { 14.0 } else { 12.0 }))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(text)
                                    .child(item.label.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(9.5))
                                    .text_color(if selected { success } else { muted })
                                    .child(if selected { "Active" } else { "Tap to start" }),
                            ),
                    )
                }))
        }
    }
}

fn render_activity(doc: &ThemeDocument, sim565: bool) -> Div {
    let card = col(doc, "card", sim565);
    let card_sel = col(doc, "card_sel", sim565);
    let card_border = col(doc, "card_border", sim565);
    let outline = col(doc, "outline", sim565);
    let text = col(doc, "text", sim565);
    let muted = col(doc, "text_muted", sim565);
    let accent = col(doc, "accent", sim565);
    let danger = col(doc, "danger", sim565);
    let danger_dim = col(doc, "danger_dim", sim565);
    let large = doc.has_large_text("activity");

    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .rounded(px(10.0))
                .bg(card)
                .border_1()
                .border_color(card_border)
                .p(px(10.0))
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(
                    div()
                        .text_size(px(9.5))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(accent)
                        .child("NOW PLAYING"),
                )
                .child(
                    div()
                        .text_size(px(if large { 16.0 } else { 14.0 }))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(text)
                        .child("Living Room TV"),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(muted)
                        .child("Apple TV 4K · HDMI 2"),
                ),
        )
        .child(
            div()
                .h(px(8.0))
                .rounded_full()
                .bg(card)
                .border_1()
                .border_color(outline)
                .overflow_hidden()
                .child(div().w(px(132.0)).h_full().rounded_full().bg(accent)),
        )
        .child(
            div()
                .flex()
                .gap(px(6.0))
                .children([("Guide", true), ("Menu", false)].into_iter().map(|(l, sel)| {
                    div()
                        .flex_1()
                        .h(px(36.0))
                        .rounded(px(8.0))
                        .bg(if sel { card_sel } else { card })
                        .border_1()
                        .border_color(if sel { accent } else { card_border })
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(if large { 13.0 } else { 11.5 }))
                        .text_color(text)
                        .child(l)
                })),
        )
        .child(
            div()
                .flex()
                .gap(px(6.0))
                .children(["Info", "Exit"].into_iter().map(|l| {
                    div()
                        .flex_1()
                        .h(px(36.0))
                        .rounded(px(8.0))
                        .bg(card)
                        .border_1()
                        .border_color(card_border)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(if large { 13.0 } else { 11.5 }))
                        .text_color(text)
                        .child(l)
                })),
        )
        .child(
            div()
                .h(px(34.0))
                .rounded(px(8.0))
                .bg(card)
                .border_1()
                .border_color(danger_dim)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.5))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(danger)
                .child("Power Off"),
        )
}

fn render_devices(doc: &ThemeDocument, sim565: bool, devices: &[PreviewItem]) -> Div {
    let card = col(doc, "card", sim565);
    let card_sel = col(doc, "card_sel", sim565);
    let card_border = col(doc, "card_border", sim565);
    let text = col(doc, "text", sim565);
    let accent = col(doc, "accent", sim565);
    let well = col(doc, "icon_well", sim565);
    let icon_outline = col(doc, "icon_outline", sim565);
    let line_art = col(doc, "line_art", sim565);
    let large = doc.has_large_text("devices");

    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .children(devices.iter().take(4).enumerate().map(|(idx, dev)| {
            let sel = idx == 0;
            div()
                .h(px(if large { 50.0 } else { 44.0 }))
                .px(px(8.0))
                .rounded(px(8.0))
                .bg(if sel { card_sel } else { card })
                .border_1()
                .border_color(if sel { accent } else { card_border })
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .w(px(28.0))
                        .h(px(28.0))
                        .rounded(px(6.0))
                        .bg(well)
                        .border_1()
                        .border_color(icon_outline)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(mini_glyph(dev.glyph, if sel { accent } else { line_art }, 15.0)),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(if large { 13.5 } else { 12.0 }))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(text)
                        .child(dev.label.clone()),
                )
        }))
}

fn render_numpad(doc: &ThemeDocument, sim565: bool) -> Div {
    let card = col(doc, "card", sim565);
    let card_sel = col(doc, "card_sel", sim565);
    let card_border = col(doc, "card_border", sim565);
    let text = col(doc, "text", sim565);
    let muted = col(doc, "text_muted", sim565);
    let accent = col(doc, "accent", sim565);
    let tel = doc.keypad == KeypadStyle::Telephone;

    let keys: [(&str, &str); 12] = [
        ("1", ""),
        ("2", "ABC"),
        ("3", "DEF"),
        ("4", "GHI"),
        ("5", "JKL"),
        ("6", "MNO"),
        ("7", "PQRS"),
        ("8", "TUV"),
        ("9", "WXYZ"),
        ("∗", ""),
        ("0", ""),
        ("#", ""),
    ];
    let mut grid = div().flex().flex_col().gap(px(6.0)).pt(px(4.0));
    for (r_idx, chunk) in keys.chunks(3).enumerate() {
        let mut row = div().flex().gap(px(6.0));
        for (c_idx, (digit, sub)) in chunk.iter().enumerate() {
            let sel = r_idx == 1 && c_idx == 1;
            row = row.child(
                div()
                    .flex_1()
                    .h(px(48.0))
                    .rounded(px(8.0))
                    .bg(if sel { card_sel } else { card })
                    .border_1()
                    .border_color(if sel { accent } else { card_border })
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(text)
                            .child(*digit),
                    )
                    .when(tel && !sub.is_empty(), |d| {
                        d.child(div().text_size(px(7.5)).text_color(muted).child(*sub))
                    }),
            );
        }
        grid = grid.child(row);
    }
    grid
}

fn render_settings(doc: &ThemeDocument, sim565: bool) -> Div {
    let card = col(doc, "card", sim565);
    let card_border = col(doc, "card_border", sim565);
    let text = col(doc, "text", sim565);
    let muted = col(doc, "text_muted", sim565);
    let accent = col(doc, "accent", sim565);
    let warning = col(doc, "warning", sim565);
    let warning_bg = col(doc, "warning_bg", sim565);
    let success = col(doc, "success", sim565);
    let info = col(doc, "info", sim565);
    let large = doc.has_large_text("settings");

    let rows = [
        ("Theme", "Custom", accent, card),
        ("Brightness", "80%", muted, card),
        ("Confirmation", "Pending", warning, warning_bg),
        ("Hub link", "Online", success, card),
        ("Theme API", "v1 · OK", info, card),
    ];
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .children(rows.into_iter().map(|(label, value, tone, bg)| {
            div()
                .h(px(38.0))
                .px(px(10.0))
                .rounded(px(8.0))
                .bg(bg)
                .border_1()
                .border_color(card_border)
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(if large { 13.0 } else { 11.5 }))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(text)
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(tone)
                        .child(value),
                )
        }))
}
