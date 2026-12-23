//! Input settings for one device and the activities that use it. Saving never
//! sends a command to equipment. The Hub decides how to reach each input.
use super::*;
use crate::{
    inputs::{self, Method, Shape},
    mapper::Source,
    model,
};
use serde_json::json;
use std::collections::BTreeMap;

const STALE: &str = "This device or one of its activities changed on the Hub. Reload the latest settings before editing again.";
const LOST: &str = "Couldn’t confirm what the Hub saved. Use Check Hub to read the settings without sending them again.";
const GONE: &str = "This device is no longer on the Hub. Go back and refresh the device list.";
const DIFFERENT: &str =
    "This is a different Hub from the one you opened. Go back and connect again.";

/// Where the Hub thinks a device is. Only the Hub's own reply can fill this in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Estimate {
    Unavailable,
    Unknown,
    At(String),
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub unit: String,
    pub supported: bool,
    pub admin: bool,
    pub shape: Shape,
    pub device: Value,
    /// The device's input settings, read the same way from every Hub.
    settings: Value,
    pub activities: Vec<Value>,
    pub estimate: Estimate,
}
fn find(rows: Vec<Value>, key: &str) -> Option<Value> {
    rows.into_iter()
        .find(|row| io::id(row).is_ok_and(|k| k == key))
}
fn device(link: &Link, key: &str) -> Result<Option<Value>> {
    Ok(find(io::inventory(link)?, key))
}
fn activities(link: &Link) -> Result<Vec<Value>> {
    match link.get("/api/activities")?["activities"].take() {
        Value::Array(rows) => Ok(rows
            .into_iter()
            .filter(|a| model::id(&a["id"]).is_some_and(|k| k != "-1"))
            .collect()),
        _ => Err("Couldn’t read the activities on this Hub. Refresh and try again.".into()),
    }
}
fn activity_id(row: &Value) -> String {
    model::id(&row["id"]).unwrap_or_default()
}
impl Snapshot {
    pub fn read(link: &Link, key: &str) -> Result<Self> {
        let status = link.pin_panel()?;
        let unit = Source::unit_id(&status).ok_or(DIFFERENT)?.to_owned();
        let rows = io::inventory(link)?;
        let shape = Shape::of(&status, &rows);
        let device = find(rows, key).ok_or(GONE)?;
        let mut now = Self {
            admin: Source::admin_for(&status, &unit),
            supported: inputs::supported(&status),
            unit,
            shape,
            settings: inputs::settings(&device, shape),
            device,
            activities: activities(link)?,
            estimate: Estimate::Unavailable,
        };
        if now.admin && now.supported && now.tracks() {
            now.estimate = position(link, key, None).unwrap_or(Estimate::Unavailable);
        }
        Ok(now)
    }
    pub fn key(&self) -> String {
        io::id(&self.device).unwrap_or_default()
    }
    pub fn tracks(&self) -> bool {
        Some(&self.settings)
            .filter(|p| inputs::offered(&self.device) && inputs::valid_profile(p))
            .and_then(Method::read)
            .is_some_and(Method::tracks)
    }
    fn saved(&self) -> &Value {
        &self.settings
    }
    /// The activities that include this device, in display order.
    pub fn uses(&self) -> Vec<&Value> {
        let key = self.key();
        let mut rows: Vec<_> = self
            .activities
            .iter()
            .filter(|a| inputs::includes(a, &key))
            .collect();
        rows.sort_by_key(|a| model::number(&a["order"]).unwrap_or(100));
        rows
    }
    /// Everything the draft was based on. Other fields can change freely,
    /// because a device save only sends the input settings.
    fn same_device(&self, now: &Self) -> bool {
        ["name", "type"]
            .iter()
            .all(|k| self.device[*k] == now.device[*k])
            && self.shape == now.shape
            && self.settings == now.settings
            && inputs::commands(&self.device).eq(inputs::commands(&now.device))
    }
    fn same_targets(&self, now: &Self) -> bool {
        let key = self.key();
        let list = |s: &Self| {
            let mut rows: Vec<_> = s
                .uses()
                .into_iter()
                .map(|a| (activity_id(a), inputs::target(a, &key).map(str::to_owned)))
                .collect();
            rows.sort();
            rows
        };
        list(self) == list(now)
    }
}
/// An activity save replaces the whole row, so any other edit has to win.
fn same_activity(a: &Value, b: &Value) -> bool {
    [
        "name",
        "type",
        "icon",
        "order",
        "deviceIds",
        "startSequence",
        "stopSequence",
    ]
    .iter()
    .all(|k| a[*k] == b[*k])
        && inputs::same_targets(a, b)
}

fn position(link: &Link, key: &str, set: Option<&str>) -> Result<Estimate> {
    let mut body = json!({"deviceId":key});
    if let Some(input) = set {
        body["input"] = json!(input);
    }
    let reply = link.write("input-position", body)?;
    match reply["input"].as_str() {
        Some("") => Ok(Estimate::Unknown),
        Some(input) => Ok(Estimate::At(input.into())),
        None => Err("The Hub didn’t report the current input. Refresh and try again.".into()),
    }
}
/// Correct the Hub's record. No command goes to the device.
pub fn sync(link: &Link, seen: &Snapshot, input: Option<&str>) -> Result<Estimate> {
    let status = link.pin_panel()?;
    if Source::unit_id(&status) != Some(seen.unit.as_str()) {
        return Err(DIFFERENT.into());
    }
    if !inputs::supported(&status) {
        return Err(inputs::UNSUPPORTED.into());
    }
    if !Source::admin_for(&status, &seen.unit) {
        return Err(inputs::READ_ONLY.into());
    }
    let now = device(link, &seen.key())?.ok_or(GONE)?;
    if inputs::settings(&now, seen.shape) != *seen.saved() {
        return Err(STALE.into());
    }
    let reply = position(link, &seen.key(), Some(input.unwrap_or_default()))?;
    let wanted = input.map_or(Estimate::Unknown, |i| Estimate::At(i.into()));
    if reply != wanted {
        return Err("The Hub reported a different input. Check the list and try again.".into());
    }
    Ok(reply)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub key: u32,
    pub name: String,
    /// Selects this input by itself, without the menu.
    pub command: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    Leave,
    /// Follows an entry when it is renamed or moved.
    Entry(u32),
    /// Saved earlier, but not in the list of inputs.
    Missing(String),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Open,
    Next,
    Previous,
    Confirm,
    Cycle,
}
impl Slot {
    pub fn key(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Next => "next",
            Self::Previous => "previous",
            Self::Confirm => "confirm",
            Self::Cycle => "cycle",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Open the menu",
            Self::Next => "Move to the next item",
            Self::Previous => "Move to the previous item",
            Self::Confirm => "Confirm the selection",
            Self::Cycle => "Step to the next input",
        }
    }
    pub fn help(self) -> &'static str {
        match self {
            Self::Open => "The command that shows the source menu.",
            Self::Next => "Pressed until the menu reaches the input you want.",
            Self::Previous => "Optional. Lets the Hub go backwards when that’s shorter.",
            Self::Confirm => "Optional. Leave this empty if the device switches by itself.",
            Self::Cycle => "Each press has to move exactly one input along.",
        }
    }
    pub fn optional(self) -> bool {
        matches!(self, Self::Previous | Self::Confirm)
    }
    pub fn for_method(method: Method) -> &'static [Slot] {
        match method {
            Method::Direct => &[],
            Method::Current => &[Self::Open, Self::Next, Self::Previous, Self::Confirm],
            Method::Fixed => &[Self::Open, Self::Next, Self::Confirm],
            Method::Cycle => &[Self::Cycle],
        }
    }
}

#[derive(Clone, Debug)]
pub struct Form {
    pub saved: Snapshot,
    pub method: Option<Method>,
    menu: Vec<Entry>,
    direct: Vec<Entry>,
    open: Option<String>,
    next: Option<String>,
    previous: Option<String>,
    confirm: Option<String>,
    cycle: Option<String>,
    pub menu_ms: String,
    pub step_ms: String,
    choices: BTreeMap<String, Choice>,
    last: u32,
    /// The draft started from a saved profile. Turning it off has to clear
    /// every activity, even if only part of that gets saved at first.
    configured: bool,
}
impl Form {
    pub fn new(saved: Snapshot) -> Self {
        let p = saved.saved().clone();
        let method = Method::read(&p);
        let word = |k: &str| p[k].as_str().map(str::to_owned);
        let ms = |k: &str, default| p[k].as_i64().unwrap_or(default).to_string();
        let mut form = Self {
            method,
            menu: vec![],
            direct: vec![],
            open: word("open"),
            next: word("next").filter(|_| method != Some(Method::Cycle)),
            previous: word("previous"),
            confirm: word("confirm"),
            cycle: word("next").filter(|_| method == Some(Method::Cycle)),
            menu_ms: ms("menuDelayMs", inputs::MENU_DELAY),
            step_ms: ms("stepDelayMs", inputs::STEP_DELAY),
            choices: BTreeMap::new(),
            last: 0,
            configured: !p.is_null(),
            saved,
        };
        for input in p["inputs"].as_array().into_iter().flatten() {
            if let Some(name) = inputs::input_name(input) {
                let command = inputs::input_command(input, method);
                form.push(name.into(), command.map(str::to_owned));
            }
        }
        form.choices = form.stored_choices(&form.saved);
        form
    }
    /// What the activities ask for on the Hub, in terms of this draft's inputs.
    fn stored_choices(&self, now: &Snapshot) -> BTreeMap<String, Choice> {
        let key = now.key();
        let read = |row| match inputs::target(row, &key) {
            None => Choice::Leave,
            Some(name) => self
                .entries()
                .iter()
                .find(|e| e.name == name)
                .map_or_else(|| Choice::Missing(name.into()), |e| Choice::Entry(e.key)),
        };
        now.uses()
            .into_iter()
            .map(|row| (activity_id(row), read(row)))
            .collect()
    }
    pub fn editable(&self) -> bool {
        self.saved.supported && self.saved.admin
    }
    /// The Hub keeps a name and a command for each input.
    pub fn listed(&self) -> bool {
        self.saved.shape == Shape::Listed
    }
    /// A listed command has no delay of its own.
    pub fn uses_step(&self) -> bool {
        !(self.listed() && self.method == Some(Method::Direct))
    }
    pub fn entries(&self) -> &[Entry] {
        match self.method {
            None => &[],
            Some(Method::Direct) => &self.direct,
            Some(_) => &self.menu,
        }
    }
    fn entries_mut(&mut self) -> &mut Vec<Entry> {
        if self.method == Some(Method::Direct) {
            &mut self.direct
        } else {
            &mut self.menu
        }
    }
    fn push(&mut self, name: String, command: Option<String>) {
        self.last += 1;
        let key = self.last;
        self.entries_mut().push(Entry { key, name, command });
    }
    pub fn set_method(&mut self, method: Option<Method>) {
        self.method = method;
        if self.listed() && self.entries().is_empty() {
            // One list on the Hub, so what it has carries over.
            match method {
                Some(Method::Direct) => {
                    let ready = self.menu.iter().filter(|e| e.command.is_some());
                    self.direct = ready.cloned().collect();
                }
                Some(_) => self.menu = self.direct.clone(),
                None => {}
            }
        }
        for slot in method.map_or(&[][..], Slot::for_method) {
            if !slot.optional() && self.command(*slot).is_none() {
                let found = inputs::suggest(&self.saved.device, slot.key());
                self.set_command(*slot, found);
            }
        }
    }
    pub fn command(&self, slot: Slot) -> Option<&str> {
        match slot {
            Slot::Open => &self.open,
            Slot::Next => &self.next,
            Slot::Previous => &self.previous,
            Slot::Confirm => &self.confirm,
            Slot::Cycle => &self.cycle,
        }
        .as_deref()
    }
    pub fn set_command(&mut self, slot: Slot, name: Option<String>) {
        *match slot {
            Slot::Open => &mut self.open,
            Slot::Next => &mut self.next,
            Slot::Previous => &mut self.previous,
            Slot::Confirm => &mut self.confirm,
            Slot::Cycle => &mut self.cycle,
        } = name;
    }
    fn check_name(&self, name: &str, except: Option<u32>) -> std::result::Result<(), String> {
        if !inputs::valid_name(name) {
            return Err("Name the input using 1 to 63 bytes, without < or >.".into());
        }
        if self
            .entries()
            .iter()
            .any(|e| Some(e.key) != except && e.name.eq_ignore_ascii_case(name))
        {
            return Err(format!("“{name}” is already in the list."));
        }
        Ok(())
    }
    pub fn add(&mut self, name: &str) -> std::result::Result<(), String> {
        let mut name = name.trim();
        let direct = self.method == Some(Method::Direct);
        let command = direct.then(|| name.to_owned());
        let label = inputs::friendly(name);
        if direct && self.has_command(name) {
            return Err(format!("“{name}” is already in the list."));
        }
        if direct && self.listed() && self.check_name(&label, None).is_ok() {
            name = &label;
        }
        self.check_name(name, None)?;
        if self.entries().len() >= inputs::MAX_INPUTS {
            return Err("A device can have up to 32 inputs.".into());
        }
        if let Some(command) = &command {
            inputs::check_command(&self.saved.device, command)?;
        }
        self.push(name.into(), command);
        Ok(())
    }
    pub fn has_command(&self, command: &str) -> bool {
        let is = |c: &String| c.eq_ignore_ascii_case(command);
        self.entries()
            .iter()
            .any(|e| e.command.as_ref().is_some_and(is))
    }
    pub fn rename(&mut self, key: u32, name: &str) -> std::result::Result<(), String> {
        let name = name.trim();
        self.check_name(name, Some(key))?;
        if let Some(e) = self.entries_mut().iter_mut().find(|e| e.key == key) {
            e.name = name.into();
        }
        Ok(())
    }
    pub fn remove(&mut self, key: u32) {
        self.entries_mut().retain(|e| e.key != key);
    }
    pub fn shift(&mut self, key: u32, by: isize) {
        let list = self.entries_mut();
        if let Some(from) = list.iter().position(|e| e.key == key) {
            if let Some(to) = from.checked_add_signed(by).filter(|i| *i < list.len()) {
                list.swap(from, to);
            }
        }
    }
    /// Unused names worth offering. Never added without a click.
    pub fn suggestions(&self) -> Vec<String> {
        let discrete: Vec<_> = inputs::usable(&self.saved.device)
            .into_iter()
            .filter(|c| inputs::looks_direct(c))
            .collect();
        let names: Vec<_> = if self.method == Some(Method::Direct) {
            discrete
        } else {
            discrete
                .iter()
                .map(|c| inputs::friendly(c))
                .chain(["TV", "HDMI 1", "HDMI 2", "HDMI 3", "HDMI 4"].map(str::to_owned))
                .collect()
        };
        let mut out: Vec<String> = Vec::new();
        for name in names {
            let free = if self.method == Some(Method::Direct) {
                !self.has_command(&name)
            } else {
                self.check_name(&name, None).is_ok()
            };
            if free && !out.iter().any(|o| o.eq_ignore_ascii_case(&name)) {
                out.push(name);
            }
        }
        out
    }

    pub fn profile(&self) -> Value {
        let Some(method) = self.method else {
            return Value::Null;
        };
        let old = self.saved.saved();
        let same = Method::read(old) == Some(method);
        let input = |e: &Entry| match &e.command {
            _ if !self.listed() => json!(e.name),
            Some(command) => json!({"name":e.name,"command":command}),
            None => json!({"name":e.name}),
        };
        let list: Vec<_> = self.entries().iter().map(input).collect();
        let mut p = json!({"mode":method.key(),"inputs":list});
        for slot in Slot::for_method(method) {
            if let Some(name) = self.command(*slot) {
                p[if *slot == Slot::Cycle {
                    "next"
                } else {
                    slot.key()
                }] = json!(name);
            }
        }
        for (key, typed, default, used) in [
            (
                "menuDelayMs",
                &self.menu_ms,
                inputs::MENU_DELAY,
                method.menu(),
            ),
            (
                "stepDelayMs",
                &self.step_ms,
                inputs::STEP_DELAY,
                self.uses_step(),
            ),
        ] {
            if !used {
                // Valid but unused on the Hub. Keep it, so nothing looks edited.
                if same && !old[key].is_null() {
                    p[key] = old[key].clone();
                }
                continue;
            }
            let ms = typed.trim().parse().unwrap_or(-1);
            if !same || !old[key].is_null() || ms != default {
                p[key] = json!(ms);
            }
        }
        p
    }
    pub fn profile_changed(&self) -> bool {
        self.profile() != *self.saved.saved()
    }
    pub fn issues(&self) -> Vec<String> {
        let Some(method) = self.method else {
            return vec![];
        };
        let mut list = Vec::new();
        let least = if method == Method::Direct { 1 } else { 2 };
        if self.entries().len() < least {
            list.push(if least == 1 {
                "Add at least one input command.".into()
            } else {
                "Add every input in the order the device shows them. You need at least two.".into()
            });
        }
        for slot in Slot::for_method(method) {
            if !slot.optional() && self.command(*slot).is_none() {
                list.push(format!("Choose a command for “{}”.", slot.label()));
            }
        }
        let p = self.profile();
        list.extend(inputs::check_profile(&self.saved.device, &p));
        if method == Method::Current && self.next.is_some() && self.next == self.previous {
            list.push("Use different commands for the next and previous items.".into());
        }
        for (label, ms, used) in [
            ("menu", &self.menu_ms, method.menu()),
            ("step", &self.step_ms, self.uses_step()),
        ] {
            if used
                && !ms
                    .trim()
                    .parse::<i64>()
                    .is_ok_and(|n| inputs::DELAYS.contains(&n))
            {
                list.push(format!("Set the {label} delay between 100 and 5000 ms."));
            }
        }
        if list.is_empty() && !inputs::valid_profile(&p) {
            list.push("The Hub can’t store these settings. Check the names and commands.".into());
        }
        list
    }

    pub fn choice(&self, activity: &str) -> Choice {
        let choice = self.choices.get(activity).cloned().unwrap_or(Choice::Leave);
        match &choice {
            Choice::Entry(key) if !self.entries().iter().any(|e| e.key == *key) => Choice::Leave,
            Choice::Missing(name) => self
                .entries()
                .iter()
                .find(|e| e.name == *name)
                .map_or(choice.clone(), |e| Choice::Entry(e.key)),
            _ => choice,
        }
    }
    pub fn choose(&mut self, activity: &str, choice: Choice) -> std::result::Result<(), String> {
        if choice != Choice::Leave {
            let key = self.saved.key();
            let mut row = self
                .saved
                .activities
                .iter()
                .find(|a| activity_id(a) == activity)
                .cloned()
                .ok_or(STALE)?;
            inputs::set_target(&mut row, &key, Some("input"))?;
        }
        self.choices.insert(activity.into(), choice);
        Ok(())
    }
    fn before(&self, row: &Value) -> Option<String> {
        inputs::target(row, &self.saved.key()).map(str::to_owned)
    }
    /// What an activity asks for once this draft is saved.
    pub fn wanted(&self, row: &Value) -> Option<String> {
        if self.method.is_none() {
            // Turning switching off clears the requests. A device that never
            // had a profile keeps whatever another app stored.
            return self.before(row).filter(|_| !self.configured);
        }
        match self.choice(&activity_id(row)) {
            Choice::Leave => None,
            Choice::Entry(key) => self
                .entries()
                .iter()
                .find(|e| e.key == key)
                .map(|e| e.name.clone()),
            Choice::Missing(name) => Some(name),
        }
    }
    pub fn changes(&self) -> Vec<(String, Option<String>)> {
        self.saved
            .uses()
            .into_iter()
            .filter(|row| self.before(row) != self.wanted(row))
            .map(|row| (activity_id(row), self.wanted(row)))
            .collect()
    }
    /// Activities whose input disappears as a side effect of this draft.
    pub fn dropped(&self) -> Vec<String> {
        self.saved
            .uses()
            .into_iter()
            .filter(|row| {
                let chosen = self.choices.get(&activity_id(row));
                self.before(row).is_some()
                    && self.wanted(row).is_none()
                    && !matches!(chosen, None | Some(Choice::Leave))
            })
            .map(|row| model::text(row, "name").to_owned())
            .collect()
    }
    pub fn dirty(&self) -> bool {
        self.profile_changed() || !self.changes().is_empty()
    }
    pub fn ready(&self) -> bool {
        self.editable() && self.dirty() && (!self.profile_changed() || self.issues().is_empty())
    }
    /// Keep the edits but compare them with what the Hub has now. Activities
    /// that weren't edited follow the Hub, so another app's change survives.
    fn rebase(&mut self, now: Snapshot) {
        let mut choices = self.stored_choices(&now);
        for (id, _) in self.changes() {
            if let (Some(choice), Some(edited)) = (choices.get_mut(&id), self.choices.get(&id)) {
                *choice = edited.clone();
            }
        }
        self.choices = choices;
        self.configured |= !now.saved().is_null();
        self.saved = now;
    }

    pub fn save(&self, link: &Link) -> Report {
        match self.write(link) {
            Ok(()) => match Snapshot::read(link, &self.saved.key()) {
                Ok(now) if now.unit == self.saved.unit && now.admin => Report::Saved(now),
                _ => Report::Uncertain(LOST.into()),
            },
            Err(Stop::Stale(m)) => Report::Stale(m),
            Err(Stop::Uncertain) => Report::Uncertain(LOST.into()),
            Err(Stop::Rejected(m)) => Report::Rejected(m),
            Err(Stop::Partial(m)) => match Snapshot::read(link, &self.saved.key()) {
                Ok(now) if now.unit == self.saved.unit => Report::Partial(m, now),
                _ => Report::Uncertain(LOST.into()),
            },
        }
    }
    fn write(&self, link: &Link) -> std::result::Result<(), Stop> {
        let key = self.saved.key();
        let now = Snapshot::read(link, &key).map_err(Stop::Rejected)?;
        if now.unit != self.saved.unit {
            return Err(Stop::Stale(DIFFERENT.into()));
        }
        if !now.supported {
            return Err(Stop::Rejected(inputs::UNSUPPORTED.into()));
        }
        if !now.admin {
            return Err(Stop::Rejected(inputs::READ_ONLY.into()));
        }
        if !self.saved.same_device(&now) || !self.saved.same_targets(&now) {
            return Err(Stop::Stale(STALE.into()));
        }
        if !self.ready() {
            return Err(Stop::Rejected(
                self.issues()
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| "There’s nothing to save.".into()),
            ));
        }
        let changes = self.changes();
        // Check every activity before the first write, so a conflict found
        // now leaves the Hub exactly as it was.
        let find = |rows: &[Value], id: &str| rows.iter().find(|a| activity_id(a) == id).cloned();
        for (id, _) in &changes {
            let same = find(&self.saved.activities, id)
                .zip(find(&now.activities, id))
                .is_some_and(|(a, b)| same_activity(&a, &b));
            if !same {
                return Err(Stop::Stale(STALE.into()));
            }
        }
        let mut written = false;
        if self.profile_changed() {
            let wanted = self.profile();
            let mut body = inputs::save_body(&wanted, now.shape);
            body["deviceId"] = json!(key);
            let sent = link.write("device-save", body);
            let seen = device(link, &key)
                .ok()
                .flatten()
                .map(|d| inputs::settings(&d, now.shape));
            match (sent, seen) {
                (_, Some(p)) if p == wanted => written = true,
                (Err(m), Some(p)) if p == *self.saved.saved() => return Err(Stop::Rejected(m)),
                _ => return Err(Stop::Uncertain),
            }
        }
        for (id, input) in &changes {
            let reject = |message: String, name: &str| {
                if written {
                    Stop::Partial(format!("Some changes were saved, but not the input for “{name}”. {message} Review the remaining changes and save again."))
                } else {
                    Stop::Rejected(message)
                }
            };
            let before = find(&self.saved.activities, id).ok_or(Stop::Uncertain)?;
            let name = model::text(&before, "name").to_owned();
            let rows = activities(link).map_err(|m| reject(m, &name))?;
            let Some(latest) = find(&rows, id).filter(|row| same_activity(row, &before)) else {
                return Err(if written {
                    reject("This activity changed on the Hub.".into(), &name)
                } else {
                    Stop::Stale(STALE.into())
                });
            };
            let mut body = latest.clone();
            inputs::set_target(&mut body, &key, input.as_deref())
                .map_err(|m| reject(m.into(), &name))?;
            let sent = link.write("activity-save", body.clone());
            let seen = activities(link).ok().and_then(|rows| find(&rows, id));
            match (sent, seen) {
                (_, Some(row)) if inputs::same_targets(&row, &body) => written = true,
                (Err(m), Some(row)) if inputs::same_targets(&row, &latest) => {
                    return Err(reject(m, &name))
                }
                _ => return Err(Stop::Uncertain),
            }
        }
        Ok(())
    }
    /// After a lost reply. Only reads.
    pub fn check(&self, link: &Link) -> Result<Report> {
        let now = Snapshot::read(link, &self.saved.key())?;
        if now.unit != self.saved.unit {
            return Ok(Report::Stale(DIFFERENT.into()));
        }
        let wanted = self.profile();
        let current = now.saved().clone();
        if now.shape != self.saved.shape {
            return Ok(Report::Stale(STALE.into()));
        }
        let known = current == wanted || current == *self.saved.saved();
        let mut left = self.clone();
        left.rebase(now.clone());
        Ok(if known && !left.dirty() {
            Report::Saved(now)
        } else if known && inputs::commands(&self.saved.device).eq(inputs::commands(&now.device)) {
            Report::Partial(
                "The Hub doesn’t have all of your changes yet. Review them and save again.".into(),
                now,
            )
        } else {
            Report::Stale(STALE.into())
        })
    }
}
enum Stop {
    Stale(String),
    Rejected(String),
    Partial(String),
    Uncertain,
}
#[derive(Debug)]
pub enum Report {
    Saved(Snapshot),
    Partial(String, Snapshot),
    Rejected(String),
    Stale(String),
    Uncertain(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gate {
    Open,
    Stale,
    Uncertain,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Exit {
    Back,
    Close,
    Area(Area),
}
/// One open list at a time keeps long command sets out of the way.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Picker {
    Method,
    Command(Slot),
    Direct,
    Activity(String),
}
pub struct Editor {
    pub form: Form,
    pub gate: Gate,
    pub picker: Option<Picker>,
    pub renaming: Option<u32>,
    pub leaving: Option<Exit>,
    /// Opened from a device or activity page, so Back returns there.
    pub linked: bool,
    pub add: Entity<TextField>,
    pub rename: Entity<TextField>,
    pub menu_ms: Entity<TextField>,
    pub step_ms: Entity<TextField>,
}
impl Editor {
    fn new(snapshot: Snapshot, linked: bool, cx: &mut Context<Panel>) -> Self {
        let form = Form::new(snapshot);
        let field =
            |label: &'static str, hint: &'static str, text: &str, cx: &mut Context<Panel>| {
                let field = cx.new(|cx| TextField::new(label, hint, cx));
                field.update(cx, |f, cx| f.set_text(text, cx));
                field
            };
        let editor = Self {
            add: field("New input name", "Input name, like HDMI 1", "", cx),
            rename: field("Input name", "Input name", "", cx),
            menu_ms: field("Menu delay in milliseconds", "600", &form.menu_ms, cx),
            step_ms: field("Step delay in milliseconds", "250", &form.step_ms, cx),
            form,
            gate: Gate::Open,
            picker: None,
            renaming: None,
            leaving: None,
            linked,
        };
        for field in [
            &editor.add,
            &editor.rename,
            &editor.menu_ms,
            &editor.step_ms,
        ] {
            cx.observe(field, |panel: &mut Panel, _, cx| panel.read_delays(cx))
                .detach();
        }
        editor
    }
    pub fn use_method(&mut self, method: Option<Method>, cx: &mut Context<Panel>) {
        if self.form.method != method {
            self.form.set_method(method);
            self.picker = None;
            self.renaming = None;
            self.add.update(cx, |f, cx| f.set_text("", cx));
        }
    }
    /// Typed text that isn't part of the draft yet.
    pub fn unfinished(&self, cx: &gpui::App) -> Option<&'static str> {
        if self.renaming.is_some() {
            Some("Finish or cancel renaming the input first.")
        } else if self.form.method.is_some() && !self.add.read(cx).text().trim().is_empty() {
            Some("Add the input you typed, or clear its name.")
        } else {
            None
        }
    }
}

impl Panel {
    /// Open the input settings of one device from outside the equipment list.
    pub fn inputs(
        link: Link,
        setup: bool,
        hub: String,
        device: String,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut panel = Self::empty(link, Area::Devices, setup, hub, cx);
        panel.switching(device, true, cx);
        panel
    }
    pub(super) fn switching(&mut self, device: String, linked: bool, cx: &mut Context<Self>) {
        self.work(
            "Reading input settings…",
            cx,
            move |link| Snapshot::read(&link, &device),
            move |s, snapshot, cx| {
                let editor = Editor::new(snapshot, linked, cx);
                s.go(Screen::Switching(Box::new(editor)), cx)
            },
        )
    }
    fn read_delays(&mut self, cx: &mut Context<Self>) {
        if let Screen::Switching(e) = &mut self.screen {
            e.form.menu_ms = e.menu_ms.read(cx).text().to_owned();
            e.form.step_ms = e.step_ms.read(cx).text().to_owned();
            cx.notify()
        }
    }
    pub(super) fn switching_edit(
        &mut self,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&mut Editor, &mut Context<Self>) -> std::result::Result<(), String>,
    ) {
        if self.busy.is_some() {
            return;
        }
        if let Screen::Switching(e) = &mut self.screen {
            if e.gate == Gate::Open && e.form.editable() {
                self.problem = edit(e, cx).err();
                self.notice = None;
                cx.notify()
            }
        }
    }
    /// Leave now, or ask first when the draft would be lost.
    pub(super) fn leave(&mut self, exit: Exit, cx: &mut Context<Self>) {
        if let Screen::Switching(e) = &mut self.screen {
            let typed = e.unfinished(cx).is_some();
            if e.gate == Gate::Open && (e.form.dirty() || typed) {
                e.leaving = Some(exit);
                self.problem = None;
                cx.notify();
                return;
            }
        }
        self.discard(exit, cx)
    }
    pub(super) fn discard(&mut self, exit: Exit, cx: &mut Context<Self>) {
        let linked = matches!(&self.screen, Screen::Switching(e) if e.linked);
        match exit {
            Exit::Close => cx.emit(Event::Close),
            Exit::Back if linked => cx.emit(Event::Close),
            Exit::Area(area) => {
                self.area = area;
                self.overview_again(cx)
            }
            Exit::Back => self.overview_again(cx),
        }
    }
    fn overview_again(&mut self, cx: &mut Context<Self>) {
        self.go(Screen::Overview, cx);
        if self.devices.is_none() {
            self.reload(cx)
        }
    }
    pub(super) fn save_switching(&mut self, cx: &mut Context<Self>) {
        let Screen::Switching(e) = &mut self.screen else {
            return;
        };
        if self.busy.is_some() || e.gate != Gate::Open {
            return;
        }
        if let Some(message) = e.unfinished(cx) {
            self.problem = Some(message.into());
            cx.notify();
            return;
        }
        if !e.form.ready() {
            return;
        }
        let form = e.form.clone();
        // A new login or Hub can replace this panel while the request runs.
        // Until the reply arrives the draft must not look editable.
        e.gate = Gate::Uncertain;
        self.changed = true;
        self.work(
            "Saving and checking input settings…",
            cx,
            move |link| Ok(form.save(&link)),
            |s, report, cx| s.reported(report, cx),
        );
    }
    pub(super) fn check_switching(&mut self, cx: &mut Context<Self>) {
        let Screen::Switching(e) = &self.screen else {
            return;
        };
        if e.gate != Gate::Uncertain {
            return;
        }
        let form = e.form.clone();
        self.work(
            "Reading input settings…",
            cx,
            move |link| form.check(&link),
            |s, report, cx| s.reported(report, cx),
        );
    }
    pub(super) fn reload_switching(&mut self, cx: &mut Context<Self>) {
        if let Screen::Switching(e) = &self.screen {
            let (key, linked) = (e.form.saved.key(), e.linked);
            self.switching(key, linked, cx)
        }
    }
    fn reported(&mut self, report: Report, cx: &mut Context<Self>) {
        let Screen::Switching(e) = &self.screen else {
            return;
        };
        let linked = e.linked;
        let mut latest = None;
        let (gate, problem) = match report {
            Report::Saved(now) => {
                self.refresh_row(&now.device);
                let notice = if now.estimate == Estimate::Unknown {
                    "Saved and verified. Set the current input below so the Hub knows where to start."
                } else {
                    "Saved and verified. No commands were sent."
                };
                let editor = Editor::new(now, linked, cx);
                self.go(Screen::Switching(Box::new(editor)), cx);
                self.notice = Some(notice.into());
                return;
            }
            Report::Partial(m, now) => {
                self.refresh_row(&now.device);
                latest = Some(now);
                (Gate::Open, m)
            }
            Report::Rejected(m) => (Gate::Open, m),
            Report::Stale(m) => (Gate::Stale, m),
            Report::Uncertain(m) => (Gate::Uncertain, m),
        };
        if gate != Gate::Open {
            // The device list is out of date too. Read it again on the way out.
            self.devices = None;
        }
        if let Screen::Switching(e) = &mut self.screen {
            if let Some(now) = latest {
                e.form.rebase(now);
            }
            e.gate = gate;
        }
        self.problem = Some(problem);
        cx.notify()
    }
    fn refresh_row(&mut self, device: &Value) {
        let key = io::id(device);
        let mut rows = self.devices.iter_mut().flatten();
        if let Some(row) = rows.find(|row| key.is_ok() && io::id(row) == key) {
            *row = device.clone();
        }
    }
    pub(super) fn sync_input(&mut self, input: Option<String>, cx: &mut Context<Self>) {
        let Screen::Switching(e) = &self.screen else {
            return;
        };
        if e.gate != Gate::Open || !e.form.editable() || e.form.profile_changed() {
            return;
        }
        let seen = e.form.saved.clone();
        self.notice = None;
        self.work(
            "Updating the Hub’s record…",
            cx,
            move |link| Ok(sync(&link, &seen, input.as_deref())),
            |s, result, cx| {
                let estimate = match result {
                    Ok(estimate) => estimate,
                    Err(message) if message == STALE => {
                        return s.reported(Report::Stale(message), cx)
                    }
                    Err(message) => {
                        s.problem = Some(message);
                        return;
                    }
                };
                if let Screen::Switching(e) = &mut s.screen {
                    s.notice = Some(match &estimate {
                        Estimate::At(input) => {
                            format!("The Hub now expects {input} on screen. No commands were sent.")
                        }
                        _ => {
                            "The current input is marked as unknown. No commands were sent.".into()
                        }
                    });
                    e.form.saved.estimate = estimate;
                }
                cx.notify()
            },
        );
    }
}

#[cfg(test)]
#[path = "switching_tests.rs"]
mod tests;
