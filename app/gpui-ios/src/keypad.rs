//! Which device command each key of the on-screen remote sends in an activity.
//!
//! The same automatic mapping as the Android app's remote (`android-app/src/remote/engine_base.js`,
//! `generateDefaultLayout`): devices are sorted into displays, audio devices and media sources by
//! their type, name and model; each key looks through them in the order that suits it (volume:
//! audio first; arrows and OK: the media source first) and takes the first device that has a command
//! of one of the key's names, compared without case, spaces or punctuation.

use crate::hub::Device;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Power,
    Input,
    Home,
    Menu,
    Back,
    Exit,
    Info,
    Guide,
    Up,
    Down,
    Left,
    Right,
    Select,
    VolumeUp,
    VolumeDown,
    Mute,
    ChannelUp,
    ChannelDown,
    PreviousChannel,
    Rewind,
    Play,
    Pause,
    Stop,
    FastForward,
    Record,
    Subtitles,
    Audio,
    Options,
    Dvr,
    Red,
    Green,
    Yellow,
    Blue,
    Number(u8),
    NumberEnter,
    NumberDash,
}

/// Which kind of device a key looks at first.
#[derive(Clone, Copy)]
enum Prefer {
    /// Media sources, then displays, then audio.
    Navigation,
    /// Audio devices, then displays.
    Audio,
    /// Displays, then audio, then media sources.
    Display,
}

impl Key {
    /// The keys of the More keys sheet, in its order.
    pub const MORE: [Key; 17] = [
        Key::Guide,
        Key::Info,
        Key::Dvr,
        Key::Options,
        Key::Input,
        Key::PreviousChannel,
        Key::Subtitles,
        Key::Audio,
        Key::Record,
        Key::Stop,
        Key::Exit,
        Key::Power,
        Key::Menu,
        Key::Red,
        Key::Green,
        Key::Yellow,
        Key::Blue,
    ];

    /// What the key is called on screen and in the status line.
    pub fn label(self) -> String {
        match self {
            Key::Power => "Power".into(),
            Key::Input => "Input".into(),
            Key::Home => "Home".into(),
            Key::Menu => "Menu".into(),
            Key::Back => "Back".into(),
            Key::Exit => "Exit".into(),
            Key::Info => "Info".into(),
            Key::Guide => "Guide".into(),
            Key::Up => "Up".into(),
            Key::Down => "Down".into(),
            Key::Left => "Left".into(),
            Key::Right => "Right".into(),
            Key::Select => "OK".into(),
            Key::VolumeUp => "Vol +".into(),
            Key::VolumeDown => "Vol −".into(),
            Key::Mute => "Mute".into(),
            Key::ChannelUp => "Ch +".into(),
            Key::ChannelDown => "Ch −".into(),
            Key::PreviousChannel => "Last channel".into(),
            Key::Rewind => "Rewind".into(),
            Key::Play => "Play".into(),
            Key::Pause => "Pause".into(),
            Key::Stop => "Stop".into(),
            Key::FastForward => "Forward".into(),
            Key::Record => "Record".into(),
            Key::Subtitles => "Subtitles".into(),
            Key::Audio => "Audio".into(),
            Key::Options => "Options".into(),
            Key::Dvr => "Recordings".into(),
            Key::Red => "Red".into(),
            Key::Green => "Green".into(),
            Key::Yellow => "Yellow".into(),
            Key::Blue => "Blue".into(),
            Key::Number(n) => n.to_string(),
            Key::NumberEnter => "Enter".into(),
            Key::NumberDash => "–".into(),
        }
    }

    /// Volume, channel and the arrows repeat while held (docs/UI_DESIGN.md 10.1); toggles and the
    /// rest fire once.
    pub fn repeats(self) -> bool {
        matches!(
            self,
            Key::VolumeUp
                | Key::VolumeDown
                | Key::ChannelUp
                | Key::ChannelDown
                | Key::Up
                | Key::Down
                | Key::Left
                | Key::Right
        )
    }

    fn prefer(self) -> Prefer {
        match self {
            Key::VolumeUp | Key::VolumeDown | Key::Mute | Key::Audio => Prefer::Audio,
            Key::Power
            | Key::Input
            | Key::Guide
            | Key::Info
            | Key::ChannelUp
            | Key::ChannelDown
            | Key::PreviousChannel
            | Key::Red
            | Key::Green
            | Key::Yellow
            | Key::Blue
            | Key::Number(_)
            | Key::NumberEnter
            | Key::NumberDash => Prefer::Display,
            _ => Prefer::Navigation,
        }
    }

    /// The command names the key takes, best first (normalized: lower case, letters and digits).
    fn names(self) -> Vec<String> {
        let list: &[&str] = match self {
            Key::Power => &[
                "powertoggle",
                "power",
                "poweron",
                "pwr",
                "standby",
                "standbytoggle",
            ],
            Key::Input => &["inputnext", "input", "source", "inputsource"],
            Key::Home => &["home", "smart", "hub", "mainmenu", "topmenu", "rootmenu"],
            Key::Menu => &[
                "menu",
                "settings",
                "setup",
                "options",
                "tools",
                "actionmenu",
            ],
            Key::Back => &[
                "back",
                "return",
                "exit",
                "escape",
                "esc",
                "goback",
                "backspace",
            ],
            Key::Exit => &["exit", "clear", "cancel", "close"],
            Key::Info => &[
                "info",
                "display",
                "status",
                "osd",
                "displayinfo",
                "information",
            ],
            Key::Guide => &["guide", "epg", "programguide", "livetv", "tvguide"],
            Key::Up => &[
                "directionup",
                "cursorup",
                "arrowup",
                "navup",
                "up",
                "uparrow",
            ],
            Key::Down => &[
                "directiondown",
                "cursordown",
                "arrowdown",
                "navdown",
                "down",
            ],
            Key::Left => &[
                "directionleft",
                "cursorleft",
                "arrowleft",
                "navleft",
                "left",
            ],
            Key::Right => &[
                "directionright",
                "cursorright",
                "arrowright",
                "navright",
                "right",
            ],
            Key::Select => &["select", "ok", "enter", "confirm", "center", "selectenter"],
            Key::VolumeUp => &["volumeup", "volup", "volumeplus", "volplus"],
            Key::VolumeDown => &["volumedown", "voldown", "volumeminus", "volminus"],
            Key::Mute => &["mute", "volumemute", "mutetoggle", "soundmute"],
            Key::ChannelUp => &["channelup", "chup", "channelplus", "chplus", "pageup"],
            Key::ChannelDown => &[
                "channeldown",
                "chdown",
                "channelminus",
                "chminus",
                "pagedown",
            ],
            Key::PreviousChannel => &["prevchannel", "previouschannel", "lastchannel", "last"],
            Key::Rewind => &["rewind", "rev", "scanrev", "skipback", "previoustrack"],
            Key::Play => &["play", "playpause"],
            Key::Pause => &["pause", "playpause"],
            Key::Stop => &["stop"],
            Key::FastForward => &[
                "fastforward",
                "ff",
                "forward",
                "ffwd",
                "scanfwd",
                "skipforward",
            ],
            Key::Record => &["record", "rec"],
            Key::Subtitles => &["subtitle", "subtitles", "cc", "closedcaption"],
            Key::Audio => &["audio", "soundtrack", "audiotrack", "soundmode"],
            Key::Options => &["popupmenu", "popup", "options", "tools", "quickmenu"],
            Key::Dvr => &["dvr", "list", "recordedtv", "recordings"],
            Key::Red => &["red", "colorred", "buttonred"],
            Key::Green => &["green", "colorgreen", "buttongreen"],
            Key::Yellow => &["yellow", "coloryellow", "buttonyellow"],
            Key::Blue => &["blue", "colorblue", "buttonblue"],
            Key::Number(n) => {
                return vec![
                    n.to_string(),
                    format!("number{n}"),
                    format!("num{n}"),
                    format!("digit{n}"),
                ];
            }
            Key::NumberEnter => &["numberenter", "enter", "ent", "#"],
            Key::NumberDash => &["-", ".", "*", "numberplus", "dash", "minus", "hyphen"],
        };
        list.iter().map(|s| s.to_string()).collect()
    }
}

/// A key's command: the device and the command name as the device has it.
#[derive(Clone, Debug, PartialEq)]
pub struct Binding {
    pub device_id: String,
    pub device_name: String,
    pub command: String,
}

/// The keys of one activity.
#[derive(Clone, Default)]
pub struct Keymap {
    devices: Vec<(Device, Vec<String>)>,
    navigation: Vec<usize>,
    audio: Vec<usize>,
    display: Vec<usize>,
}

impl Keymap {
    pub fn new(devices: &[Device]) -> Self {
        let devices: Vec<(Device, Vec<String>)> = devices
            .iter()
            .map(|d| (d.clone(), d.command_names()))
            .collect();
        let of = |test: fn(&Device) -> bool| -> Vec<usize> {
            devices
                .iter()
                .enumerate()
                .filter(|(_, (d, _))| test(d))
                .map(|(i, _)| i)
                .collect()
        };
        let (display, audio, media) = (of(is_display), of(is_audio), of(is_media));
        let all: Vec<usize> = (0..devices.len()).collect();
        let order = |lists: &[&Vec<usize>]| -> Vec<usize> {
            let mut out: Vec<usize> = Vec::new();
            for list in lists {
                for &i in *list {
                    if !out.contains(&i) {
                        out.push(i);
                    }
                }
            }
            out
        };
        Keymap {
            navigation: order(&[&media, &display, &audio, &all]),
            audio: order(&[&audio, &display, &all]),
            display: order(&[&display, &audio, &media, &all]),
            devices,
        }
    }

    /// The command the key sends, or `None` when no device of the activity has one.
    pub fn binding(&self, key: Key) -> Option<Binding> {
        let order = match key.prefer() {
            Prefer::Navigation => &self.navigation,
            Prefer::Audio => &self.audio,
            Prefer::Display => &self.display,
        };
        for &i in order {
            let (device, names) = &self.devices[i];
            for wanted in key.names() {
                if let Some(name) = names.iter().find(|n| normalize(n) == wanted) {
                    return Some(Binding {
                        device_id: device.id.clone(),
                        device_name: device.name.clone(),
                        command: name.clone(),
                    });
                }
            }
        }
        None
    }

    /// Whether the activity has any number key.
    pub fn has_numbers(&self) -> bool {
        (0..10).any(|n| self.binding(Key::Number(n)).is_some())
    }
}

/// Lower case, letters and digits only; a name of punctuation only ("-", "#") stays as it is.
fn normalize(name: &str) -> String {
    let lower = name.trim().to_lowercase();
    let kept: String = lower
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    if kept.is_empty() { lower } else { kept }
}

fn words(d: &Device) -> (String, String, String) {
    (
        d.kind.to_lowercase(),
        d.name.to_lowercase(),
        d.model.to_lowercase(),
    )
}

fn is_display(d: &Device) -> bool {
    let (t, n, m) = words(d);
    ["tv", "television", "projector", "display"]
        .iter()
        .any(|w| t.contains(w))
        || ["tv", "television", "projector", "samsung", "lg", "sony"]
            .iter()
            .any(|w| n.contains(w))
        || m.contains("tv")
        || m.contains("oled")
}

fn is_audio(d: &Device) -> bool {
    let (t, n, m) = words(d);
    [
        "receiver",
        "stereo",
        "soundbar",
        "audio",
        "amplifier",
        "avr",
    ]
    .iter()
    .any(|w| t.contains(w))
        || [
            "denon", "receiver", "soundbar", "yamaha", "sonos", "marantz", "onkyo", "bose", "avr",
        ]
        .iter()
        .any(|w| n.contains(w))
        || m.contains("avr")
}

fn is_media(d: &Device) -> bool {
    let (t, n, m) = words(d);
    [
        "streaming",
        "game",
        "cable",
        "satellite",
        "settop",
        "media",
        "dvd",
        "bluray",
        "tuner",
    ]
    .iter()
    .any(|w| t.contains(w))
        || [
            "apple",
            "roku",
            "shield",
            "fire",
            "chromecast",
            "kodi",
            "playstation",
            "xbox",
            "nintendo",
            "tivo",
            "bluray",
        ]
        .iter()
        .any(|w| n.contains(w))
        || m.contains("apple")
        || m.contains("roku")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn device(id: &str, name: &str, kind: &str, commands: &[&str]) -> Device {
        serde_json::from_value(json!({
            "id": id, "name": name, "type": kind,
            "commands": commands.iter().map(|c| json!({"name": c})).collect::<Vec<_>>()
        }))
        .unwrap()
    }

    #[test]
    fn keys_go_to_the_right_device() {
        let tv = device(
            "1",
            "LG TV",
            "Television",
            &[
                "PowerToggle",
                "VolumeUp",
                "Mute",
                "InputHdmi1",
                "Channel Up",
                "DirectionUp",
            ],
        );
        let avr = device(
            "2",
            "Denon AVR",
            "Receiver",
            &["Volume Up", "Volume-Down", "MUTE"],
        );
        let shield = device(
            "3",
            "Shield",
            "Streaming",
            &["Direction Up", "OK", "Back", "Home", "PlayPause", "4"],
        );
        let map = Keymap::new(&[tv, avr, shield]);
        let b = |k| map.binding(k).map(|b| (b.device_id, b.command));
        assert_eq!(b(Key::VolumeUp), Some(("2".into(), "Volume Up".into())));
        assert_eq!(b(Key::VolumeDown), Some(("2".into(), "Volume-Down".into())));
        assert_eq!(b(Key::Mute), Some(("2".into(), "MUTE".into())));
        assert_eq!(b(Key::Up), Some(("3".into(), "Direction Up".into())));
        assert_eq!(b(Key::Select), Some(("3".into(), "OK".into())));
        assert_eq!(b(Key::Play), Some(("3".into(), "PlayPause".into())));
        assert_eq!(b(Key::Pause), Some(("3".into(), "PlayPause".into())));
        assert_eq!(b(Key::ChannelUp), Some(("1".into(), "Channel Up".into())));
        assert_eq!(b(Key::Power), Some(("1".into(), "PowerToggle".into())));
        assert_eq!(b(Key::Number(4)), Some(("3".into(), "4".into())));
        assert_eq!(b(Key::Rewind), None);
        assert!(map.has_numbers());
    }

    #[test]
    fn punctuation_names_stay() {
        assert_eq!(normalize(" Volume-Up "), "volumeup");
        assert_eq!(normalize("-"), "-");
        assert_eq!(normalize("#"), "#");
    }
}
