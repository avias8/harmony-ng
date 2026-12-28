// Ported and adapted from demrios-de/harmony-ng-theme-studio (src/lib/theme.ts @ edc3469bd, MIT).
// See LICENSES/harmony-ng-theme-studio-MIT.txt and Discussion #970.
//
// Exact theme.json format as payload/source/remote/remote_theme.c (theme_load) reads it,
// matching Fork PR #93 byte-for-byte.

use super::color::{parse_hex, rgb565_to_hex};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

pub const DEFAULT_LINE_ART: &str = "#F5F5FA";

pub const LIMITS_GRID_ENTRIES: usize = 16;
pub const LIMITS_ID_CHARS: usize = 31;
pub const LIMITS_LABEL_BYTES: usize = 47;
pub const LIMITS_OFFSET_MAX: u8 = 12;

pub const TILE_SIZE: (u32, u32) = (112, 86);

pub const PALETTE_KEYS: [&str; 22] = [
    "bg",
    "card",
    "card_sel",
    "card_border",
    "divider",
    "outline",
    "text",
    "text_muted",
    "on_accent",
    "accent",
    "success",
    "danger",
    "danger_dim",
    "warning",
    "warning_bg",
    "info",
    "header",
    "status_bg",
    "icon_well",
    "icon_well_sel",
    "icon_well_border",
    "icon_outline",
];

pub struct PaletteRoleSpec {
    pub key: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
}

pub struct PaletteGroupSpec {
    pub id: &'static str,
    pub title: &'static str,
    pub roles: &'static [PaletteRoleSpec],
}

pub const PALETTE_GROUPS: &[PaletteGroupSpec] = &[
    PaletteGroupSpec {
        id: "surfaces",
        title: "Background & Cards",
        roles: &[
            PaletteRoleSpec {
                key: "bg",
                label: "Background",
                hint: "Screen fill when no wallpaper is set",
            },
            PaletteRoleSpec {
                key: "card",
                label: "Card",
                hint: "List card surface",
            },
            PaletteRoleSpec {
                key: "card_sel",
                label: "Card (selected)",
                hint: "Focused or active card surface",
            },
            PaletteRoleSpec {
                key: "card_border",
                label: "Card border",
                hint: "Border of cards and panels",
            },
            PaletteRoleSpec {
                key: "divider",
                label: "Divider",
                hint: "Subtle horizontal rules",
            },
            PaletteRoleSpec {
                key: "outline",
                label: "Outline",
                hint: "Idle card outline and progress frame",
            },
            PaletteRoleSpec {
                key: "header",
                label: "Header / footer",
                hint: "Overlay header and footer chrome",
            },
            PaletteRoleSpec {
                key: "status_bg",
                label: "Status bar",
                hint: "Status bar fill without stock toolbar art",
            },
        ],
    },
    PaletteGroupSpec {
        id: "text_accent",
        title: "Text & Accent",
        roles: &[
            PaletteRoleSpec {
                key: "text",
                label: "Text",
                hint: "Primary foreground text",
            },
            PaletteRoleSpec {
                key: "text_muted",
                label: "Text (muted)",
                hint: "Secondary labels and subtitles",
            },
            PaletteRoleSpec {
                key: "accent",
                label: "Accent",
                hint: "Selection rings and highlights",
            },
            PaletteRoleSpec {
                key: "on_accent",
                label: "On accent",
                hint: "Glyphs drawn on an accent badge",
            },
        ],
    },
    PaletteGroupSpec {
        id: "status",
        title: "Status",
        roles: &[
            PaletteRoleSpec {
                key: "success",
                label: "Success",
                hint: "Active indicators and positive state",
            },
            PaletteRoleSpec {
                key: "warning",
                label: "Warning",
                hint: "Caution text and icons",
            },
            PaletteRoleSpec {
                key: "warning_bg",
                label: "Warning background",
                hint: "Card awaiting confirmation",
            },
            PaletteRoleSpec {
                key: "danger",
                label: "Danger",
                hint: "Errors and destructive actions",
            },
            PaletteRoleSpec {
                key: "danger_dim",
                label: "Danger (dim)",
                hint: "Idle outline of a destructive button",
            },
            PaletteRoleSpec {
                key: "info",
                label: "Info",
                hint: "Informational accents",
            },
        ],
    },
    PaletteGroupSpec {
        id: "icons",
        title: "Icon Wells",
        roles: &[
            PaletteRoleSpec {
                key: "icon_well",
                label: "Icon well",
                hint: "Square behind a list icon",
            },
            PaletteRoleSpec {
                key: "icon_well_sel",
                label: "Icon well (selected)",
                hint: "Selected icon well fill",
            },
            PaletteRoleSpec {
                key: "icon_well_border",
                label: "Icon well border",
                hint: "Icon well outline",
            },
            PaletteRoleSpec {
                key: "icon_outline",
                label: "Icon placeholder",
                hint: "Placeholder when an icon is missing",
            },
        ],
    },
];

pub const LARGE_TEXT_VIEWS: &[(&str, &str)] = &[
    ("activities", "Home (activities)"),
    ("activity", "Active activity"),
    ("devices", "Devices list"),
    ("device", "Device controls"),
    ("settings", "Settings"),
];

pub fn classic_palette() -> BTreeMap<String, String> {
    let raw: [(&str, u16); 22] = [
        ("bg", 0x0000),
        ("card", 0x10a2),
        ("card_sel", 0x1945),
        ("card_border", 0x2965),
        ("divider", 0x2965),
        ("outline", 0x2945),
        ("text", 0xffff),
        ("text_muted", 0xd6da),
        ("on_accent", 0x0000),
        ("accent", 0x067a),
        ("success", 0x27e8),
        ("danger", 0xfa08),
        ("danger_dim", 0x8000),
        ("warning", 0xffe0),
        ("warning_bg", 0x2100),
        ("info", 0x2d7f),
        ("header", 0x0861),
        ("status_bg", 0x0841),
        ("icon_well", 0x18c3),
        ("icon_well_sel", 0x2125),
        ("icon_well_border", 0x31a6),
        ("icon_outline", 0x32a9),
    ];
    raw.into_iter()
        .map(|(k, v)| (k.to_owned(), rgb565_to_hex(v)))
        .collect()
}

pub fn dark_palette() -> BTreeMap<String, String> {
    [
        ("bg", "#0E1116"),
        ("card", "#171B22"),
        ("card_sel", "#1F2A36"),
        ("card_border", "#2A303A"),
        ("divider", "#2A303A"),
        ("outline", "#262C35"),
        ("text", "#F2F4F8"),
        ("text_muted", "#B4BCC8"),
        ("on_accent", "#0E1116"),
        ("accent", "#5AA9FF"),
        ("success", "#3DDC84"),
        ("danger", "#FF5A5A"),
        ("danger_dim", "#5A2328"),
        ("warning", "#FFC857"),
        ("warning_bg", "#3A2F12"),
        ("info", "#5AA9FF"),
        ("header", "#12161C"),
        ("status_bg", "#12161C"),
        ("icon_well", "#11151B"),
        ("icon_well_sel", "#1B2633"),
        ("icon_well_border", "#262C35"),
        ("icon_outline", "#3A424E"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect()
}

pub fn light_palette() -> BTreeMap<String, String> {
    [
        ("bg", "#EFF3F7"),
        ("card", "#FFFFFF"),
        ("card_sel", "#D3EAFE"),
        ("card_border", "#A4B9CC"),
        ("divider", "#C7D5E1"),
        ("outline", "#B6CADA"),
        ("text", "#0A2036"),
        ("text_muted", "#40566E"),
        ("on_accent", "#FFFFFF"),
        ("accent", "#00569C"),
        ("success", "#005E43"),
        ("danger", "#A81835"),
        ("danger_dim", "#FFD9E0"),
        ("warning", "#7E3B00"),
        ("warning_bg", "#FFF0CD"),
        ("info", "#0081CC"),
        ("header", "#E1EFF9"),
        ("status_bg", "#FFFFFF"),
        ("icon_well", "#EFF3F7"),
        ("icon_well_sel", "#D4EAFA"),
        ("icon_well_border", "#BBCEE0"),
        ("icon_outline", "#495E72"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect()
}

pub fn aurora_palette() -> BTreeMap<String, String> {
    let mut p = classic_palette();
    for (k, v) in [
        ("bg", "#080D1D"),
        ("card", "#101D37"),
        ("card_sel", "#08333E"),
        ("card_border", "#6E9C9C"),
        ("divider", "#253553"),
        ("outline", "#254551"),
        ("text_muted", "#C1CCE8"),
        ("on_accent", "#07231E"),
        ("accent", "#54FFB8"),
        ("info", "#9893FF"),
        ("header", "#102854"),
        ("status_bg", "#05563D"),
        ("icon_well_sel", "#105450"),
        ("success", "#71FFCE"),
        ("danger", "#FF7C77"),
    ] {
        p.insert(k.to_owned(), v.to_owned());
    }
    p
}

pub fn dusk_palette() -> BTreeMap<String, String> {
    let mut p = classic_palette();
    for (k, v) in [
        ("bg", "#100911"),
        ("card", "#25152A"),
        ("card_sel", "#4D263E"),
        ("card_border", "#A478A2"),
        ("divider", "#4A3041"),
        ("outline", "#50374F"),
        ("text_muted", "#DBC4DA"),
        ("on_accent", "#341321"),
        ("accent", "#FFBDA6"),
        ("info", "#FF8994"),
        ("header", "#3A264D"),
        ("status_bg", "#512960"),
        ("icon_well_sel", "#492D45"),
        ("success", "#86F4D2"),
        ("danger", "#FF757B"),
    ] {
        p.insert(k.to_owned(), v.to_owned());
    }
    p
}

pub fn tide_palette() -> BTreeMap<String, String> {
    let mut p = classic_palette();
    for (k, v) in [
        ("bg", "#031317"),
        ("card", "#0A1E31"),
        ("card_sel", "#0B344E"),
        ("card_border", "#668FAD"),
        ("divider", "#17444D"),
        ("outline", "#214B66"),
        ("text_muted", "#B7D2E4"),
        ("on_accent", "#062138"),
        ("accent", "#66DEFF"),
        ("info", "#19ECE1"),
        ("header", "#0A3254"),
        ("status_bg", "#0D437D"),
        ("icon_well_sel", "#143F5F"),
        ("success", "#5FF4C9"),
        ("danger", "#FF7675"),
    ] {
        p.insert(k.to_owned(), v.to_owned());
    }
    p
}

pub struct ThemePreset {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub palette: fn() -> BTreeMap<String, String>,
    pub line_art: &'static str,
}

pub const THEME_PRESETS: &[ThemePreset] = &[
    ThemePreset {
        id: "dark",
        label: "Dark",
        description: "Clean slate surfaces with soft blue focus",
        palette: dark_palette,
        line_art: DEFAULT_LINE_ART,
    },
    ThemePreset {
        id: "classic",
        label: "Classic",
        description: "Built-in Harmony-NG RGB565 dark palette",
        palette: classic_palette,
        line_art: DEFAULT_LINE_ART,
    },
    ThemePreset {
        id: "light",
        label: "Light",
        description: "Daylight cards, cobalt focus",
        palette: light_palette,
        line_art: "#124B72",
    },
    ThemePreset {
        id: "aurora",
        label: "Aurora",
        description: "Midnight navy with mint and violet",
        palette: aurora_palette,
        line_art: DEFAULT_LINE_ART,
    },
    ThemePreset {
        id: "dusk",
        label: "Dusk",
        description: "Deep plum cards with warm peach",
        palette: dusk_palette,
        line_art: DEFAULT_LINE_ART,
    },
    ThemePreset {
        id: "tide",
        label: "Tide",
        description: "Oceanic teal with bright cyan focus",
        palette: tide_palette,
        line_art: DEFAULT_LINE_ART,
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HomeLayout {
    #[default]
    List,
    Grid,
    Carousel,
}

impl HomeLayout {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::List => "list",
            Self::Grid => "grid",
            Self::Carousel => "carousel",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NavigationMode {
    #[default]
    Default,
    Footer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeypadStyle {
    #[default]
    Default,
    Telephone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RowStyle {
    #[default]
    Default,
    Flat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GridStyle {
    #[default]
    Default,
    Textured,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridLabel {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct ThemeDocument {
    pub label: String,
    pub palette: BTreeMap<String, String>,
    pub palette_extra: BTreeMap<String, String>,
    /// `None` writes all 22 roles (new theme); `Some(roles)` preserves sparse variant imports.
    pub palette_roles: Option<Vec<String>>,
    pub layout: HomeLayout,
    pub navigation: NavigationMode,
    pub keypad: KeypadStyle,
    pub rows: RowStyle,
    pub line_art: String,
    pub footer_opacity: u8,
    pub grid_style: GridStyle,
    pub grid_icon_offset_y: u8,
    pub grid_uppercase: bool,
    pub grid_art_outline: bool,
    pub grid_labels: Vec<GridLabel>,
    pub grid_wide_icons: Vec<String>,
    pub large_text: Vec<String>,
    pub font_paths: BTreeMap<String, String>,
    pub has_wallpaper: bool,
    pub wallpaper_fallback: Option<String>,
    pub extra: Map<String, Value>,
    pub key_order: Vec<String>,
}

impl Default for ThemeDocument {
    fn default() -> Self {
        Self {
            label: "Aurora Studio".to_owned(),
            palette: aurora_palette(),
            palette_extra: BTreeMap::new(),
            palette_roles: None,
            layout: HomeLayout::List,
            navigation: NavigationMode::Default,
            keypad: KeypadStyle::Default,
            rows: RowStyle::Default,
            line_art: DEFAULT_LINE_ART.to_owned(),
            footer_opacity: 100,
            grid_style: GridStyle::Default,
            grid_icon_offset_y: 0,
            grid_uppercase: false,
            grid_art_outline: false,
            grid_labels: Vec::new(),
            grid_wide_icons: Vec::new(),
            large_text: Vec::new(),
            font_paths: BTreeMap::new(),
            has_wallpaper: false,
            wallpaper_fallback: Some("none".to_owned()),
            extra: Map::new(),
            key_order: Vec::new(),
        }
    }
}

impl ThemeDocument {
    pub fn color(&self, key: &str) -> &str {
        self.palette
            .get(key)
            .map(String::as_str)
            .unwrap_or("#000000")
    }

    pub fn set_color(&mut self, key: &str, hex: &str) {
        let upper = hex.trim().to_ascii_uppercase();
        if parse_hex(&upper).is_none() {
            return;
        }
        if key == "line_art" {
            self.line_art = upper;
            return;
        }
        self.palette.insert(key.to_owned(), upper);
    }

    pub fn apply_preset(&mut self, preset: &ThemePreset) {
        self.palette = (preset.palette)();
        self.palette_roles = None;
        self.palette_extra.clear();
        self.line_art = preset.line_art.to_owned();
    }

    pub fn has_large_text(&self, view: &str) -> bool {
        self.large_text.iter().any(|v| v == view)
    }

    pub fn toggle_large_text(&mut self, view: &str) {
        if let Some(idx) = self.large_text.iter().position(|v| v == view) {
            self.large_text.remove(idx);
        } else {
            self.large_text.push(view.to_owned());
        }
    }
}

pub fn build_theme_json(doc: &ThemeDocument) -> String {
    let classic = classic_palette();
    let mut palette_obj = Map::new();
    for key in PALETTE_KEYS {
        let value = doc.color(key);
        let named = doc
            .palette_roles
            .as_ref()
            .is_none_or(|roles| roles.iter().any(|r| r == key));
        let is_classic = classic
            .get(key)
            .is_some_and(|c| c.eq_ignore_ascii_case(value));
        if named || !is_classic {
            palette_obj.insert(key.to_owned(), Value::String(value.to_owned()));
        }
    }
    for (k, v) in &doc.palette_extra {
        palette_obj.insert(k.clone(), Value::String(v.clone()));
    }

    let mut v = Map::new();
    v.insert("name".to_owned(), Value::String(doc.label.clone()));
    v.insert("palette".to_owned(), Value::Object(palette_obj));
    if !doc.font_paths.is_empty() {
        let mut fonts = Map::new();
        for (k, p) in &doc.font_paths {
            fonts.insert(k.clone(), Value::String(p.clone()));
        }
        v.insert("fonts".to_owned(), Value::Object(fonts));
    }
    if doc.layout != HomeLayout::List {
        v.insert(
            "layout".to_owned(),
            Value::String(doc.layout.as_str().to_owned()),
        );
    }
    if doc.rows == RowStyle::Flat {
        v.insert("rows".to_owned(), Value::String("flat".to_owned()));
    }
    if doc.keypad == KeypadStyle::Telephone {
        v.insert("keypad".to_owned(), Value::String("telephone".to_owned()));
    }
    if doc.navigation == NavigationMode::Footer {
        v.insert("navigation".to_owned(), Value::String("footer".to_owned()));
    }
    if !doc.line_art.eq_ignore_ascii_case(DEFAULT_LINE_ART) {
        v.insert("line_art".to_owned(), Value::String(doc.line_art.clone()));
    }
    if doc.footer_opacity != 100 {
        v.insert(
            "footer_opacity".to_owned(),
            Value::Number(doc.footer_opacity.into()),
        );
    }
    if doc.grid_style == GridStyle::Textured {
        v.insert("grid_style".to_owned(), Value::String("textured".to_owned()));
    }
    if doc.grid_icon_offset_y > 0 {
        v.insert(
            "grid_icon_offset_y".to_owned(),
            Value::Number(doc.grid_icon_offset_y.into()),
        );
    }
    if doc.grid_uppercase {
        v.insert("grid_uppercase".to_owned(), Value::Bool(true));
    }
    if doc.grid_art_outline {
        v.insert("grid_art_outline".to_owned(), Value::Bool(true));
    }
    let labels: Vec<&GridLabel> = doc
        .grid_labels
        .iter()
        .filter(|l| !l.id.is_empty() && !l.label.is_empty())
        .collect();
    if !labels.is_empty() {
        let mut map = Map::new();
        for l in labels {
            map.insert(l.id.clone(), Value::String(l.label.clone()));
        }
        v.insert("grid_labels".to_owned(), Value::Object(map));
    }
    let wide: Vec<Value> = doc
        .grid_wide_icons
        .iter()
        .filter(|s| !s.is_empty())
        .map(|s| Value::String(s.clone()))
        .collect();
    if !wide.is_empty() {
        v.insert("grid_wide_icons".to_owned(), Value::Array(wide));
    }
    if !doc.large_text.is_empty() {
        let arr = doc
            .large_text
            .iter()
            .map(|s| Value::String(s.clone()))
            .collect();
        v.insert("large_text".to_owned(), Value::Array(arr));
    }
    if doc.has_wallpaper {
        v.insert(
            "wallpaper".to_owned(),
            Value::String("wallpaper.png".to_owned()),
        );
    } else if let Some(fallback) = &doc.wallpaper_fallback {
        v.insert("wallpaper".to_owned(), Value::String(fallback.clone()));
    }

    for (k, val) in &doc.extra {
        if !v.contains_key(k) {
            v.insert(k.clone(), val.clone());
        }
    }

    let mut out = Map::new();
    for k in doc.key_order.iter().chain(v.keys()) {
        if let Some(val) = v.get(k) {
            if !out.contains_key(k) {
                out.insert(k.clone(), val.clone());
            }
        }
    }
    let mut text = serde_json::to_string_pretty(&Value::Object(out)).unwrap_or_default();
    text.push('\n');
    text
}

pub fn parse_theme_json(text: &str) -> Result<ThemeDocument, String> {
    let parsed: Value = serde_json::from_str(text).map_err(|e| format!("Invalid JSON: {e}"))?;
    let Some(obj) = parsed.as_object() else {
        return Err("theme.json must be a JSON object.".to_owned());
    };
    let mut extra = obj.clone();
    let key_order: Vec<String> = obj.keys().cloned().collect();
    let mut doc = ThemeDocument {
        palette: classic_palette(),
        palette_roles: Some(Vec::new()),
        wallpaper_fallback: None,
        key_order,
        ..ThemeDocument::default()
    };

    if let Some(name) = obj.get("name").and_then(Value::as_str) {
        doc.label = name.to_owned();
        extra.remove("name");
    }
    if let Some(pal) = obj.get("palette").and_then(Value::as_object) {
        let mut roles = Vec::new();
        for (k, v) in pal {
            let Some(s) = v.as_str() else { continue };
            if !PALETTE_KEYS.contains(&k.as_str()) {
                doc.palette_extra.insert(k.clone(), s.to_owned());
            } else if parse_hex(s).is_some() {
                doc.palette.insert(k.clone(), s.to_ascii_uppercase());
                roles.push(k.clone());
            }
        }
        doc.palette_roles = Some(roles);
        extra.remove("palette");
    }
    if let Some(fonts) = obj.get("fonts").and_then(Value::as_object) {
        for (k, v) in fonts {
            if let Some(s) = v.as_str() {
                doc.font_paths.insert(k.clone(), s.to_owned());
            }
        }
        extra.remove("fonts");
    }
    match obj.get("layout").and_then(Value::as_str) {
        Some("grid") => {
            doc.layout = HomeLayout::Grid;
            extra.remove("layout");
        }
        Some("carousel") => {
            doc.layout = HomeLayout::Carousel;
            extra.remove("layout");
        }
        _ => {}
    }
    if obj.get("rows").and_then(Value::as_str) == Some("flat") {
        doc.rows = RowStyle::Flat;
        extra.remove("rows");
    }
    if obj.get("keypad").and_then(Value::as_str) == Some("telephone") {
        doc.keypad = KeypadStyle::Telephone;
        extra.remove("keypad");
    }
    if obj.get("navigation").and_then(Value::as_str) == Some("footer") {
        doc.navigation = NavigationMode::Footer;
        extra.remove("navigation");
    }
    if let Some(la) = obj.get("line_art").and_then(Value::as_str) {
        if parse_hex(la).is_some() && !la.eq_ignore_ascii_case(DEFAULT_LINE_ART) {
            doc.line_art = la.to_ascii_uppercase();
            extra.remove("line_art");
        }
    }
    if let Some(op) = obj.get("footer_opacity").and_then(Value::as_u64) {
        if op < 100 {
            doc.footer_opacity = op as u8;
            extra.remove("footer_opacity");
        }
    }
    if obj.get("grid_style").and_then(Value::as_str) == Some("textured") {
        doc.grid_style = GridStyle::Textured;
        extra.remove("grid_style");
    }
    if let Some(oy) = obj.get("grid_icon_offset_y").and_then(Value::as_u64) {
        if (1..=u64::from(LIMITS_OFFSET_MAX)).contains(&oy) {
            doc.grid_icon_offset_y = oy as u8;
            extra.remove("grid_icon_offset_y");
        }
    }
    if obj.get("grid_uppercase").and_then(Value::as_bool) == Some(true) {
        doc.grid_uppercase = true;
        extra.remove("grid_uppercase");
    }
    if obj.get("grid_art_outline").and_then(Value::as_bool) == Some(true) {
        doc.grid_art_outline = true;
        extra.remove("grid_art_outline");
    }
    if let Some(labels) = obj.get("grid_labels").and_then(Value::as_object) {
        for (id, val) in labels {
            if let Some(label) = val.as_str() {
                if !id.is_empty() && !label.is_empty() {
                    doc.grid_labels.push(GridLabel {
                        id: id.clone(),
                        label: label.to_owned(),
                    });
                }
            }
        }
        if !doc.grid_labels.is_empty() {
            extra.remove("grid_labels");
        }
    }
    if let Some(wide) = obj.get("grid_wide_icons").and_then(Value::as_array) {
        doc.grid_wide_icons = wide
            .iter()
            .filter_map(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
        if !doc.grid_wide_icons.is_empty() {
            extra.remove("grid_wide_icons");
        }
    }
    if let Some(lt) = obj.get("large_text").and_then(Value::as_array) {
        doc.large_text = lt
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        if !doc.large_text.is_empty() {
            extra.remove("large_text");
        }
    }
    if let Some(wp) = obj.get("wallpaper").and_then(Value::as_str) {
        if wp == "wallpaper.png" {
            doc.has_wallpaper = true;
            doc.wallpaper_fallback = Some("none".to_owned());
        } else {
            doc.wallpaper_fallback = Some(wp.to_owned());
        }
        extra.remove("wallpaper");
    }
    doc.extra = extra;
    Ok(doc)
}

#[derive(Debug, Default)]
pub struct ValidationReport {
    pub problems: Vec<String>,
    pub warnings: Vec<String>,
}

pub fn validate(doc: &ThemeDocument, dir: &str, has_tile: bool) -> ValidationReport {
    let mut r = ValidationReport::default();
    let valid_dir = !dir.is_empty()
        && dir.len() <= 31
        && dir.as_bytes()[0].is_ascii_alphanumeric()
        && dir
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    if !valid_dir {
        r.problems.push(
            "Folder ID must be 1–31 characters (letters, digits, '.', '_', '-'), not starting with '.'.".to_owned(),
        );
    }
    if dir == "classic" {
        r.problems
            .push("The folder ID \"classic\" is reserved for the built-in theme.".to_owned());
    }
    if doc.label.is_empty() || doc.label.chars().count() > 23 {
        r.problems
            .push("Display name must be 1–23 characters (firmware buffer limit).".to_owned());
    }
    let rows: Vec<&GridLabel> = doc
        .grid_labels
        .iter()
        .filter(|l| !l.id.is_empty() || !l.label.is_empty())
        .collect();
    if rows.len() > LIMITS_GRID_ENTRIES {
        r.problems
            .push(format!("Grid labels: maximum {LIMITS_GRID_ENTRIES} entries."));
    }
    for l in &rows {
        if l.id.is_empty() {
            r.problems
                .push(format!("Grid label \"{}\": activity ID is missing.", l.label));
        } else if l.id.len() > LIMITS_ID_CHARS {
            r.problems.push(format!(
                "Grid label {}: ID exceeds {LIMITS_ID_CHARS} characters.",
                l.id
            ));
        }
        if l.label.is_empty() {
            r.problems.push(format!(
                "Grid label {}: text is empty (firmware skips empty entries).",
                l.id
            ));
        } else if l.label.len() > LIMITS_LABEL_BYTES {
            r.problems.push(format!(
                "Grid label {}: maximum {LIMITS_LABEL_BYTES} UTF-8 bytes.",
                l.id
            ));
        }
    }
    if doc.grid_wide_icons.len() > LIMITS_GRID_ENTRIES {
        r.problems
            .push(format!("Wide icons: maximum {LIMITS_GRID_ENTRIES} IDs."));
    }
    let has_grid_fields = !rows.is_empty() || !doc.grid_wide_icons.is_empty();
    if doc.grid_style == GridStyle::Textured && !has_tile {
        r.warnings.push(
            "Textured grid is selected without grid/tile.png; the remote falls back to the standard grid.".to_owned(),
        );
    }
    if doc.grid_style != GridStyle::Textured && has_grid_fields {
        r.warnings.push(
            "Grid label and wide icon overrides only apply when grid style is \"textured\"."
                .to_owned(),
        );
    }
    if doc.grid_style == GridStyle::Textured && doc.layout == HomeLayout::List {
        r.warnings.push(
            "Home layout is \"list\": textured tiles appear only if the user picks Grid on the remote.".to_owned(),
        );
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lossless_theme_json_round_trip() {
        let input = r##"{
  "name": "Cinema",
  "glass_controls": true,
  "layout": "list",
  "custom_flag": 42,
  "palette": {
    "bg": "#080D1D",
    "accent": "#54FFB8",
    "future_role": "#112233"
  },
  "fonts": {
    "main": "fonts/main.faa"
  },
  "rows": "flat",
  "keypad": "telephone",
  "navigation": "footer",
  "line_art": "#AABBCC",
  "footer_opacity": 75,
  "grid_style": "textured",
  "grid_icon_offset_y": 4,
  "grid_uppercase": true,
  "grid_art_outline": true,
  "grid_labels": {
    "watch_tv": "TV Time"
  },
  "grid_wide_icons": [
    "watch_tv"
  ],
  "large_text": [
    "activities",
    "device"
  ],
  "wallpaper": "wallpaper.png"
}
"##;
        let doc = parse_theme_json(input).unwrap();
        let out = build_theme_json(&doc);
        assert_eq!(
            serde_json::from_str::<Value>(&out).unwrap(),
            serde_json::from_str::<Value>(input).unwrap()
        );
    }

    #[test]
    fn validates_limits_and_warnings() {
        let mut doc = ThemeDocument {
            label: "A".repeat(25),
            grid_style: GridStyle::Textured,
            layout: HomeLayout::List,
            ..ThemeDocument::default()
        };
        doc.grid_labels.push(GridLabel {
            id: "tv".to_owned(),
            label: String::new(),
        });
        let report = validate(&doc, "classic", false);
        assert!(report.problems.len() >= 3);
        assert_eq!(report.warnings.len(), 2);
    }
}
