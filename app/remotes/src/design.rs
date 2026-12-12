//! Each remote's drawing: its body, its screen, its keys, in units of the remote's own width
//! (100). Every shape is a rounded rectangle, so any app draws it with what it has. The keys carry
//! the names the Hub reports for them (`payload/source/rf_keymap.c` for RF remotes,
//! `hub_btstack/bt_remote.c` for the Bluetooth LE remote, `bt_bdr.c` for the PS3 remote).
//!
//! These are drawings of each kind of remote's shape and layout made for Harmony-NG, not
//! pictures of the products.

use std::sync::OnceLock;

/// A rectangle in the remote's units: its top left corner, width and height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
}

/// A key's colour role; each app picks its colours for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Plain,
    /// The key the remote is built around (OK, Play).
    Accent,
    /// Power or Off.
    Power,
    Red,
    Green,
    Yellow,
    Blue,
    /// A streaming service's own key.
    App,
}

/// A key: the names the Hub may report for it (the first is its own), what is printed on it,
/// where it is, and whether it is round (else a rounded rectangle with [`KEY_RADIUS`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Key {
    pub names: &'static [&'static str],
    pub label: &'static str,
    pub rect: Rect,
    pub round: bool,
    pub tone: Tone,
}

/// The corner radius of a key that is not round.
pub const KEY_RADIUS: f32 = 3.5;

/// A shape under the keys: the D-pad's ring, a rocker's pill, a panel.
#[derive(Debug, Clone, PartialEq)]
pub struct Decor {
    pub rect: Rect,
    pub radius: f32,
    pub kind: DecorKind,
    /// Printed beside or on it ("VOL").
    pub caption: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecorKind {
    Ring,
    Rocker,
    Panel,
}

/// A remote's drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct Design {
    pub width: f32,
    pub height: f32,
    /// The body's corner radius: its top and bottom ends.
    pub radius: f32,
    /// The touchscreen, lit with the remote's glow.
    pub screen: Option<Rect>,
    pub decor: Vec<Decor>,
    pub keys: Vec<Key>,
}

impl Design {
    /// The key the Hub reports as `name`.
    pub fn key_for(&self, name: &str) -> Option<&Key> {
        self.keys.iter().find(|k| k.names.contains(&name))
    }

    /// The width over the height, for laying the drawing out.
    pub fn aspect(&self) -> f32 {
        self.width / self.height
    }
}

/// The kinds of remote, each with its drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// Harmony remotes with a touchscreen: Ultimate, Ultimate One, Elite, 950, Touch, Pro.
    Touchscreen,
    /// The Harmony Companion: activity keys, smart home keys, number pad.
    Companion,
    /// The Harmony Smart Control: the Companion's layout without its smart home keys.
    SmartControl,
    /// A Bluetooth LE remote of the Google TV kind.
    Bluetooth,
    /// The PlayStation 3 Blu-ray remote.
    Ps3,
    /// An RF remote whose model the Hub does not know.
    Generic,
}

impl Family {
    /// Its name, for a remote whose model name the Hub does not give.
    pub fn name(self) -> &'static str {
        match self {
            Self::Touchscreen => "Harmony touchscreen remote",
            Self::Companion => "Harmony Companion",
            Self::SmartControl => "Harmony Smart Control",
            Self::Bluetooth => "Bluetooth remote",
            Self::Ps3 => "PS3 Blu-ray remote",
            Self::Generic => "Harmony remote",
        }
    }

    pub fn design(self) -> &'static Design {
        match self {
            Self::Touchscreen => touchscreen(),
            Self::Companion => companion(),
            Self::SmartControl => smart_control(),
            Self::Bluetooth => bluetooth(),
            Self::Ps3 => ps3(),
            Self::Generic => generic(),
        }
    }
}

fn key(
    names: &'static [&'static str],
    label: &'static str,
    (x, y, w, h): (f32, f32, f32, f32),
    round: bool,
    tone: Tone,
) -> Key {
    Key {
        names,
        label,
        rect: Rect::new(x, y, w, h),
        round,
        tone,
    }
}

fn plain(names: &'static [&'static str], label: &'static str, at: (f32, f32, f32, f32)) -> Key {
    key(names, label, at, false, Tone::Plain)
}

fn dot(names: &'static [&'static str], label: &'static str, cx: f32, cy: f32, d: f32) -> Key {
    key(
        names,
        label,
        (cx - d / 2.0, cy - d / 2.0, d, d),
        true,
        Tone::Plain,
    )
}

/// The D-pad: a ring of four arrow keys around OK, centred on (`cx`, `cy`), `r` its radius.
/// `names`: up, down, left, right, OK.
fn dpad(
    decor: &mut Vec<Decor>,
    keys: &mut Vec<Key>,
    (cx, cy, r): (f32, f32, f32),
    names: [&'static [&'static str]; 5],
) {
    decor.push(Decor {
        rect: Rect::new(cx - r, cy - r, 2.0 * r, 2.0 * r),
        radius: r,
        kind: DecorKind::Ring,
        caption: "",
    });
    let arrow = r * 0.46;
    let off = r * 0.68;
    let [up, down, left, right, ok] = names;
    keys.push(dot(up, "▲", cx, cy - off, arrow));
    keys.push(dot(down, "▼", cx, cy + off, arrow));
    keys.push(dot(left, "◀", cx - off, cy, arrow));
    keys.push(dot(right, "▶", cx + off, cy, arrow));
    let d = r * 0.82;
    keys.push(key(
        ok,
        "OK",
        (cx - d / 2.0, cy - d / 2.0, d, d),
        true,
        Tone::Accent,
    ));
}

/// A rocker: one pill with its + and − halves.
fn rocker(
    decor: &mut Vec<Decor>,
    keys: &mut Vec<Key>,
    (x, y, w, h): (f32, f32, f32, f32),
    up: &'static [&'static str],
    down: &'static [&'static str],
    caption: &'static str,
) {
    decor.push(Decor {
        rect: Rect::new(x, y, w, h),
        radius: w / 2.0,
        kind: DecorKind::Rocker,
        caption,
    });
    let inset = 1.5;
    let half = (h - 3.0 * inset) / 2.0;
    keys.push(key(
        up,
        "+",
        (x + inset, y + inset, w - 2.0 * inset, half),
        true,
        Tone::Plain,
    ));
    keys.push(key(
        down,
        "−",
        (x + inset, y + 2.0 * inset + half, w - 2.0 * inset, half),
        true,
        Tone::Plain,
    ));
}

/// Four colour keys in a row from `x0` to `x0 + 4w + 3gap` at `y`.
fn colours(keys: &mut Vec<Key>, names: [&'static [&'static str]; 4], y: f32, x0: f32, w: f32) {
    let tones = [Tone::Red, Tone::Green, Tone::Yellow, Tone::Blue];
    let gap = (100.0 - 2.0 * x0 - 4.0 * w) / 3.0;
    for (i, (names, tone)) in names.into_iter().zip(tones).enumerate() {
        keys.push(key(
            names,
            "",
            (x0 + i as f32 * (w + gap), y, w, 6.0),
            false,
            tone,
        ));
    }
}

/// Three keys in a row at `y`, `w` wide, spread over the remote.
fn row3(
    keys: &mut Vec<Key>,
    y: f32,
    h: f32,
    w: f32,
    three: [(&'static [&'static str], &'static str); 3],
) {
    let x0 = 12.0;
    let gap = (100.0 - 2.0 * x0 - 3.0 * w) / 2.0;
    for (i, (names, label)) in three.into_iter().enumerate() {
        keys.push(plain(names, label, (x0 + i as f32 * (w + gap), y, w, h)));
    }
}

const RF_DPAD: [&[&str]; 5] = [
    &["DirectionUp", "UpArrow"],
    &["DirectionDown", "DownArrow"],
    &["DirectionLeft"],
    &["DirectionRight"],
    &["Select", "Tap"],
];
const RF_COLOURS: [&[&str]; 4] = [&["Red"], &["Green"], &["Yellow"], &["Blue"]];

/// Ultimate, Elite, 950, Touch: the screen on top, the keys below it.
pub fn touchscreen() -> &'static Design {
    static D: OnceLock<Design> = OnceLock::new();
    D.get_or_init(|| {
        let (mut decor, mut keys) = (Vec::new(), Vec::new());
        row3(
            &mut keys,
            126.0,
            11.0,
            22.0,
            [
                (&["Menu"], "MENU"),
                (&["Guide"], "GUIDE"),
                (&["Info"], "INFO"),
            ],
        );
        dpad(&mut decor, &mut keys, (50.0, 172.0, 29.0), RF_DPAD);
        keys.push(dot(&["Back"], "BACK", 15.0, 210.0, 15.0));
        keys.push(dot(&["Exit"], "EXIT", 85.0, 210.0, 15.0));
        rocker(
            &mut decor,
            &mut keys,
            (9.0, 226.0, 18.0, 54.0),
            &["VolumeUp"],
            &["VolumeDown"],
            "VOL",
        );
        rocker(
            &mut decor,
            &mut keys,
            (73.0, 226.0, 18.0, 54.0),
            &["ChannelUp"],
            &["ChannelDown"],
            "CH",
        );
        keys.push(dot(&["VolumeMute"], "MUTE", 50.0, 238.0, 16.0));
        keys.push(dot(&["Dvr"], "DVR", 50.0, 266.0, 13.0));
        row3(
            &mut keys,
            292.0,
            12.0,
            22.0,
            [
                (&["Rewind"], "◀◀"),
                (&["Play"], "▶"),
                (&["FastForward"], "▶▶"),
            ],
        );
        row3(
            &mut keys,
            310.0,
            12.0,
            22.0,
            [(&["Record"], "●"), (&["Pause"], "II"), (&["Stop"], "■")],
        );
        colours(&mut keys, RF_COLOURS, 332.0, 12.0, 15.0);
        Design {
            width: 100.0,
            height: 356.0,
            radius: 22.0,
            screen: Some(Rect::new(10.0, 14.0, 80.0, 102.0)),
            decor,
            keys,
        }
    })
}

/// The Companion's and the Smart Control's layout: activity keys on top, no screen.
fn harmony_keys(smart_home: bool) -> Design {
    let (mut decor, mut keys) = (Vec::new(), Vec::new());
    keys.push(key(
        &["PowerOffActivity"],
        "OFF",
        (74.0, 10.0, 16.0, 16.0),
        true,
        Tone::Power,
    ));
    row3(
        &mut keys,
        32.0,
        14.0,
        24.0,
        [
            (&["WatchTVActivity"], "TV"),
            (&["MusicActivity"], "MUSIC"),
            (&["MovieActivity"], "MOVIE"),
        ],
    );
    let mut y = 54.0;
    if smart_home {
        // the Hub numbers them down each column: Ha1 and Ha2 the lights, Ha3 and Ha4 the plugs
        decor.push(Decor {
            rect: Rect::new(8.0, y - 2.0, 84.0, 34.0),
            radius: 6.0,
            kind: DecorKind::Panel,
            caption: "",
        });
        keys.push(plain(&["Ha1"], "LIGHT 1", (12.0, y + 1.0, 26.0, 12.0)));
        keys.push(plain(&["Ha2"], "LIGHT 2", (12.0, y + 16.0, 26.0, 12.0)));
        keys.push(plain(&["Ha3"], "PLUG 1", (42.0, y + 1.0, 26.0, 12.0)));
        keys.push(plain(&["Ha4"], "PLUG 2", (42.0, y + 16.0, 26.0, 12.0)));
        rocker(
            &mut decor,
            &mut keys,
            (74.0, y + 1.0, 14.0, 27.0),
            &["RockerUp"],
            &["RockerDown"],
            "",
        );
        y += 42.0;
    }
    row3(
        &mut keys,
        y,
        11.0,
        22.0,
        [
            (&["Menu"], "MENU"),
            (&["Guide"], "GUIDE"),
            (&["Info"], "INFO"),
        ],
    );
    let cy = y + 44.0;
    dpad(&mut decor, &mut keys, (50.0, cy, 27.0), RF_DPAD);
    keys.push(dot(&["Back"], "BACK", 15.0, cy + 34.0, 14.0));
    keys.push(dot(&["Exit"], "EXIT", 85.0, cy + 34.0, 14.0));
    let ry = cy + 48.0;
    rocker(
        &mut decor,
        &mut keys,
        (9.0, ry, 18.0, 50.0),
        &["VolumeUp"],
        &["VolumeDown"],
        "VOL",
    );
    rocker(
        &mut decor,
        &mut keys,
        (73.0, ry, 18.0, 50.0),
        &["ChannelUp"],
        &["ChannelDown"],
        "CH",
    );
    keys.push(dot(&["VolumeMute"], "MUTE", 50.0, ry + 11.0, 15.0));
    keys.push(dot(&["Dvr"], "DVR", 50.0, ry + 36.0, 12.0));
    let ty = ry + 64.0; // room for the rockers' captions
    row3(
        &mut keys,
        ty,
        11.0,
        22.0,
        [
            (&["Rewind"], "◀◀"),
            (&["Play"], "▶"),
            (&["FastForward"], "▶▶"),
        ],
    );
    row3(
        &mut keys,
        ty + 16.0,
        11.0,
        22.0,
        [(&["Record"], "●"), (&["Pause"], "II"), (&["Stop"], "■")],
    );
    colours(&mut keys, RF_COLOURS, ty + 34.0, 12.0, 15.0);
    let ny = ty + 48.0;
    let pad: [[(&[&str], &str); 3]; 4] = [
        [
            (&["Number1"], "1"),
            (&["Number2"], "2"),
            (&["Number3"], "3"),
        ],
        [
            (&["Number4"], "4"),
            (&["Number5"], "5"),
            (&["Number6"], "6"),
        ],
        [
            (&["Number7"], "7"),
            (&["Number8"], "8"),
            (&["Number9"], "9"),
        ],
        [
            (&["NumberPlus"], "–"),
            (&["Number0"], "0"),
            (&["NumberEnter"], "E"),
        ],
    ];
    for (i, row) in pad.into_iter().enumerate() {
        row3(&mut keys, ny + i as f32 * 15.0, 11.0, 22.0, row);
    }
    Design {
        width: 100.0,
        height: ny + 4.0 * 15.0 + 8.0,
        radius: 20.0,
        screen: None,
        decor,
        keys,
    }
}

pub fn companion() -> &'static Design {
    static D: OnceLock<Design> = OnceLock::new();
    D.get_or_init(|| harmony_keys(true))
}

pub fn smart_control() -> &'static Design {
    static D: OnceLock<Design> = OnceLock::new();
    D.get_or_init(|| harmony_keys(false))
}

/// A Google TV style Bluetooth remote: short, round-ended, app keys at the bottom.
pub fn bluetooth() -> &'static Design {
    static D: OnceLock<Design> = OnceLock::new();
    D.get_or_init(|| {
        let (mut decor, mut keys) = (Vec::new(), Vec::new());
        keys.push(key(
            &["power"],
            "⏻",
            (14.0, 16.0, 16.0, 16.0),
            true,
            Tone::Power,
        ));
        keys.push(dot(&["input"], "INPUT", 78.0, 24.0, 16.0));
        keys.push(dot(&["assistant"], "MIC", 50.0, 44.0, 16.0));
        dpad(
            &mut decor,
            &mut keys,
            (50.0, 96.0, 32.0),
            [&["up"], &["down"], &["left"], &["right"], &["select"]],
        );
        keys.push(dot(&["back"], "BACK", 20.0, 146.0, 17.0));
        keys.push(dot(&["home"], "HOME", 50.0, 146.0, 17.0));
        keys.push(dot(&["settings"], "SET", 80.0, 146.0, 17.0));
        rocker(
            &mut decor,
            &mut keys,
            (12.0, 166.0, 20.0, 56.0),
            &["vol_up"],
            &["vol_down"],
            "VOL",
        );
        rocker(
            &mut decor,
            &mut keys,
            (68.0, 166.0, 20.0, 56.0),
            &["ch_up"],
            &["ch_down"],
            "CH",
        );
        keys.push(dot(&["mute"], "MUTE", 50.0, 178.0, 15.0));
        keys.push(dot(&["guide"], "GUIDE", 50.0, 202.0, 15.0));
        let app =
            |names, label, x: f32, y: f32| key(names, label, (x, y, 34.0, 13.0), false, Tone::App);
        keys.push(app(&["netflix"], "NETFLIX", 13.0, 234.0));
        keys.push(app(&["youtube"], "YOUTUBE", 53.0, 234.0));
        keys.push(app(&["prime_video"], "PRIME", 13.0, 252.0));
        keys.push(app(&["google_play"], "PLAY", 53.0, 252.0));
        colours(
            &mut keys,
            [&["red"], &["green"], &["yellow"], &["blue"]],
            274.0,
            14.0,
            14.0,
        );
        Design {
            width: 100.0,
            height: 296.0,
            radius: 50.0,
            screen: None,
            decor,
            keys,
        }
    })
}

/// The PS3 Blu-ray remote: long and slim, the number pad on top, the controller keys below.
pub fn ps3() -> &'static Design {
    static D: OnceLock<Design> = OnceLock::new();
    D.get_or_init(|| {
        let (mut decor, mut keys) = (Vec::new(), Vec::new());
        keys.push(key(
            &["home"],
            "PS",
            (40.0, 8.0, 20.0, 14.0),
            true,
            Tone::Accent,
        ));
        keys.push(dot(&["eject"], "⏏", 84.0, 15.0, 13.0));
        let pad: [[(&[&str], &str); 3]; 4] = [
            [(&["1"], "1"), (&["2"], "2"), (&["3"], "3")],
            [(&["4"], "4"), (&["5"], "5"), (&["6"], "6")],
            [(&["7"], "7"), (&["8"], "8"), (&["9"], "9")],
            [(&["clear"], "CLEAR"), (&["0"], "0"), (&["time"], "TIME")],
        ];
        for (i, row) in pad.into_iter().enumerate() {
            row3(&mut keys, 30.0 + i as f32 * 14.0, 10.0, 22.0, row);
        }
        colours(
            &mut keys,
            [&["blue"], &["red"], &["green"], &["yellow"]],
            90.0,
            12.0,
            15.0,
        );
        let tri = |names, label, cx: f32| {
            key(
                names,
                label,
                (cx - 7.0, 102.0, 14.0, 14.0),
                true,
                Tone::Plain,
            )
        };
        keys.push(tri(&["triangle"], "△", 18.0));
        keys.push(tri(&["square"], "□", 39.0));
        keys.push(tri(&["back"], "○", 61.0));
        keys.push(tri(&["cross"], "✕", 82.0));
        let small = |names, label, x: f32, y: f32| plain(names, label, (x, y, 18.0, 9.0));
        keys.push(small(&["l2"], "L2", 10.0, 122.0));
        keys.push(small(&["l1"], "L1", 31.0, 122.0));
        keys.push(small(&["r1"], "R1", 51.0, 122.0));
        keys.push(small(&["r2"], "R2", 72.0, 122.0));
        keys.push(small(&["l3"], "L3", 10.0, 135.0));
        keys.push(small(&["selectbutton"], "SELECT", 31.0, 135.0));
        keys.push(small(&["start"], "START", 51.0, 135.0));
        keys.push(small(&["r3"], "R3", 72.0, 135.0));
        keys.push(plain(&["topmenu"], "TOP MENU", (8.0, 150.0, 30.0, 10.0)));
        keys.push(plain(&["popupmenu"], "POP UP", (62.0, 150.0, 30.0, 10.0)));
        dpad(
            &mut decor,
            &mut keys,
            (50.0, 190.0, 27.0),
            [&["up"], &["down"], &["left"], &["right"], &["select"]],
        );
        keys.push(plain(&["return"], "RETURN", (8.0, 226.0, 30.0, 10.0)));
        keys.push(plain(&["display"], "DISPLAY", (62.0, 226.0, 30.0, 10.0)));
        row3(
            &mut keys,
            242.0,
            10.0,
            22.0,
            [
                (&["subtitle"], "SUB"),
                (&["audio"], "AUDIO"),
                (&["angle"], "ANGLE"),
            ],
        );
        row3(
            &mut keys,
            260.0,
            11.0,
            22.0,
            [
                (&["previoustrack"], "|◀◀"),
                (&["play"], "▶"),
                (&["nexttrack"], "▶▶|"),
            ],
        );
        row3(
            &mut keys,
            276.0,
            11.0,
            22.0,
            [
                (&["rewind"], "◀◀"),
                (&["pause"], "II"),
                (&["fastforward"], "▶▶"),
            ],
        );
        row3(
            &mut keys,
            292.0,
            11.0,
            22.0,
            [
                (&["stepback"], "◀|"),
                (&["stop"], "■"),
                (&["stepforward"], "|▶"),
            ],
        );
        Design {
            width: 100.0,
            height: 314.0,
            radius: 16.0,
            screen: None,
            decor,
            keys,
        }
    })
}

/// Every name the Bluetooth LE remote sends (`parse_button` in `hub_btstack/bt_remote.c`), its
/// drawing's keys and the ones it leaves out.
pub const BLUETOOTH_NAMES: &[&str] = &[
    "up",
    "down",
    "left",
    "right",
    "select",
    "back",
    "home",
    "power",
    "input",
    "settings",
    "assistant",
    "vol_up",
    "vol_down",
    "mute",
    "ch_up",
    "ch_down",
    "guide",
    "info",
    "live_tv",
    "watchlist",
    "0",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
    "red",
    "green",
    "yellow",
    "blue",
    "netflix",
    "youtube",
    "prime_video",
    "google_play",
];

/// An RF remote of a model the Hub does not know: the keys every Harmony remote has.
pub fn generic() -> &'static Design {
    static D: OnceLock<Design> = OnceLock::new();
    D.get_or_init(|| {
        let (mut decor, mut keys) = (Vec::new(), Vec::new());
        row3(
            &mut keys,
            16.0,
            11.0,
            22.0,
            [
                (&["Menu"], "MENU"),
                (&["Guide"], "GUIDE"),
                (&["Info"], "INFO"),
            ],
        );
        dpad(&mut decor, &mut keys, (50.0, 62.0, 28.0), RF_DPAD);
        keys.push(dot(&["Back"], "BACK", 15.0, 98.0, 14.0));
        keys.push(dot(&["Exit"], "EXIT", 85.0, 98.0, 14.0));
        rocker(
            &mut decor,
            &mut keys,
            (9.0, 114.0, 18.0, 50.0),
            &["VolumeUp"],
            &["VolumeDown"],
            "VOL",
        );
        rocker(
            &mut decor,
            &mut keys,
            (73.0, 114.0, 18.0, 50.0),
            &["ChannelUp"],
            &["ChannelDown"],
            "CH",
        );
        keys.push(dot(&["VolumeMute"], "MUTE", 50.0, 126.0, 15.0));
        row3(
            &mut keys,
            176.0,
            11.0,
            22.0,
            [
                (&["Rewind"], "◀◀"),
                (&["Play"], "▶"),
                (&["FastForward"], "▶▶"),
            ],
        );
        row3(
            &mut keys,
            192.0,
            11.0,
            22.0,
            [(&["Record"], "●"), (&["Pause"], "II"), (&["Stop"], "■")],
        );
        Design {
            width: 100.0,
            height: 216.0,
            radius: 20.0,
            screen: None,
            decor,
            keys,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Family; 6] = [
        Family::Touchscreen,
        Family::Companion,
        Family::SmartControl,
        Family::Bluetooth,
        Family::Ps3,
        Family::Generic,
    ];

    fn inside(r: Rect, d: &Design) -> bool {
        r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= d.width + 0.01 && r.y + r.h <= d.height + 0.01
    }

    fn overlap(a: Rect, b: Rect) -> bool {
        let e = 0.01;
        a.x + e < b.x + b.w && b.x + e < a.x + a.w && a.y + e < b.y + b.h && b.y + e < a.y + a.h
    }

    #[test]
    fn every_key_is_on_its_remote_and_none_overlap() {
        for f in ALL {
            let d = f.design();
            for k in &d.keys {
                assert!(inside(k.rect, d), "{f:?}: {:?} off the body", k.names);
                assert!(!k.names.is_empty(), "{f:?}");
            }
            for (i, a) in d.keys.iter().enumerate() {
                for b in &d.keys[i + 1..] {
                    assert!(
                        !overlap(a.rect, b.rect),
                        "{f:?}: {:?} on {:?}",
                        a.names,
                        b.names
                    );
                }
            }
            if let Some(s) = d.screen {
                assert!(inside(s, d), "{f:?}: screen");
                assert!(
                    d.keys.iter().all(|k| !overlap(k.rect, s)),
                    "{f:?}: a key on the screen"
                );
            }
        }
    }

    #[test]
    fn no_name_is_on_two_keys() {
        for f in ALL {
            let d = f.design();
            let mut names: Vec<&str> = d
                .keys
                .iter()
                .flat_map(|k| k.names.iter().copied())
                .collect();
            let all = names.len();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), all, "{f:?}");
        }
    }

    #[test]
    fn the_drawings_carry_the_hubs_key_names() {
        // the names the Hub reports (rf_keymap.c, bt_remote.c, bt_bdr.c)
        for k in [
            "DirectionUp",
            "Select",
            "VolumeUp",
            "ChannelDown",
            "Play",
            "Menu",
            "Back",
        ] {
            assert!(Family::Touchscreen.design().key_for(k).is_some(), "{k}");
        }
        for k in [
            "PowerOffActivity",
            "WatchTVActivity",
            "Ha1",
            "Ha4",
            "RockerUp",
            "Number0",
        ] {
            assert!(Family::Companion.design().key_for(k).is_some(), "{k}");
        }
        assert!(Family::SmartControl.design().key_for("Ha1").is_none());
        for k in ["up", "select", "vol_up", "netflix", "home", "back"] {
            assert!(Family::Bluetooth.design().key_for(k).is_some(), "{k}");
        }
        for k in [
            "triangle", "cross", "square", "back", "home", "select", "l1", "start", "1", "eject",
        ] {
            assert!(Family::Ps3.design().key_for(k).is_some(), "{k}");
        }
    }
}
