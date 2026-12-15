//! Local drafts for standalone IR handsets. No Hub or USB session.
use super::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
const BUTTONS: &[&str] = &[
    "Volume Up",
    "Volume Down",
    "Mute",
    "Channel Up",
    "Channel Down",
    "Previous Channel",
    "Direction Up",
    "Direction Left",
    "Select",
    "Direction Right",
    "Direction Down",
    "Menu",
    "Exit",
    "Guide",
    "Info",
    "Play",
    "Pause",
    "Stop",
    "Rewind",
    "Fast Forward",
    "Record",
    "Skip Back",
    "Skip Forward",
    "Red",
    "Green",
    "Yellow",
    "Blue",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
    "0",
    "Enter",
];
#[derive(Clone, Serialize, Deserialize)]
enum Model {
    Harmony350,
    Harmony650,
}
impl Model {
    fn label(&self) -> &'static str {
        match self {
            Self::Harmony350 => "Harmony 350",
            Self::Harmony650 => "Harmony 650",
        }
    }
    fn slot(&self, i: usize) -> String {
        match self {
            Self::Harmony350 => {
                format!("Key {} · {}", i % 4 + 1, if i < 4 { "tap" } else { "hold" })
            }
            Self::Harmony650 => format!("Device {}", i + 1),
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
struct Device {
    brand: String,
    model: String,
    archive_id: u64,
    commands: BTreeMap<String, String>,
    bindings: BTreeMap<String, String>,
}
impl Device {
    fn from_archive(archive_id: u64, p: Profile) -> Self {
        let commands = p
            .commands
            .iter()
            .map(|v| {
                (
                    v["name"].as_str().unwrap().to_owned(),
                    v["raw"].as_str().unwrap().to_owned(),
                )
            })
            .collect();
        Self {
            archive_id,
            brand: p.brand,
            model: p.model,
            commands,
            bindings: BTreeMap::new(),
        }
    }
    fn suggest(&mut self) {
        for &key in BUTTONS {
            let normalized = archive::search_key(key);
            let mut names = self
                .commands
                .keys()
                .filter(|name| archive::search_key(name) == normalized);
            if let Some(name) = names.next() {
                if names.next().is_none() {
                    self.bindings
                        .entry(key.into())
                        .or_insert_with(|| name.clone());
                }
            }
        }
    }
    fn valid(&self) -> bool {
        archive::clean(&self.brand)
            && archive::clean(&self.model)
            && !self.commands.is_empty()
            && self
                .commands
                .iter()
                .all(|(k, v)| archive::clean(k) && archive::pronto(v).is_some())
            && self
                .bindings
                .iter()
                .all(|(k, v)| BUTTONS.contains(&k.as_str()) && self.commands.contains_key(v))
    }
}
#[derive(Clone, Serialize, Deserialize)]
struct Draft {
    name: String,
    model: Model,
    devices: [Option<Device>; 8],
}
#[derive(Clone, Serialize, Deserialize)]
struct Library {
    version: u8,
    remotes: Vec<Draft>,
}
const INVALID_FILE: &str = "Couldn’t open these drafts. The original file has been preserved.";
const SAVE_ERROR: &str = "Couldn’t save changes. Check available space and folder permissions.";
impl Library {
    fn empty() -> Self {
        Self {
            version: 1,
            remotes: vec![],
        }
    }
    fn load(path: &Path) -> Result<Self> {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::empty()),
            Err(_) => return Err(INVALID_FILE.into()),
        };
        let lib: Self = serde_json::from_slice(&bytes).map_err(|_| INVALID_FILE)?;
        if lib.version != 1
            || lib
                .remotes
                .iter()
                .any(|r| !archive::clean(&r.name) || r.devices.iter().flatten().any(|d| !d.valid()))
        {
            return Err(INVALID_FILE.into());
        }
        Ok(lib)
    }
    // Hold a separate file handle because atomic saves replace the draft itself.
    fn lock(path: &Path) -> Result<fs::File> {
        fs::create_dir_all(path.parent().ok_or(SAVE_ERROR)?).map_err(|_| SAVE_ERROR)?;
        let file = fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path.with_extension("lock"))
            .map_err(|_| SAVE_ERROR)?;
        file.try_lock()
            .map_err(|_| "Close the other IR editor or Setup window, then reopen this editor.")?;
        Ok(file)
    }
    fn save(&self, path: &Path) -> Result<()> {
        let folder = path.parent().ok_or(SAVE_ERROR)?;
        fs::create_dir_all(folder).map_err(|_| SAVE_ERROR)?;
        let mut file = tempfile::NamedTempFile::new_in(folder).map_err(|_| SAVE_ERROR)?;
        serde_json::to_writer(&mut file, self).map_err(|_| SAVE_ERROR)?;
        file.as_file().sync_all().map_err(|_| SAVE_ERROR)?;
        file.persist(path).map_err(|_| SAVE_ERROR)?;
        Ok(())
    }
}
enum Page {
    Home,
    Remote(usize),
    Review(usize),
    Keys(usize, usize),
    Commands(usize, usize, &'static str),
    Browse(usize, usize, Option<Item>, Vec<Item>),
    Remove(usize, Option<usize>),
}
pub struct CloseStandalone;
pub struct Standalone {
    library: Library,
    _lock: Option<fs::File>,
    embedded: bool,
    undo: Option<Library>,
    path: Option<PathBuf>,
    demo: bool,
    page: Page,
    field: Entity<TextField>,
    error: Option<String>,
    busy: bool,
    blocked: bool,
    limit: usize,
}
impl EventEmitter<CloseStandalone> for Standalone {}
impl Standalone {
    pub fn editor(cx: &mut Context<Self>) -> Self {
        let mut editor = Self::new(false, cx);
        editor.embedded = false;
        editor
    }
    pub fn new(demo: bool, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| TextField::new("Name or search", "Type here…", cx));
        cx.observe(&field, |s, _, cx| {
            s.limit = 40;
            cx.notify()
        })
        .detach();
        let path = if demo {
            None
        } else {
            std::env::var_os(if cfg!(windows) {
                "LOCALAPPDATA"
            } else {
                "HOME"
            })
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .map(|p| {
                p.join(if cfg!(windows) {
                    "Harmony-NG"
                } else {
                    ".harmony-ng"
                })
                .join("standalone-ir.json")
            })
        };
        let mut lock = None;
        let loaded = if demo {
            Ok(Library::empty())
        } else {
            path.as_deref()
                .ok_or_else(|| "No local profile directory available.".to_owned())
                .and_then(|p| {
                    lock = Some(Library::lock(p)?);
                    Library::load(p)
                })
        };
        let blocked = loaded.is_err();
        let error = loaded.as_ref().err().cloned();
        Self {
            library: loaded.unwrap_or_else(|_| Library::empty()),
            _lock: lock,
            embedded: true,
            undo: None,
            path,
            demo,
            page: Page::Home,
            field,
            error,
            blocked,
            busy: false,
            limit: 40,
        }
    }
    fn go(&mut self, page: Page, cx: &mut Context<Self>) {
        let value = match &page {
            Page::Remote(i) => self.library.remotes[*i].name.as_str(),
            _ => "",
        };
        self.field.update(cx, |f, cx| f.set_text(value, cx));
        self.page = page;
        self.limit = 40;
        self.error = None;
        cx.notify()
    }
    fn change(&mut self, next: Page, cx: &mut Context<Self>, edit: impl FnOnce(&mut Vec<Draft>)) {
        let mut updated = self.library.clone();
        edit(&mut updated.remotes);
        if let Some(path) = &self.path {
            if let Err(e) = updated.save(path) {
                self.error = Some(e);
                cx.notify();
                return;
            }
        }
        self.undo = Some(std::mem::replace(&mut self.library, updated));
        self.go(next, cx)
    }
    fn name(&mut self, cx: &mut Context<Self>) -> Option<String> {
        let name = self.field.read(cx).text().trim();
        if archive::clean(name) {
            Some(name.to_owned())
        } else {
            self.error = Some("Enter a remote name up to 96 bytes without angle brackets.".into());
            cx.notify();
            None
        }
    }
    fn fetch<T: Send + 'static>(
        &mut self,
        cx: &mut Context<Self>,
        work: impl FnOnce(bool) -> Result<T> + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        self.busy = true;
        self.error = None;
        cx.notify();
        let demo = self.demo;
        cx.spawn(async move |panel, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { work(demo) })
                .await;
            let _ = panel.update(cx, |s, cx| {
                s.busy = false;
                match result {
                    Ok(v) => done(s, v, cx),
                    Err(e) => s.error = Some(e),
                }
                cx.notify()
            });
        })
        .detach();
    }
    fn browse(&mut self, r: usize, d: usize, brand: Option<Item>, cx: &mut Context<Self>) {
        let selected = brand.clone();
        self.fetch(
            cx,
            move |demo| archive::browse(brand.as_ref(), demo),
            move |s, list, cx| s.go(Page::Browse(r, d, selected, list), cx),
        )
    }
    fn button(
        &self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        active: bool,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let label = label.into();
        div()
            .id(ElementId::Name(id.into()))
            .role(Role::Button)
            .aria_label(label.clone())
            .px_3()
            .py_2()
            .rounded(px(10.))
            .text_size(px(14.))
            .flex_none()
            .bg(if active {
                theme::primary_container()
            } else {
                theme::key_raised()
            })
            .when(!self.busy, |v| {
                v.focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .hover(|v| v.bg(theme::primary()).text_color(theme::on_primary()))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if !s.busy {
                            act(s, cx)
                        }
                    }))
            })
            .child(label)
            .into_any_element()
    }
}

impl Render for Standalone {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut content = col().gap_4();
        let query = archive::search_key(self.field.read(cx).text());
        let mut more = false;
        let mut header = row()
            .when(self.embedded, |v| {
                v.child(self.button("close", "‹ Setup", false, cx, |_, cx| {
                    cx.emit(CloseStandalone)
                }))
            })
            .child(title("Harmony 350 & 650"))
            .child(tag("IR editor · Experimental", false))
            .when(self.undo.is_some(), |v| {
                v.child(div().flex_1()).child(self.button(
                    "undo",
                    "Undo last edit",
                    false,
                    cx,
                    |s, cx| {
                        if let Some(previous) = s.undo.as_ref() {
                            if let Some(path) = s.path.as_ref() {
                                if let Err(error) = previous.save(path) {
                                    s.error = Some(error);
                                    cx.notify();
                                    return;
                                }
                            }
                            s.library = s.undo.take().unwrap();
                            s.go(Page::Home, cx);
                        }
                    },
                ))
            });
        if self.busy {
            header = header.child(note("Reading the Harmony IR Archive…"))
        }
        if !self.blocked {
            match &self.page {
                Page::Home => {
                    let mut list = card().child(title("Your remotes"));
                    if self.library.remotes.is_empty() {
                        list =
                            list.child(note("Create a local profile to start assigning commands."))
                    }
                    for (r, remote) in self.library.remotes.iter().enumerate() {
                        list = list.child(
                            row()
                                .child(self.button(
                                    format!("open-{r}"),
                                    remote.name.clone(),
                                    true,
                                    cx,
                                    move |s, cx| s.go(Page::Remote(r), cx),
                                ))
                                .child(note(format!(
                                    "{}   ·   {} of 8 devices",
                                    remote.model.label(),
                                    remote.devices.iter().flatten().count()
                                ))),
                        )
                    }
                    let mut models = row();
                    for model in [Model::Harmony350, Model::Harmony650] {
                        models = models.child(self.button(
                            model.label(),
                            format!("Add {}", model.label()),
                            true,
                            cx,
                            move |s, cx| {
                                if let Some(name) = s.name(cx) {
                                    let r = s.library.remotes.len();
                                    s.change(Page::Remote(r), cx, |v| {
                                        v.push(Draft {
                                            name,
                                            model: model.clone(),
                                            devices: Default::default(),
                                        })
                                    })
                                }
                            },
                        ))
                    }
                    content = content.child(list).child(
                        card()
                            .child(title("New remote"))
                            .child(note("Give it a name, then choose the model."))
                            .child(self.field.clone())
                            .child(models),
                    )
                }
                &Page::Remote(r) => {
                    let remote = &self.library.remotes[r];
                    let home = self.button("home", "‹ All remotes", false, cx, |s, cx| {
                        s.go(Page::Home, cx)
                    });
                    let rename = self.button("rename", "Save name", true, cx, move |s, cx| {
                        if let Some(name) = s.name(cx) {
                            s.change(Page::Remote(r), cx, |v| v[r].name = name)
                        }
                    });
                    let remove = self.button("remove", "Remove remote", false, cx, move |s, cx| {
                        s.go(Page::Remove(r, None), cx)
                    });
                    let review =
                        self.button("review", "Review assignments", true, cx, move |s, cx| {
                            s.go(Page::Review(r), cx)
                        });
                    let count = remote.devices.iter().flatten().count();
                    let hint=match remote.model{
                        Model::Harmony350=>"Use a short press for the first four slots and a long press for the other four.",
                        Model::Harmony650=>"Choose a slot for each device. Screen commands are outside this preview.",
                    };
                    content = content
                        .child(
                            row()
                                .child(home)
                                .child(title(remote.model.label()))
                                .child(div().flex_1())
                                .when(count > 0, |v| v.child(review)),
                        )
                        .child(
                            card()
                                .child(note("Remote name"))
                                .child(self.field.clone())
                                .child(row().child(rename).child(remove)),
                        )
                        .child(
                            row()
                                .child(title("Devices"))
                                .child(tag(format!("{count} of 8"), true)),
                        )
                        .child(note(hint));
                    for (d, slot) in remote.devices.iter().enumerate() {
                        let mut entry = row().child(div().w(px(112.)).child(remote.model.slot(d)));
                        if let Some(device) = slot {
                            entry = entry
                                .child(self.button(
                                    format!("edit-{d}"),
                                    format!("{} {}", device.brand, device.model),
                                    true,
                                    cx,
                                    move |s, cx| s.go(Page::Keys(r, d), cx),
                                ))
                                .child(note(format!("{} mapped", device.bindings.len())))
                                .child(self.button(
                                    format!("remove-{d}"),
                                    "Remove",
                                    false,
                                    cx,
                                    move |s, cx| s.go(Page::Remove(r, Some(d)), cx),
                                ))
                        } else {
                            entry = entry.child(self.button(
                                format!("add-{d}"),
                                "+ Add device",
                                false,
                                cx,
                                move |s, cx| s.browse(r, d, None, cx),
                            ))
                        }
                        content = content.child(entry.p_2().rounded(px(10.)).bg(theme::card()))
                    }
                }
                &Page::Review(r) => {
                    let remote = &self.library.remotes[r];
                    content = content.child(
                        row()
                            .child(self.button(
                                "devices",
                                "‹ Devices",
                                false,
                                cx,
                                move |s, cx| s.go(Page::Remote(r), cx),
                            ))
                            .child(title(remote.name.clone()))
                            .child(note(remote.model.label())),
                    );
                    for (d, slot) in remote.devices.iter().enumerate() {
                        let Some(device) = slot else { continue };
                        let edit = self.button(
                            format!("edit-{d}"),
                            "Edit buttons",
                            false,
                            cx,
                            move |s, cx| s.go(Page::Keys(r, d), cx),
                        );
                        let mut section = card().child(
                            row()
                                .child(tag(remote.model.slot(d), true))
                                .child(title(format!("{} {}", device.brand, device.model)))
                                .child(edit),
                        );
                        if device.bindings.is_empty() {
                            section = section.child(note("No buttons assigned yet."))
                        }
                        for &key in BUTTONS {
                            if let Some(name) = device.bindings.get(key) {
                                section = section
                                    .child(row().child(note(key).w(px(160.))).child(name.clone()));
                            }
                        }
                        content = content.child(section);
                    }
                }
                &Page::Remove(r, d) => {
                    let remote = &self.library.remotes[r];
                    let name = d
                        .map(|i| {
                            let dev = remote.devices[i].as_ref().unwrap();
                            format!("{} {}", dev.brand, dev.model)
                        })
                        .unwrap_or_else(|| remote.name.clone());
                    let cancel = self.button("cancel", "Cancel", false, cx, move |s, cx| {
                        s.go(Page::Remote(r), cx)
                    });
                    let confirm =
                        self.button("confirm", "Remove", true, cx, move |s, cx| match d {
                            Some(d) => s.change(Page::Remote(r), cx, |v| v[r].devices[d] = None),
                            None => s.change(Page::Home, cx, |v| {
                                v.remove(r);
                            }),
                        });
                    content = content.child(
                        card()
                            .child(title(format!("Remove {name}?")))
                            .child(note(
                                "This removes the local configuration and its button assignments.",
                            ))
                            .child(row().child(cancel).child(confirm)),
                    );
                }
                &Page::Browse(r, d, ref brand, ref items) => {
                    let mut nav = row().child(self.button(
                        "return",
                        "‹ Remote",
                        false,
                        cx,
                        move |s, cx| s.go(Page::Remote(r), cx),
                    ));
                    if brand.is_some() {
                        nav = nav.child(self.button(
                            "brands",
                            "All brands",
                            false,
                            cx,
                            move |s, cx| s.browse(r, d, None, cx),
                        ))
                    }
                    content = content
                        .child(nav)
                        .child(title(
                            brand.as_ref().map_or("Choose a brand".to_owned(), |b| {
                                format!("Choose a {} model", b.title)
                            }),
                        ))
                        .child(note("Harmony IR Archive · pickysysadmin"))
                        .child(note("Select a model to save its IR commands."))
                        .child(self.field.clone());
                    let mut results = row();
                    let mut count = 0;
                    for (i, item) in items
                        .iter()
                        .enumerate()
                        .filter(|(_, item)| archive::search_key(&item.title).contains(&query))
                    {
                        if count == self.limit {
                            more = true;
                            break;
                        }
                        count += 1;
                        let item = item.clone();
                        let brand = brand.clone();
                        let label = if brand.is_some() {
                            format!("{} · #{}", item.title, item.number)
                        } else {
                            item.title.clone()
                        };
                        results = results.child(self.button(
                            format!("item-{i}"),
                            label,
                            false,
                            cx,
                            move |s, cx| {
                                if let Some(b) = brand.clone() {
                                    let m = item.clone();
                                    s.fetch(
                                        cx,
                                        move |demo| {
                                            Profile::lookup(&b, &m, demo)
                                                .map(|p| Device::from_archive(m.number, p))
                                        },
                                        move |s, dev, cx| {
                                            s.change(Page::Keys(r, d), cx, |v| {
                                                v[r].devices[d] = Some(dev)
                                            })
                                        },
                                    )
                                } else {
                                    s.browse(r, d, Some(item.clone()), cx)
                                }
                            },
                        ))
                    }
                    if count == 0 {
                        results = results.child(note("No matches. Try a shorter search."))
                    }
                    content = content.child(results)
                }
                &Page::Keys(r, d) => {
                    let remote = &self.library.remotes[r];
                    let device = remote.devices[d].as_ref().unwrap();
                    let back = self.button("back", "‹ Devices", false, cx, move |s, cx| {
                        s.go(Page::Remote(r), cx)
                    });
                    let fill = self.button(
                        "suggest",
                        "Fill matching buttons",
                        true,
                        cx,
                        move |s, cx| {
                            s.change(Page::Keys(r, d), cx, |v| {
                                v[r].devices[d].as_mut().unwrap().suggest()
                            })
                        },
                    );
                    let details = format!(
                        "{} commands   ·   Archive #{}",
                        device.commands.len(),
                        device.archive_id
                    );
                    let mapped = format!(
                        "{} of {} buttons assigned",
                        device.bindings.len(),
                        BUTTONS.len()
                    );
                    content=content.child(row().child(back).child(note(format!("{}   /   {}",remote.name,remote.model.slot(d)))))
                        .child(row().child(title(format!("{} {}",device.brand,device.model))).child(note(details)))
                        .child(row().child(fill).child(tag(mapped,true)))
                        .child(note("Fill keeps your existing choices. Select a button to change or clear its command."));
                    for (label, keys) in [
                        ("Sound and channels", &BUTTONS[..6]),
                        ("Navigation", &BUTTONS[6..15]),
                        ("Playback", &BUTTONS[15..23]),
                        ("Colors and keypad", &BUTTONS[23..]),
                    ] {
                        let mut group = row();
                        for &key in keys {
                            let binding = device.bindings.get(key);
                            group = group.child(self.button(
                                key,
                                format!("{key}  ·  {}", binding.map_or("—", String::as_str)),
                                binding.is_some(),
                                cx,
                                move |s, cx| s.go(Page::Commands(r, d, key), cx),
                            ))
                        }
                        content = content.child(card().child(note(label)).child(group))
                    }
                }
                &Page::Commands(r, d, key) => {
                    let device = self.library.remotes[r].devices[d].as_ref().unwrap();
                    let current = device.bindings.get(key);
                    let mut nav =
                        row().child(self.button("back", "‹ Buttons", false, cx, move |s, cx| {
                            s.go(Page::Keys(r, d), cx)
                        }));
                    if current.is_some() {
                        nav = nav.child(self.button(
                            "clear",
                            "Clear assignment",
                            false,
                            cx,
                            move |s, cx| {
                                s.change(Page::Keys(r, d), cx, |v| {
                                    v[r].devices[d].as_mut().unwrap().bindings.remove(key);
                                })
                            },
                        ))
                    }
                    content = content
                        .child(nav)
                        .child(title(format!("Assign {key}")))
                        .child(note(format!(
                            "{} {}   ·   Current command: {}",
                            device.brand,
                            device.model,
                            current.map_or("None", String::as_str)
                        )))
                        .child(self.field.clone());
                    let mut choices = row();
                    let mut count = 0;
                    for (i, name) in device
                        .commands
                        .keys()
                        .enumerate()
                        .filter(|(_, name)| archive::search_key(name).contains(&query))
                    {
                        if count == self.limit {
                            more = true;
                            break;
                        }
                        count += 1;
                        let selected = current == Some(name);
                        let name = name.clone();
                        choices = choices.child(self.button(
                            format!("command-{i}"),
                            name.clone(),
                            selected,
                            cx,
                            move |s, cx| {
                                s.change(Page::Keys(r, d), cx, |v| {
                                    v[r].devices[d]
                                        .as_mut()
                                        .unwrap()
                                        .bindings
                                        .insert(key.into(), name.clone());
                                })
                            },
                        ))
                    }
                    if count == 0 {
                        choices = choices.child(note("No matching commands."))
                    }
                    content = content.child(choices)
                }
            }
        }
        if more {
            content = content.child(self.button("more", "Show more", false, cx, |s, cx| {
                s.limit += 40;
                cx.notify()
            }))
        }
        col()
            .size_full()
            .bg(theme::canvas())
            .text_color(theme::text())
            .text_size(px(15.))
            .p_5()
            .gap_3()
            .child(header)
            .child(note(if self.demo {
                "Demo data only · Changes disappear when you leave."
            } else {
                "Local drafts only · Changes save on this computer. USB sync is unavailable."
            }))
            .when_some(self.error.clone(), |v, e| {
                v.child(note(e).text_color(theme::error()))
            })
            .child(
                div()
                    .id(match self.page {
                        Page::Home => "home-ir",
                        Page::Remote(_) => "remote-ir",
                        Page::Review(_) => "review-ir",
                        Page::Keys(..) => "keys-ir",
                        Page::Commands(..) => "commands-ir",
                        Page::Browse(_, _, None, _) => "brands-ir",
                        Page::Browse(..) => "models-ir",
                        Page::Remove(..) => "remove-ir",
                    })
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(content.pb_6()),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lock_excludes_other_editors_and_releases_on_close() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("drafts.json");
        let lock = Library::lock(&path).unwrap();
        assert!(Library::lock(&path).is_err());
        drop(lock);
        assert!(Library::lock(&path).is_ok());
    }
    pub(super) fn sample() -> Device {
        let brand = archive::browse(None, true).unwrap().remove(0);
        let model = archive::browse(Some(&brand), true).unwrap().remove(0);
        Device::from_archive(model.number, Profile::lookup(&brand, &model, true).unwrap())
    }
    #[test]
    fn offline_round_trip_and_replace() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("drafts.json");
        let mut lib = Library::load(&path).unwrap();
        for model in [Model::Harmony350, Model::Harmony650] {
            let mut draft = Draft {
                name: model.label().into(),
                model,
                devices: Default::default(),
            };
            draft.devices[7] = Some(sample());
            lib.remotes.push(draft);
        }
        lib.save(&path).unwrap();
        let device = lib.remotes[0].devices[7].as_mut().unwrap();
        device.bindings.insert("Play".into(), "Pause".into());
        device.suggest();
        lib.save(&path).unwrap();
        let loaded = Library::load(&path).unwrap();
        let dev = loaded.remotes[0].devices[7].as_ref().unwrap();
        assert_eq!(dev.bindings["Play"], "Pause");
        assert_eq!(dev.bindings["Volume Up"], "VolumeUp");
        assert_eq!(dev.commands["VolumeUp"], "0000 006D 0001 0000 0010 0020");
        assert!(loaded.remotes[1].devices[7]
            .as_ref()
            .unwrap()
            .bindings
            .is_empty());
    }
    #[test]
    fn rejects_broken_references_and_signals() {
        let mut dev = sample();
        dev.bindings.insert("Play".into(), "Unknown".into());
        assert!(!dev.valid());
        dev.bindings.clear();
        dev.commands.insert("Pause".into(), "invalid".into());
        assert!(!dev.valid());
    }
    #[test]
    fn preserves_unknown_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("drafts.json");
        for raw in ["broken", r#"{"version":2,"remotes":[]}"#] {
            fs::write(&path, raw).unwrap();
            assert!(Library::load(&path).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), raw);
        }
    }
}
#[test]
fn standalone_pages_render_without_hub_or_disk() {
    let mut app = gpui::TestAppContext::single();
    let win = app.add_window(|_, cx| Standalone::new(true, cx));
    app.refresh().unwrap();
    win.update(&mut app, |s, _, cx| {
        assert!(s.path.is_none());
        let mut draft = Draft {
            name: "Living room".into(),
            model: Model::Harmony350,
            devices: Default::default(),
        };
        draft.devices[0] = Some(tests::sample());
        s.change(Page::Remote(0), cx, |v| v.push(draft));
    })
    .unwrap();
    for page in [
        Page::Keys(0, 0),
        Page::Commands(0, 0, "Play"),
        Page::Review(0),
        Page::Browse(0, 1, None, archive::browse(None, true).unwrap()),
        Page::Remove(0, Some(0)),
        Page::Home,
    ] {
        app.refresh().unwrap();
        win.update(&mut app, |s, _, cx| s.go(page, cx)).unwrap();
    }
    app.refresh().unwrap();
}
