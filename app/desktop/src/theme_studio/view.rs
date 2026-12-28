// Refined split-pane GPUI Remote Theme Studio workbench.
// Built on demrios-de/harmony-ng-theme-studio (MIT License, Discussion #970).

use super::archive::{
    build_hub_tar_gz, sanitize_plugin_id, validate_plugin_package, PackageOptions, ThemeFile,
    MAX_FILES, MAX_UNPACKED_BYTES,
};
use super::color::{contrast, contrast_grade, hex_to_rgba, parse_hex, quantize_565, to_hex};
use super::model::{
    build_theme_json, validate, GridStyle, HomeLayout, KeypadStyle, NavigationMode, RowStyle,
    ThemeDocument, LARGE_TEXT_VIEWS, LIMITS_OFFSET_MAX, PALETTE_GROUPS, THEME_PRESETS,
};
use super::preview::{
    default_activities, default_devices, render_remote_bezel, PreviewItem, PreviewScreen,
};
use crate::text_field::TextField;
use crate::theme;
use gpui::{div, prelude::*, px, AnyElement, Context, Div, Entity, Rgba, SharedString, Window};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StudioTab {
    #[default]
    Presets,
    Colors,
    Layout,
    Export,
}

impl StudioTab {
    const ALL: &[Self] = &[Self::Presets, Self::Colors, Self::Layout, Self::Export];

    fn label(self) -> &'static str {
        match self {
            Self::Presets => "Presets",
            Self::Colors => "Colors",
            Self::Layout => "Layout",
            Self::Export => "Export & Install",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ApplySlot {
    #[default]
    Now,
    Day,
    Night,
}

impl ApplySlot {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Now => "now",
            Self::Day => "day",
            Self::Night => "night",
        }
    }
}

/// Curated 12-swatch quick picker strip inside the expanded inline color editor.
const QUICK_SWATCHES: &[&str] = &[
    "#080D1D", "#0E1116", "#101D37", "#171B22", "#5AA9FF", "#54FFB8",
    "#66DEFF", "#9893FF", "#FFBDA6", "#FFC857", "#3DDC84", "#FF5A5A",
];

pub type InstallCallback = Arc<dyn Fn(String, String, Vec<u8>, bool, String) -> Result<String, String> + Send + Sync>;
pub type BackCallback = Box<dyn Fn(&mut Window, &mut Context<ThemeStudioView>)>;

pub struct ThemeStudioView {
    pub doc: ThemeDocument,
    pub tab: StudioTab,
    pub screen: PreviewScreen,
    pub simulate_565: bool,
    pub active_preset: String,
    pub expanded_role: Option<String>,
    pub apply_slot: ApplySlot,
    pub installing: bool,
    pub status_banner: Option<(bool, String)>,
    pub remote_slot: u8,
    pub activities: Vec<PreviewItem>,
    pub devices: Vec<PreviewItem>,
    pub name_field: Entity<TextField>,
    pub id_field: Entity<TextField>,
    pub version_field: Entity<TextField>,
    pub author_field: Entity<TextField>,
    pub description_field: Entity<TextField>,
    pub hex_field: Entity<TextField>,
    on_back: Option<BackCallback>,
    on_install: Option<InstallCallback>,
}

impl ThemeStudioView {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        remote_slot: u8,
        activities: Vec<PreviewItem>,
        devices: Vec<PreviewItem>,
        on_back: Option<BackCallback>,
        on_install: Option<InstallCallback>,
    ) -> Self {
        let doc = ThemeDocument::default();
        let name_field = cx.new(|cx| {
            let mut f = TextField::new("Theme name", "Aurora Studio", cx);
            f.set_text(&doc.label, cx);
            f
        });
        let id_field = cx.new(|cx| {
            let mut f = TextField::new("Package ID", "aurora-studio", cx);
            f.set_text("aurora-studio", cx);
            f
        });
        let version_field = cx.new(|cx| {
            let mut f = TextField::new("Version", "1.0.0", cx);
            f.set_text("1.0.0", cx);
            f
        });
        let author_field = cx.new(|cx| TextField::new("Author", "Your name", cx));
        let description_field =
            cx.new(|cx| TextField::new("Description", "Short description for the catalog", cx));
        let hex_field = cx.new(|cx| {
            let mut f = TextField::new("Hex", "#54FFB8", cx);
            f.set_text("#54FFB8", cx);
            f
        });

        let _ = window;
        Self {
            doc,
            tab: StudioTab::Presets,
            screen: PreviewScreen::Home,
            simulate_565: false,
            active_preset: "aurora".to_owned(),
            expanded_role: None,
            apply_slot: ApplySlot::Now,
            installing: false,
            status_banner: None,
            remote_slot: remote_slot.max(1),
            activities: if activities.is_empty() {
                default_activities()
            } else {
                activities
            },
            devices: if devices.is_empty() {
                default_devices()
            } else {
                devices
            },
            name_field,
            id_field,
            version_field,
            author_field,
            description_field,
            hex_field,
            on_back,
            on_install,
        }
    }

    pub fn set_demo_state(&mut self, state: &str, cx: &mut Context<Self>) {
        match state {
            "colors" => {
                self.tab = StudioTab::Colors;
                self.expanded_role = Some("card_sel".to_owned());
                let cur = self.doc.color("card_sel").to_owned();
                self.hex_field.update(cx, |f, cx| f.set_text(&cur, cx));
            }
            "layout" => {
                self.tab = StudioTab::Layout;
                self.doc.layout = HomeLayout::Grid;
                self.doc.grid_style = GridStyle::Textured;
                self.doc.grid_uppercase = true;
                self.doc.grid_art_outline = true;
                self.doc.navigation = NavigationMode::Footer;
                self.doc.footer_opacity = 90;
                self.screen = PreviewScreen::Home;
            }
            "export" => {
                self.tab = StudioTab::Export;
                self.doc.layout = HomeLayout::Grid;
                self.doc.grid_style = GridStyle::Textured;
                self.doc.navigation = NavigationMode::Footer;
                self.status_banner = Some((
                    true,
                    "Package validated · Ready to install directly to Remote slot 1.".to_owned(),
                ));
            }
            _ => {
                self.tab = StudioTab::Presets;
            }
        }
        cx.notify();
    }

    fn sync_metadata(&mut self, cx: &mut Context<Self>) {
        let label = self.name_field.read(cx).text().trim().to_owned();
        if !label.is_empty() {
            self.doc.label = label;
        }
    }

    fn role_hex(&self, role: &str) -> String {
        if role == "line_art" {
            self.doc.line_art.clone()
        } else {
            self.doc.color(role).to_owned()
        }
    }

    fn nudge_channel(&mut self, role: &str, ch: usize, delta: i16, cx: &mut Context<Self>) {
        let current = self.role_hex(role);
        let Some(mut rgb) = parse_hex(&current) else {
            return;
        };
        rgb[ch] = (i16::from(rgb[ch]) + delta).clamp(0, 255) as u8;
        let next = to_hex(rgb[0], rgb[1], rgb[2]);
        self.doc.set_color(role, &next);
        self.active_preset.clear();
        self.hex_field.update(cx, |f, cx| f.set_text(&next, cx));
        cx.notify();
    }

    fn apply_role_hex(&mut self, role: &str, hex: &str, cx: &mut Context<Self>) {
        self.doc.set_color(role, hex);
        self.active_preset.clear();
        let upper = hex.to_ascii_uppercase();
        self.hex_field.update(cx, |f, cx| f.set_text(&upper, cx));
        cx.notify();
    }

    fn build_archive_bytes(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Result<(String, String, String, Vec<u8>), String> {
        self.sync_metadata(cx);
        let raw_id = self.id_field.read(cx).text();
        let id = sanitize_plugin_id(raw_id);
        let version = self.version_field.read(cx).text().trim().to_owned();
        let author = self.author_field.read(cx).text().trim().to_owned();
        let description = self.description_field.read(cx).text().trim().to_owned();
        let theme_json = build_theme_json(&self.doc);
        let files = vec![ThemeFile {
            path: "theme.json".to_owned(),
            data: theme_json.into_bytes(),
        }];
        let bytes = build_hub_tar_gz(PackageOptions {
            id: &id,
            name: &self.doc.label,
            version: &version,
            description: &description,
            author: &author,
            files: &files,
        })?;
        Ok((id, self.doc.label.clone(), version, bytes))
    }

    fn export_archive(&mut self, cx: &mut Context<Self>) {
        match self.build_archive_bytes(cx) {
            Ok((id, _label, version, bytes)) => {
                let kb = (bytes.len() as f64) / 1024.0;
                let dir = default_export_dir();
                let path = archive_export_path(&dir, &id, &version);
                match std::fs::write(&path, &bytes) {
                    Ok(()) => {
                        self.status_banner = Some((
                            true,
                            format!("Saved {} ({kb:.1} KB) — manifest.json verified at entry 0.", path.display()),
                        ));
                    }
                    Err(err) => {
                        self.status_banner = Some((
                            false,
                            format!("Could not save {}: {err}", path.display()),
                        ));
                    }
                }
            }
            Err(err) => {
                self.status_banner = Some((false, err));
            }
        }
        cx.notify();
    }

    fn install_theme(&mut self, apply_after: bool, cx: &mut Context<Self>) {
        if self.installing {
            return;
        }
        match self.build_archive_bytes(cx) {
            Ok((id, label, version, bytes)) => {
                let kb = (bytes.len() as f64) / 1024.0;
                if let Some(cb) = self.on_install.clone() {
                    let which = self.apply_slot.as_str().to_owned();
                    self.installing = true;
                    self.status_banner = Some((
                        true,
                        format!("Installing \"{label}\" on slot {}…", self.remote_slot),
                    ));
                    cx.notify();
                    cx.spawn(async move |weak, cx| {
                        let result = cx
                            .background_executor()
                            .spawn(async move { cb(id, label, bytes, apply_after, which) })
                            .await;
                        let _ = weak.update(cx, |this, cx| {
                            this.installing = false;
                            match result {
                                Ok(msg) => this.status_banner = Some((true, msg)),
                                Err(err) => this.status_banner = Some((false, err)),
                            }
                            cx.notify();
                        });
                    })
                    .detach();
                    return;
                }
                self.status_banner = Some((
                    true,
                    format!(
                        "Built {id}-{version}.tar.gz ({kb:.1} KB) — manifest.json verified at entry 0."
                    ),
                ));
            }
            Err(err) => {
                self.status_banner = Some((false, err));
            }
        }
        cx.notify();
    }

    fn pill_badge(label: impl Into<SharedString>, bg: Rgba, fg: Rgba, border: Rgba) -> Div {
        div()
            .px(px(8.0))
            .py(px(2.5))
            .rounded_full()
            .bg(bg)
            .border_1()
            .border_color(border)
            .text_size(px(11.0))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(fg)
            .child(label.into())
    }

    fn action_btn(
        id: impl Into<gpui::ElementId>,
        label: impl Into<SharedString>,
        primary: bool,
    ) -> gpui::Stateful<Div> {
        let (bg, fg, border) = if primary {
            (theme::primary(), theme::on_primary(), theme::primary())
        } else {
            (theme::key(), theme::text(), theme::divider())
        };
        div()
            .id(id)
            .cursor_pointer()
            .px(px(14.0))
            .py(px(7.0))
            .rounded(px(8.0))
            .bg(bg)
            .border_1()
            .border_color(border)
            .text_size(px(12.5))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(fg)
            .hover(|s| {
                s.bg(if primary {
                    theme::mix(theme::primary(), gpui::rgb(0xffffff), 0.1)
                } else {
                    theme::key_raised()
                })
            })
            .child(label.into())
    }

    fn section_title(label: &'static str) -> Div {
        div()
            .text_size(px(11.0))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(theme::primary())
            .child(label.to_uppercase())
    }

    fn toggle_row(
        id: impl Into<gpui::ElementId>,
        label: impl Into<SharedString>,
        hint: Option<&'static str>,
        on: bool,
    ) -> gpui::Stateful<Div> {
        let mut text_col = div().flex_1().min_w_0().flex().flex_col().gap(px(1.0)).child(
            div()
                .text_size(px(13.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme::text())
                .child(label.into()),
        );
        if let Some(h) = hint {
            text_col = text_col.child(
                div()
                    .text_size(px(11.0))
                    .text_color(theme::text_variant())
                    .child(h),
            );
        }
        div()
            .id(id)
            .cursor_pointer()
            .px(px(12.0))
            .py(px(9.0))
            .rounded(px(10.0))
            .bg(theme::card())
            .border_1()
            .border_color(theme::divider())
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .hover(|s| s.bg(theme::mix(theme::card(), theme::key_raised(), 0.35)))
            .child(text_col)
            .child(
                div()
                    .w(px(38.0))
                    .h(px(22.0))
                    .rounded_full()
                    .p(px(2.0))
                    .bg(if on { theme::primary() } else { theme::key_raised() })
                    .flex()
                    .items_center()
                    .when(on, |d| d.justify_end())
                    .child(
                        div()
                            .w(px(18.0))
                            .h(px(18.0))
                            .rounded_full()
                            .bg(if on {
                                theme::on_primary()
                            } else {
                                theme::text_variant()
                            }),
                    ),
            )
    }

    fn render_top_bar(&self, cx: &mut Context<Self>) -> Div {
        let ratio = contrast(self.doc.color("text"), self.doc.color("card"));
        let grade = contrast_grade(ratio);
        let version = self.version_field.read(cx).text();

        let mut left = div().flex().items_center().gap(px(12.0));
        if self.on_back.is_some() {
            left = left.child(
                Self::action_btn("ts-back", "‹ Back", false).on_click(cx.listener(
                    |this, _: &gpui::ClickEvent, window, cx| {
                        if let Some(cb) = this.on_back.take() {
                            cb(window, cx);
                            this.on_back = Some(cb);
                        }
                    },
                )),
            );
        }
        left = left
            .child(
                div()
                    .text_size(px(17.0))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(theme::text())
                    .child("Theme Studio"),
            )
            .child(Self::pill_badge(
                format!("{} · v{}", self.doc.label, version),
                theme::key(),
                theme::text_variant(),
                theme::divider(),
            ))
            .child(Self::pill_badge(
                format!("Contrast {grade}"),
                theme::alpha(theme::live(), 0.14),
                theme::live(),
                theme::alpha(theme::live(), 0.35),
            ));

        div()
            .flex_none()
            .h(px(58.0))
            .px(px(20.0))
            .bg(theme::bar())
            .border_b_1()
            .border_color(theme::divider())
            .flex()
            .items_center()
            .justify_between()
            .child(left)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(Self::action_btn("ts-top-export", "Build .tar.gz", false).on_click(
                        cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                            this.export_archive(cx);
                        }),
                    ))
                    .child(
                        Self::action_btn(
                            "ts-top-install",
                            if self.installing {
                                "Installing…"
                            } else {
                                "Install & Apply"
                            },
                            true,
                        )
                        .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                            this.install_theme(true, cx);
                        })),
                    ),
            )
    }

    fn render_showcase_col(&self, cx: &mut Context<Self>) -> Div {
        let primary_c = contrast(self.doc.color("text"), self.doc.color("card"));
        let muted_c = contrast(self.doc.color("text_muted"), self.doc.color("card"));
        let accent_c = contrast(self.doc.color("on_accent"), self.doc.color("accent"));

        let contrast_row = |label: &'static str, ratio: f64| {
            let grade = contrast_grade(ratio);
            let good = ratio >= 4.5;
            let tone = if good { theme::live() } else { theme::warning() };
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(theme::text_variant())
                        .child(label),
                )
                .child(Self::pill_badge(
                    format!("{ratio:.1}:1 · {grade}"),
                    theme::alpha(tone, 0.14),
                    tone,
                    theme::alpha(tone, 0.35),
                ))
        };

        div()
            .flex_none()
            .w(px(332.0))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(14.0))
            // Sculpted bezel
            .child(render_remote_bezel(
                &self.doc,
                self.screen,
                self.simulate_565,
                &self.activities,
                &self.devices,
            ))
            // 5-screen segmented switcher
            .child(
                div()
                    .w_full()
                    .p(px(3.0))
                    .rounded(px(10.0))
                    .bg(theme::key())
                    .border_1()
                    .border_color(theme::divider())
                    .flex()
                    .gap(px(2.0))
                    .children(PreviewScreen::ALL.iter().copied().map(|scr| {
                        let active = self.screen == scr;
                        div()
                            .id(SharedString::from(format!("scr-{}", scr.label())))
                            .flex_1()
                            .cursor_pointer()
                            .py(px(5.0))
                            .rounded(px(7.0))
                            .bg(if active { theme::primary() } else { gpui::rgba(0) })
                            .text_center()
                            .text_size(px(11.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(if active {
                                theme::on_primary()
                            } else {
                                theme::text_variant()
                            })
                            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                                this.screen = scr;
                                cx.notify();
                            }))
                            .child(scr.label())
                    })),
            )
            // RGB565 simulation toggle
            .child(
                div().w_full().child(
                    Self::toggle_row(
                        "ts-sim-565",
                        "Simulate RGB565",
                        Some("Round colors to remote hardware depth"),
                        self.simulate_565,
                    )
                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                        this.simulate_565 = !this.simulate_565;
                        cx.notify();
                    })),
                ),
            )
            // WCAG Contrast HUD card
            .child(
                div()
                    .w_full()
                    .p(px(12.0))
                    .rounded(px(12.0))
                    .bg(theme::card())
                    .border_1()
                    .border_color(theme::divider())
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(Self::section_title("WCAG Contrast"))
                    .child(contrast_row("Text / card", primary_c))
                    .child(contrast_row("Muted / card", muted_c))
                    .child(contrast_row("On accent", accent_c)),
            )
    }

    fn render_presets_tab(&self, cx: &mut Context<Self>) -> Div {
        let mut grid = div().flex().flex_col().gap(px(10.0));
        for chunk in THEME_PRESETS.chunks(3) {
            let mut row = div().flex().gap(px(10.0));
            for preset in chunk {
                let active = self.active_preset == preset.id;
                let pal = (preset.palette)();
                let swatch_keys = ["bg", "card", "card_sel", "accent", "success"];
                let preset_id = preset.id;
                row = row.child(
                    div()
                        .id(SharedString::from(format!("preset-{preset_id}")))
                        .flex_1()
                        .min_w_0()
                        .cursor_pointer()
                        .p(px(14.0))
                        .rounded(px(12.0))
                        .bg(if active {
                            theme::mix(theme::card(), theme::primary(), 0.08)
                        } else {
                            theme::card()
                        })
                        .border_1()
                        .border_color(if active {
                            theme::primary()
                        } else {
                            theme::divider()
                        })
                        .hover(|s| s.border_color(theme::primary()))
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                            if let Some(p) = THEME_PRESETS.iter().find(|x| x.id == preset_id) {
                                this.doc.apply_preset(p);
                                this.active_preset = preset_id.to_owned();
                                cx.notify();
                            }
                        }))
                        .child(
                            div().flex().items_center().justify_between().child(
                                div().flex().gap(px(5.0)).children(swatch_keys.into_iter().map(
                                    |k| {
                                        let hex = pal.get(k).map(String::as_str).unwrap_or("#000000");
                                        div()
                                            .w(px(16.0))
                                            .h(px(16.0))
                                            .rounded_full()
                                            .bg(hex_to_rgba(hex))
                                            .border_1()
                                            .border_color(theme::alpha(gpui::rgb(0xffffff), 0.16))
                                    },
                                )),
                            ),
                        )
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme::text())
                                .child(preset.label),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(theme::text_variant())
                                .child(preset.description),
                        ),
                );
            }
            grid = grid.child(row);
        }

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(Self::section_title("Starting Presets"))
            .child(grid)
            .child(Self::section_title("Theme Package"))
            .child({
                let field_wrap = |lbl: &'static str, field: Entity<TextField>| {
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .child(
                            div()
                                .text_size(px(10.5))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme::text_variant())
                                .child(lbl),
                        )
                        .child(field)
                };
                div()
                    .p(px(16.0))
                    .rounded(px(12.0))
                    .bg(theme::card())
                    .border_1()
                    .border_color(theme::divider())
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .gap(px(12.0))
                            .child(field_wrap("THEME NAME", self.name_field.clone()))
                            .child(field_wrap("PACKAGE ID", self.id_field.clone())),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(12.0))
                            .child(field_wrap("VERSION", self.version_field.clone()))
                            .child(field_wrap("AUTHOR", self.author_field.clone())),
                    )
                    .child(field_wrap("DESCRIPTION", self.description_field.clone()))
            })
    }

    fn render_inline_picker(&self, role: &'static str, cx: &mut Context<Self>) -> Div {
        let current = self.role_hex(role);
        let q565 = quantize_565(&current);
        let [r, g, b] = parse_hex(&current).unwrap_or([0, 0, 0]);

        let channel_row = |ch_idx: usize, name: &'static str, val: u8, fill: Rgba| {
            let pct = f32::from(val) / 255.0;
            let step = |id_suffix: &'static str, delta: i16, txt: &'static str| {
                div()
                    .id(SharedString::from(format!("nudge-{role}-{name}-{id_suffix}")))
                    .cursor_pointer()
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(5.0))
                    .bg(theme::key_raised())
                    .text_size(px(10.5))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme::text())
                    .hover(|s| s.bg(theme::primary()).text_color(theme::on_primary()))
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                        this.nudge_channel(role, ch_idx, delta, cx);
                    }))
                    .child(txt)
            };
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .w(px(16.0))
                        .text_size(px(11.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme::text_variant())
                        .child(name),
                )
                .child(step("m16", -16, "−16"))
                .child(step("m4", -4, "−4"))
                .child(
                    div()
                        .flex_1()
                        .h(px(8.0))
                        .rounded_full()
                        .bg(theme::canvas())
                        .overflow_hidden()
                        .child(div().w(gpui::relative(pct)).h_full().rounded_full().bg(fill)),
                )
                .child(step("p4", 4, "+4"))
                .child(step("p16", 16, "+16"))
                .child(
                    div()
                        .w(px(28.0))
                        .text_right()
                        .text_size(px(11.0))
                        .text_color(theme::text())
                        .child(format!("{val}")),
                )
        };

        div()
            .p(px(12.0))
            .bg(theme::mix(theme::canvas(), theme::key(), 0.55))
            .border_t_1()
            .border_color(theme::divider())
            .flex()
            .flex_col()
            .gap(px(10.0))
            // Curated quick swatch ribbon
            .child(
                div().flex().flex_wrap().gap(px(6.0)).children(
                    QUICK_SWATCHES.iter().copied().map(|sw| {
                        let sel = current.eq_ignore_ascii_case(sw);
                        div()
                            .id(SharedString::from(format!("sw-{role}-{sw}")))
                            .cursor_pointer()
                            .w(px(24.0))
                            .h(px(24.0))
                            .rounded(px(6.0))
                            .bg(hex_to_rgba(sw))
                            .border_2()
                            .border_color(if sel {
                                gpui::rgb(0xffffff)
                            } else {
                                theme::alpha(gpui::rgb(0xffffff), 0.14)
                            })
                            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                                this.apply_role_hex(role, sw, cx);
                            }))
                    }),
                ),
            )
            // Precision RGB sliders
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(channel_row(0, "R", r, gpui::rgb(0xff5a5a)))
                    .child(channel_row(1, "G", g, gpui::rgb(0x3ddc84)))
                    .child(channel_row(2, "B", b, gpui::rgb(0x5aa9ff))),
            )
            // Hex + RGB565 side-by-side comparison
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(px(10.0))
                    .child(div().w(px(140.0)).child(self.hex_field.clone()))
                    .child(Self::action_btn("ts-apply-hex", "Apply Hex", false).on_click(
                        cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                            let val = this.hex_field.read(cx).text().to_owned();
                            if parse_hex(&val).is_some() {
                                this.apply_role_hex(role, &val, cx);
                            }
                        }),
                    ))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(8.0))
                            .child(Self::pill_badge(
                                format!("24-bit {current}"),
                                hex_to_rgba(&current),
                                if contrast("#FFFFFF", &current) >= 4.5 {
                                    gpui::rgb(0xffffff)
                                } else {
                                    gpui::rgb(0x0b0f17)
                                },
                                theme::divider(),
                            ))
                            .child(Self::pill_badge(
                                format!("565 {q565}"),
                                hex_to_rgba(&q565),
                                if contrast("#FFFFFF", &q565) >= 4.5 {
                                    gpui::rgb(0xffffff)
                                } else {
                                    gpui::rgb(0x0b0f17)
                                },
                                theme::divider(),
                            )),
                    ),
            )
    }

    fn render_colors_tab(&self, cx: &mut Context<Self>) -> Div {
        let mut out = div().flex().flex_col().gap(px(14.0));
        for group in PALETTE_GROUPS {
            let mut card = div()
                .rounded(px(12.0))
                .bg(theme::card())
                .border_1()
                .border_color(theme::divider())
                .overflow_hidden()
                .flex()
                .flex_col();
            for (idx, role) in group.roles.iter().enumerate() {
                let hex = self.role_hex(role.key);
                let expanded = self.expanded_role.as_deref() == Some(role.key);
                let key = role.key;
                let row = div()
                    .id(SharedString::from(format!("role-row-{key}")))
                    .cursor_pointer()
                    .px(px(14.0))
                    .py(px(10.0))
                    .when(idx > 0, |d| d.border_t_1().border_color(theme::divider()))
                    .bg(if expanded {
                        theme::mix(theme::card(), theme::primary(), 0.06)
                    } else {
                        theme::card()
                    })
                    .hover(|s| s.bg(theme::mix(theme::card(), theme::key_raised(), 0.4)))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                        if this.expanded_role.as_deref() == Some(key) {
                            this.expanded_role = None;
                        } else {
                            this.expanded_role = Some(key.to_owned());
                            let cur = this.role_hex(key);
                            this.hex_field.update(cx, |f, cx| f.set_text(&cur, cx));
                        }
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(theme::text())
                                    .child(role.label),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(theme::text_variant())
                                    .child(role.hint),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(6.0))
                                    .bg(theme::key())
                                    .text_size(px(11.5))
                                    .text_color(theme::text())
                                    .child(hex.clone()),
                            )
                            .child(
                                div()
                                    .w(px(28.0))
                                    .h(px(28.0))
                                    .rounded(px(7.0))
                                    .bg(hex_to_rgba(&hex))
                                    .border_1()
                                    .border_color(theme::alpha(gpui::rgb(0xffffff), 0.2)),
                            )
                            .child(
                                div()
                                    .w(px(14.0))
                                    .text_center()
                                    .text_size(px(11.0))
                                    .text_color(if expanded {
                                        theme::primary()
                                    } else {
                                        theme::text_variant()
                                    })
                                    .child(if expanded { "▾" } else { "▸" }),
                            ),
                    );
                card = card.child(row);
                if expanded {
                    card = card.child(self.render_inline_picker(key, cx));
                }
            }
            out = out.child(Self::section_title(group.title)).child(card);
        }

        // Line art role card
        let la_hex = self.doc.line_art.clone();
        let la_exp = self.expanded_role.as_deref() == Some("line_art");
        let mut la_card = div()
            .rounded(px(12.0))
            .bg(theme::card())
            .border_1()
            .border_color(theme::divider())
            .overflow_hidden()
            .child(
                div()
                    .id("role-row-line_art")
                    .cursor_pointer()
                    .px(px(14.0))
                    .py(px(10.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                        this.expanded_role = if this.expanded_role.as_deref() == Some("line_art") {
                            None
                        } else {
                            let cur = this.doc.line_art.clone();
                            this.hex_field.update(cx, |f, cx| f.set_text(&cur, cx));
                            Some("line_art".to_owned())
                        };
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(theme::text())
                                    .child("Line art"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(theme::text_variant())
                                    .child("Vector icon stroke color on remote screens"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(Self::pill_badge(
                                la_hex.clone(),
                                theme::key(),
                                theme::text(),
                                theme::divider(),
                            ))
                            .child(
                                div()
                                    .w(px(28.0))
                                    .h(px(28.0))
                                    .rounded(px(7.0))
                                    .bg(hex_to_rgba(&la_hex))
                                    .border_1()
                                    .border_color(theme::alpha(gpui::rgb(0xffffff), 0.2)),
                            ),
                    ),
            );
        if la_exp {
            la_card = la_card.child(self.render_inline_picker("line_art", cx));
        }
        out.child(Self::section_title("Line Art")).child(la_card)
    }

    fn seg_group<T: Copy + PartialEq + 'static>(
        &self,
        group_id: &'static str,
        title: &'static str,
        options: &'static [(T, &'static str)],
        selected: T,
        apply: impl Fn(&mut Self, T) + 'static,
        cx: &mut Context<Self>,
    ) -> Div {
        let apply = Arc::new(apply);
        div()
            .flex_1()
            .p(px(12.0))
            .rounded(px(12.0))
            .bg(theme::card())
            .border_1()
            .border_color(theme::divider())
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .text_size(px(12.5))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme::text())
                    .child(title),
            )
            .child(
                div()
                    .p(px(3.0))
                    .rounded(px(8.0))
                    .bg(theme::key())
                    .flex()
                    .gap(px(2.0))
                    .children(options.iter().copied().map(|(val, lbl)| {
                        let active = val == selected;
                        let apply = Arc::clone(&apply);
                        div()
                            .id(SharedString::from(format!("seg-{group_id}-{lbl}")))
                            .flex_1()
                            .cursor_pointer()
                            .py(px(5.0))
                            .rounded(px(6.0))
                            .bg(if active { theme::primary() } else { gpui::rgba(0) })
                            .text_center()
                            .text_size(px(11.5))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(if active {
                                theme::on_primary()
                            } else {
                                theme::text_variant()
                            })
                            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                                apply(this, val);
                                cx.notify();
                            }))
                            .child(lbl)
                    })),
            )
    }

    fn render_layout_tab(&self, cx: &mut Context<Self>) -> Div {
        let fo_pct = f32::from(self.doc.footer_opacity) / 100.0;
        let oy_pct = f32::from(self.doc.grid_icon_offset_y) / f32::from(LIMITS_OFFSET_MAX);

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(Self::section_title("Layout & Navigation"))
            .child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .child(self.seg_group(
                        "layout",
                        "Home layout",
                        &[
                            (HomeLayout::List, "List"),
                            (HomeLayout::Grid, "Grid"),
                            (HomeLayout::Carousel, "Carousel"),
                        ],
                        self.doc.layout,
                        |this, v| this.doc.layout = v,
                        cx,
                    ))
                    .child(self.seg_group(
                        "nav",
                        "Navigation chrome",
                        &[
                            (NavigationMode::Default, "Header bar"),
                            (NavigationMode::Footer, "Footer bar"),
                        ],
                        self.doc.navigation,
                        |this, v| this.doc.navigation = v,
                        cx,
                    )),
            )
            .child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .child(self.seg_group(
                        "rows",
                        "List rows",
                        &[(RowStyle::Default, "Cards"), (RowStyle::Flat, "Flat")],
                        self.doc.rows,
                        |this, v| this.doc.rows = v,
                        cx,
                    ))
                    .child(self.seg_group(
                        "keypad",
                        "Keypad style",
                        &[
                            (KeypadStyle::Default, "Digits"),
                            (KeypadStyle::Telephone, "Telephone (ABC)"),
                        ],
                        self.doc.keypad,
                        |this, v| {
                            this.doc.keypad = v;
                            this.screen = PreviewScreen::Numpad;
                        },
                        cx,
                    )),
            )
            // Footer opacity stepper
            .child(
                div()
                    .p(px(12.0))
                    .rounded(px(12.0))
                    .bg(theme::card())
                    .border_1()
                    .border_color(theme::divider())
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .w(px(150.0))
                            .text_size(px(12.5))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(theme::text())
                            .child(format!("Footer opacity: {}%", self.doc.footer_opacity)),
                    )
                    .child(Self::action_btn("fo-down", "−10", false).on_click(cx.listener(
                        |this, _: &gpui::ClickEvent, _, cx| {
                            this.doc.footer_opacity = this.doc.footer_opacity.saturating_sub(10);
                            cx.notify();
                        },
                    )))
                    .child(
                        div()
                            .flex_1()
                            .h(px(8.0))
                            .rounded_full()
                            .bg(theme::canvas())
                            .overflow_hidden()
                            .child(
                                div()
                                    .w(gpui::relative(fo_pct))
                                    .h_full()
                                    .rounded_full()
                                    .bg(theme::primary()),
                            ),
                    )
                    .child(Self::action_btn("fo-up", "+10", false).on_click(cx.listener(
                        |this, _: &gpui::ClickEvent, _, cx| {
                            this.doc.footer_opacity = (this.doc.footer_opacity + 10).min(100);
                            cx.notify();
                        },
                    ))),
            )
            .child(Self::section_title("Textured Grid"))
            .child(self.seg_group(
                "grid",
                "Grid style",
                &[
                    (GridStyle::Default, "Standard"),
                    (GridStyle::Textured, "Textured tiles"),
                ],
                self.doc.grid_style,
                |this, v| {
                    this.doc.grid_style = v;
                    this.doc.layout = HomeLayout::Grid;
                    this.screen = PreviewScreen::Home;
                },
                cx,
            ))
            .child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .child(
                        div().flex_1().child(
                            Self::toggle_row(
                                "ts-grid-upper",
                                "Uppercase tile labels",
                                Some("Applies in Grid view"),
                                self.doc.grid_uppercase,
                            )
                            .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                                this.doc.grid_uppercase = !this.doc.grid_uppercase;
                                cx.notify();
                            })),
                        ),
                    )
                    .child(
                        div().flex_1().child(
                            Self::toggle_row(
                                "ts-grid-outline",
                                "Outline icon art",
                                Some("Frame glyph over textured art"),
                                self.doc.grid_art_outline,
                            )
                            .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                                this.doc.grid_art_outline = !this.doc.grid_art_outline;
                                cx.notify();
                            })),
                        ),
                    ),
            )
            .child(
                div()
                    .p(px(12.0))
                    .rounded(px(12.0))
                    .bg(theme::card())
                    .border_1()
                    .border_color(theme::divider())
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .w(px(150.0))
                            .text_size(px(12.5))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(theme::text())
                            .child(format!("Icon offset Y: {} px", self.doc.grid_icon_offset_y)),
                    )
                    .child(Self::action_btn("oy-down", "−1", false).on_click(cx.listener(
                        |this, _: &gpui::ClickEvent, _, cx| {
                            this.doc.grid_icon_offset_y =
                                this.doc.grid_icon_offset_y.saturating_sub(1);
                            cx.notify();
                        },
                    )))
                    .child(
                        div()
                            .flex_1()
                            .h(px(8.0))
                            .rounded_full()
                            .bg(theme::canvas())
                            .overflow_hidden()
                            .child(
                                div()
                                    .w(gpui::relative(oy_pct))
                                    .h_full()
                                    .rounded_full()
                                    .bg(theme::primary()),
                            ),
                    )
                    .child(Self::action_btn("oy-up", "+1", false).on_click(cx.listener(
                        |this, _: &gpui::ClickEvent, _, cx| {
                            this.doc.grid_icon_offset_y =
                                (this.doc.grid_icon_offset_y + 1).min(LIMITS_OFFSET_MAX);
                            cx.notify();
                        },
                    ))),
            )
            .child(Self::section_title("Large Text Per View"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .children(LARGE_TEXT_VIEWS.iter().copied().map(|(id, label)| {
                        Self::toggle_row(
                            SharedString::from(format!("lt-{id}")),
                            label,
                            None,
                            self.doc.has_large_text(id),
                        )
                        .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                            this.doc.toggle_large_text(id);
                            cx.notify();
                        }))
                    })),
            )
    }

    fn render_export_tab(&self, cx: &mut Context<Self>) -> Div {
        let id = sanitize_plugin_id(self.id_field.read(cx).text());
        let version = self.version_field.read(cx).text();
        let json = build_theme_json(&self.doc);
        let json_bytes = json.len();
        let files = [ThemeFile {
            path: "theme.json".to_owned(),
            data: json.as_bytes().to_vec(),
        }];
        let theme_report = validate(&self.doc, &id, false);
        let mut pkg_errors = validate_plugin_package(&id, &self.doc.label, version, &files);
        for p in theme_report.problems {
            if !pkg_errors.contains(&p) {
                pkg_errors.push(p);
            }
        }
        let budget_pct = (json_bytes as f32 / MAX_UNPACKED_BYTES as f32).clamp(0.01, 1.0);

        let mut col = div().flex().flex_col().gap(px(14.0));

        if let Some((ok, ref msg)) = self.status_banner {
            let tone = if ok { theme::live() } else { theme::error() };
            col = col.child(
                div()
                    .p(px(12.0))
                    .rounded(px(10.0))
                    .bg(theme::alpha(tone, 0.14))
                    .border_1()
                    .border_color(theme::alpha(tone, 0.4))
                    .text_size(px(12.5))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(tone)
                    .child(msg.clone()),
            );
        } else if pkg_errors.is_empty() {
            col = col.child(
                div()
                    .p(px(12.0))
                    .rounded(px(10.0))
                    .bg(theme::alpha(theme::live(), 0.12))
                    .border_1()
                    .border_color(theme::alpha(theme::live(), 0.35))
                    .text_size(px(12.5))
                    .text_color(theme::live())
                    .child("Schema valid · Ready to build .tar.gz and install to your remote."),
            );
        }

        for err in &pkg_errors {
            col = col.child(
                div()
                    .p(px(10.0))
                    .rounded(px(8.0))
                    .bg(theme::alpha(theme::error(), 0.12))
                    .border_1()
                    .border_color(theme::alpha(theme::error(), 0.35))
                    .text_size(px(12.0))
                    .text_color(theme::error())
                    .child(err.clone()),
            );
        }
        for warn in &theme_report.warnings {
            col = col.child(
                div()
                    .p(px(10.0))
                    .rounded(px(8.0))
                    .bg(theme::alpha(theme::warning(), 0.12))
                    .border_1()
                    .border_color(theme::alpha(theme::warning(), 0.35))
                    .text_size(px(12.0))
                    .text_color(theme::warning())
                    .child(warn.clone()),
            );
        }

        col.child(Self::section_title("Package Budget"))
            .child(
                div()
                    .p(px(14.0))
                    .rounded(px(12.0))
                    .bg(theme::card())
                    .border_1()
                    .border_color(theme::divider())
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .text_size(px(12.5))
                            .child(div().text_color(theme::text_variant()).child("Files"))
                            .child(
                                div()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(theme::text())
                                    .child(format!("2 / {MAX_FILES}")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .text_size(px(12.5))
                            .child(
                                div()
                                    .text_color(theme::text_variant())
                                    .child("Unpacked payload"),
                            )
                            .child(
                                div()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(theme::text())
                                    .child(format!(
                                        "{:.1} KB / 3,072 KB",
                                        json_bytes as f64 / 1024.0
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .h(px(7.0))
                            .rounded_full()
                            .bg(theme::canvas())
                            .overflow_hidden()
                            .child(
                                div()
                                    .w(gpui::relative(budget_pct))
                                    .h_full()
                                    .rounded_full()
                                    .bg(theme::live()),
                            ),
                    ),
            )
            .child(self.seg_group(
                "apply-slot",
                "Apply theme as",
                &[
                    (ApplySlot::Now, "Use now"),
                    (ApplySlot::Day, "Day"),
                    (ApplySlot::Night, "Night"),
                ],
                self.apply_slot,
                |this, v| this.apply_slot = v,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        Self::action_btn(
                            "ts-exp-install",
                            if self.installing {
                                "Installing…"
                            } else {
                                "Install & Apply on Remote"
                            },
                            true,
                        )
                        .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                            this.install_theme(true, cx);
                        })),
                    )
                    .child(
                        Self::action_btn(
                            "ts-exp-only",
                            if self.installing {
                                "Installing…"
                            } else {
                                "Install Only"
                            },
                            false,
                        )
                        .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                            this.install_theme(false, cx);
                        })),
                    )
                    .child(Self::action_btn("ts-exp-tar", "Build .tar.gz", false).on_click(
                        cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                            this.export_archive(cx);
                        }),
                    )),
            )
            .child(Self::section_title("Live theme.json"))
            .child(
                div()
                    .p(px(14.0))
                    .rounded(px(12.0))
                    .bg(theme::canvas())
                    .border_1()
                    .border_color(theme::divider())
                    .text_size(px(11.5))
                    .text_color(theme::text_variant())
                    .child(json),
            )
    }
}

impl Render for ThemeStudioView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body: AnyElement = match self.tab {
            StudioTab::Presets => self.render_presets_tab(cx).into_any_element(),
            StudioTab::Colors => self.render_colors_tab(cx).into_any_element(),
            StudioTab::Layout => self.render_layout_tab(cx).into_any_element(),
            StudioTab::Export => self.render_export_tab(cx).into_any_element(),
        };

        div()
            .size_full()
            .bg(theme::canvas())
            .text_color(theme::text())
            .flex()
            .flex_col()
            .child(self.render_top_bar(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap(px(24.0))
                    .p(px(20.0))
                    // Left showcase column
                    .child(self.render_showcase_col(cx))
                    // Right workbench inspector
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .gap(px(16.0))
                            // Segmented tab bar
                            .child(
                                div()
                                    .flex_none()
                                    .p(px(4.0))
                                    .rounded(px(12.0))
                                    .bg(theme::key())
                                    .border_1()
                                    .border_color(theme::divider())
                                    .flex()
                                    .gap(px(4.0))
                                    .children(StudioTab::ALL.iter().copied().map(|tab| {
                                        let active = self.tab == tab;
                                        div()
                                            .id(SharedString::from(format!("tab-{}", tab.label())))
                                            .flex_1()
                                            .cursor_pointer()
                                            .py(px(7.0))
                                            .rounded(px(8.0))
                                            .bg(if active {
                                                theme::card()
                                            } else {
                                                gpui::rgba(0)
                                            })
                                            .border_1()
                                            .border_color(if active {
                                                theme::divider()
                                            } else {
                                                gpui::rgba(0)
                                            })
                                            .text_center()
                                            .text_size(px(12.5))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(if active {
                                                theme::text()
                                            } else {
                                                theme::text_variant()
                                            })
                                            .on_click(cx.listener(
                                                move |this, _: &gpui::ClickEvent, _, cx| {
                                                    this.tab = tab;
                                                    cx.notify();
                                                },
                                            ))
                                            .child(tab.label())
                                    })),
                            )
                            // Scrollable tab panel
                            .child(
                                div()
                                    .id("ts-inspector-scroll")
                                    .flex_1()
                                    .min_h_0()
                                    .overflow_y_scroll()
                                    .pr(px(4.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(12.0))
                                    .child(body)
                                    .child(
                                        div()
                                            .pt(px(8.0))
                                            .pb(px(12.0))
                                            .text_size(px(11.0))
                                            .text_color(theme::text_variant())
                                            .child("Built on demrios-de/harmony-ng-theme-studio (MIT License, Discussion #970)"),
                                    ),
                            ),
                    ),
            )
    }
}

fn sanitize_version_for_filename(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if cleaned.is_empty() {
        "1.0.0".to_owned()
    } else {
        cleaned
    }
}

fn default_export_dir() -> std::path::PathBuf {
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let downloads = std::path::PathBuf::from(home).join("Downloads");
        if downloads.is_dir() {
            return downloads;
        }
    }
    std::env::temp_dir()
}

fn archive_export_path(dir: &std::path::Path, id: &str, version: &str) -> std::path::PathBuf {
    let safe_id = {
        let s = sanitize_plugin_id(id);
        if s.is_empty() {
            "theme".to_owned()
        } else {
            s
        }
    };
    let safe_ver = sanitize_version_for_filename(version);
    dir.join(format!("{safe_id}-{safe_ver}.tar.gz"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_export_archive_filename() {
        assert_eq!(sanitize_version_for_filename(" 1.2.3 "), "1.2.3");
        assert_eq!(sanitize_version_for_filename("../1.0/../../bad"), "..1.0....bad");
        assert_eq!(sanitize_version_for_filename("///"), "1.0.0");

        let dir = std::path::Path::new("/tmp/hng-out");
        let path = archive_export_path(dir, "My Theme!!", "2.0.1");
        assert_eq!(path, dir.join("my-theme-2.0.1.tar.gz"));
        assert_eq!(
            archive_export_path(dir, "!!!", "").file_name().and_then(|s| s.to_str()),
            Some("theme-1.0.0.tar.gz")
        );
    }
}
