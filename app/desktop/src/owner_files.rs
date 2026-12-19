//! In-memory file choices for one USB selection. Never import a key, create a
//! trust record or silently switch back to ~/.ssh after the backup checkpoint.
use super::*;
#[cfg(all(desktop_owner, not(target_os = "android")))]
use hng_core::{hub_ssh, owner_key};
use std::path::Path;
#[cfg(desktop_owner)]
use std::path::PathBuf;

#[cfg(desktop_owner)]
pub(super) mod usb;

#[cfg(desktop_owner)]
pub(super) fn supported(hub: &HubStatus) -> bool {
    hub.standard_stock_hub()
        && matches!(&hub.system,
        System::Stock { version: Some(v), .. } if v == "4.15.600")
}

#[cfg(desktop_owner)]
pub(super) fn issue(hub: &HubStatus) -> Option<&'static str> {
    if !hub.standard_stock_hub() {
        Some("Connect one standard Harmony Hub (skin 97 or 106) with a readable factory ID. Pro 2400 is unsupported.")
    } else if !supported(hub) {
        Some("Setup requires Logitech firmware 4.15.600. Check the firmware in Logitech’s software, then reconnect the Hub.")
    } else {
        None
    }
}

#[cfg(desktop_owner)]
#[derive(Default)]
pub(super) struct Choices {
    expanded: bool,
    // Invalidate an outstanding file dialog on reconnect, even at the same address.
    pub(super) generation: Arc<()>,
    access: Access,
    pub key: Option<PathBuf>,
    pub hosts: Option<PathBuf>,
}

#[cfg(all(desktop_owner, not(target_os = "android")))]
impl Choices {
    pub fn defaults() -> Self {
        Self {
            key: owner_key::ssh_dir()
                .ok()
                .and_then(|dir| owner_key::find(&dir).ok().flatten())
                .map(|k| k.private_path),
            hosts: hub_ssh::known_hosts_file().filter(|p| p.is_file()),
            ..Self::default()
        }
    }
    pub fn management() -> Self {
        let mut choices = Self::defaults();
        if choices.key.is_none() {
            choices.key = owner_key::ssh_dir()
                .ok()
                .and_then(|dir| usb::standard_key(&dir));
        }
        choices
    }
    fn problem(&self) -> Option<&'static str> {
        inspect(self.key.as_deref(), self.hosts.as_deref()).err()
    }
}

// File identity and revision only. The SSH adapter is the only reader of secret bytes.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Revision {
    device: u64,
    inode: u64,
    changed: (i64, i64),
    modified: (i64, i64),
    length: u64,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Files(Revision, Revision);

#[cfg(unix)]
fn revision(path: &Path) -> Option<Revision> {
    use std::os::unix::fs::MetadataExt;
    let m = path.symlink_metadata().ok()?;
    (m.is_file() && m.len() > 0).then(|| Revision {
        device: m.dev(),
        inode: m.ino(),
        changed: (m.ctime(), m.ctime_nsec()),
        modified: (m.mtime(), m.mtime_nsec()),
        length: m.len(),
    })
}

#[cfg(windows)]
fn revision(path: &Path) -> Option<Revision> {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::{
        FileBasicInfo, GetFileInformationByHandle, GetFileInformationByHandleEx,
        BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT,
        FILE_BASIC_INFO, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
    };

    // Query the file itself, without following a link or opening the key for data access.
    let file = std::fs::OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .ok()?;
    let handle = file.as_raw_handle();
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    let mut basic = FILE_BASIC_INFO::default();
    // SAFETY: file owns the live handle for both calls. Each output buffer matches
    // the requested Win32 structure and is inspected only after successful calls.
    let ok = unsafe {
        GetFileInformationByHandle(handle, &mut info) != 0
            && GetFileInformationByHandleEx(
                handle,
                FileBasicInfo,
                (&raw mut basic).cast(),
                std::mem::size_of::<FILE_BASIC_INFO>() as u32,
            ) != 0
    };
    if !ok || info.dwFileAttributes & (FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_DIRECTORY) != 0
    {
        return None;
    }
    let inode = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    let length = (u64::from(info.nFileSizeHigh) << 32) | u64::from(info.nFileSizeLow);
    (inode != 0 && length > 0).then_some(Revision {
        device: info.dwVolumeSerialNumber.into(),
        inode,
        changed: (basic.ChangeTime, 0),
        modified: (basic.LastWriteTime, 0),
        length,
    })
}

fn inspect(key: Option<&Path>, hosts: Option<&Path>) -> Result<Files, &'static str> {
    let key = key.ok_or("Choose the private owner key already accepted by this Hub.")?;
    if key
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pub"))
    {
        return Err("Choose the private key without the .pub extension.");
    }
    #[cfg(windows)]
    if !stock_backup::fixed_drive(key) || hosts.is_some_and(|path| !stock_backup::fixed_drive(path))
    {
        return Err("Use local owner files on a fixed Windows drive. Network and Parallels shared folders are unsupported.");
    }
    let a = revision(key)
        .ok_or("Choose a readable, nonempty private key file, without a symbolic link.")?;
    let b = hosts
        .and_then(revision)
        .ok_or("Choose the existing known_hosts file containing this Hub’s trusted record.")?;
    if (a.device, a.inode) == (b.device, b.inode) {
        return Err("Choose two different files for the private key and trusted hosts.");
    }
    Ok(Files(a, b))
}

pub(super) fn files(key: Option<&Path>, hosts: Option<&Path>) -> Result<Files, install::Stop> {
    inspect(key, hosts).map_err(|reason| {
        install::Stop::new("Check your owner files", reason)
            .with_diagnostic(stock_backup::Diagnostic::OwnerFiles)
    })
}

#[cfg(desktop_owner)]
impl Setup {
    pub(super) fn reset_owner(&mut self, cx: &mut Context<Self>) {
        self.maintain.usb_approval = None;
        self.old_setup = None;
        self.wifi.attempt = Attempt::None;
        self.wifi.changing = false;
        self.wifi.show_password = false;
        self.wifi.open_network = false;
        self.wifi.form_error = None;
        self.wifi.ssid.update(cx, |f, cx| f.set_text("", cx));
        self.wifi.password.update(cx, |f, cx| f.set_text("", cx));
        #[cfg(target_os = "android")]
        self.reset_mobile_owner();
        #[cfg(not(target_os = "android"))]
        {
            self.owner = if self.backend == Backend::Usb
                && (matches!(self.flow, Some(Flow::Update | Flow::Recover))
                    || (self.flow == Some(Flow::Install)
                        && (self.lan_install.is_some() || self.found().is_some_and(supported))))
            {
                if matches!(self.flow, Some(Flow::Update | Flow::Recover)) {
                    Choices::management()
                } else {
                    Choices::defaults()
                }
            } else {
                Choices::default()
            };
            let usb_factory_install = cfg!(factory_install)
                && self.flow == Some(Flow::Install)
                && self.lan_install.is_none();
            self.missing_stock_key =
                self.backend == Backend::Usb && !usb_factory_install && self.owner.problem().is_some();
        }
    }

    pub(super) fn invalidate_check(&mut self) {
        self.maintain.usb_approval = None;
        self.owner.access = Access::Unchecked;
        self.owner.generation = Arc::new(());
    }

    #[cfg(not(target_os = "android"))]
    fn choose_owner(&mut self, key: bool, cx: &mut Context<Self>) {
        if self.backend == Backend::Simulated {
            if key {
                self.owner.key = Some("Example owner key".into());
            } else {
                self.owner.hosts = Some("Example known_hosts".into());
            }
            self.missing_stock_key = self.owner.key.is_none() || self.owner.hosts.is_none();
            cx.notify();
            return;
        }
        let flow = self.flow;
        if !matches!(flow, Some(Flow::Install | Flow::Update | Flow::Recover))
            || (flow != Some(Flow::Install) && self.maintain.looking)
        {
            return;
        }
        let generation = self.owner.generation.clone();
        let choice = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(
                if key {
                    "Use private key"
                } else {
                    "Use trusted hosts"
                }
                .into(),
            ),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = choice.await else {
                return;
            };
            let [path] = paths.as_slice() else {
                return;
            };
            let _ = this.update(cx, |view, cx| {
                if !Arc::ptr_eq(&generation, &view.owner.generation)
                    || view.flow != flow
                    || (flow != Some(Flow::Install) && view.maintain.looking)
                    || view.step != CONNECT
                    || view.backend != Backend::Usb
                {
                    return;
                }
                view.invalidate_check();
                if matches!(flow, Some(Flow::Update | Flow::Recover)) {
                    view.maintain.problem = None;
                }
                if view.lan_install.is_some() {
                    view.lan_stock = None;
                }
                if key {
                    view.owner.key = Some(path.clone())
                } else {
                    view.owner.hosts = Some(path.clone())
                }
                let usb_factory_install = cfg!(factory_install)
                    && view.flow == Some(Flow::Install)
                    && view.lan_install.is_none();
                view.missing_stock_key = !usb_factory_install && view.owner.problem().is_some();
                cx.notify();
            });
        })
        .detach();
    }

    #[cfg(not(target_os = "android"))]
    pub(super) fn owner_controls(&self, cx: &mut Context<Self>) -> AnyElement {
        let demo = self.backend == Backend::Simulated;
        if self.flow == Some(Flow::Install) && self.lan_install.is_none() {
            let Some(hub) = self
                .found()
                .filter(|h| matches!(h.system, System::Stock { .. }))
            else {
                return div().into_any_element();
            };
            #[cfg(factory_install)]
            if self.stock_fw_update_info().is_some() {
                return div().into_any_element();
            }
            if let Some(reason) = issue(hub).filter(|_| !demo) {
                return notice_card(theme::warning(), "Installation unavailable", reason)
                    .into_any_element();
            }
            #[cfg(factory_install)]
            if !demo && !self.owner.expanded {
                return div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(secondary_button(
                        "show-owner-files",
                        "Already set up before? Owner access options",
                        cx,
                        |view, _, cx| {
                            view.owner.expanded = true;
                            cx.notify();
                        },
                    ))
                    .into_any_element();
            }
        }
        let mut rows = div().flex().flex_col().gap_2();
        #[cfg(factory_install)]
        if !demo
            && self.flow == Some(Flow::Install)
            && self.lan_install.is_none()
            && self.owner.expanded
        {
            rows = rows.child(secondary_button(
                "hide-owner-files",
                "Hide owner access options",
                cx,
                |view, _, cx| {
                    view.owner.expanded = false;
                    cx.notify();
                },
            ));
        }
        if !demo && matches!(self.flow, Some(Flow::Update | Flow::Recover)) {
            let usb = maintain::usb_address(self.maintain.address.read(cx).text().trim());
            let ready = self.owner.key.is_some() && (usb || !self.missing_stock_key);
            if ready && !self.owner.expanded {
                let note = if usb && self.maintain.usb_approval.is_some() {
                    "Remembered USB Hub. Setup will recheck its identity."
                } else {
                    "Setup found an owner key on this computer."
                };
                return rows
                    .child(field_label(note))
                    .child(secondary_button(
                        "show-owner-files",
                        "Owner access options",
                        cx,
                        |view, _, cx| {
                            view.owner.expanded = true;
                            cx.notify();
                        },
                    ))
                    .into_any_element();
            }
            if !ready && !self.owner.expanded {
                let (title, help, label, key) = if self.owner.key.is_none() {
                    ("Use the PC that set up this Hub",
                     "Setup couldn’t find the Hub’s owner key. If you saved it on this computer, choose the original private file. Your Hub password is separate.",
                     "Choose owner key…", true)
                } else if self.owner.hosts.is_none() {
                    ("Use USB or choose your saved Hub record",
                     "Connect this Hub directly with a USB data cable and choose Look again. For a network connection, use the trusted hosts file from the original setup.",
                     "Choose trusted hosts…", false)
                } else {
                    (
                        "Check the saved owner files",
                        self.owner
                            .problem()
                            .unwrap_or("Check the original files for this Hub."),
                        "Review files",
                        false,
                    )
                };
                return rows
                    .child(notice_card(theme::warning(), title, help))
                    .child(secondary_button(
                        "missing-owner-file",
                        label,
                        cx,
                        move |view, _, cx| {
                            view.owner.expanded = true;
                            if key || view.owner.hosts.is_none() {
                                view.choose_owner(key, cx);
                            }
                            cx.notify();
                        },
                    ))
                    .into_any_element();
            }
            if ready {
                rows = rows.child(secondary_button(
                    "hide-owner-files",
                    "Hide owner access options",
                    cx,
                    |view, _, cx| {
                        view.owner.expanded = false;
                        cx.notify();
                    },
                ));
            }
            if usb {
                if let Some(saved) = self.maintain.usb_approval.clone() {
                    rows = rows.child(secondary_button(
                        "forget-usb",
                        "Forget this USB Hub",
                        cx,
                        move |view, _, cx| {
                            if view.maintain.usb_approval.as_ref() == Some(&saved) {
                                if saved.forget() {
                                    view.invalidate_check();
                                } else {
                                    view.maintain.problem = Some(install::Stop::new(
                                        "Couldn’t forget USB access",
                                        "Choose Look again and retry.",
                                    ));
                                }
                                cx.notify();
                            }
                        },
                    ));
                }
            }
        }
        for (id, label, key, path) in [
            ("owner-key", "Private key…", true, &self.owner.key),
            ("owner-hosts", "Trusted hosts…", false, &self.owner.hosts),
        ] {
            let name = path
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Choose a file".into());
            rows = rows.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(secondary_button(id, label, cx, move |view, _, cx| {
                        view.choose_owner(key, cx)
                    }))
                    .child(div().flex_1().min_w_0().truncate().child(name)),
            );
        }
        let note = if cfg!(desktop_owner)
            && !demo
            && matches!(self.flow, Some(Flow::Update | Flow::Recover))
            && self.maintain.address.read(cx).text().trim() == "192.168.7.1"
        {
            if self.owner.key.is_some() {
                "Your saved files stay unchanged. Setup checks the USB key again after restart."
            } else {
                "Choose the private owner key for this USB Hub."
            }
        } else if demo {
            "Preview uses example files only. No keys are read."
        } else {
            self.owner
                .problem()
                .unwrap_or(if self.lan_install.is_some() {
                    "Setup will verify owner access against the selected LAN Hub."
                } else if self.flow == Some(Flow::Install) {
                    "Files selected. Access will be checked after Wi-Fi."
                } else {
                    "Setup checks the existing host record and leaves both files unchanged."
                })
        };
        rows.child(
            div()
                .text_size(px(14.))
                .text_color(theme::text_variant())
                .child(note),
        )
        .into_any_element()
    }
}

// Access is established by a read-only, pinned SSH session and a matching
// factory identity. USB alone cannot tell a factory Hub from an authorized one.
#[cfg(desktop_owner)]
#[derive(Default)]
enum Access {
    #[default]
    Unchecked,
    Checking,
    Verified(Files),
    #[cfg(factory_install)]
    FactoryReady,
    Failed(install::Stop),
}

#[cfg(desktop_owner)]
impl Choices {
    pub(super) fn verified(&self) -> Option<Files> {
        if let Access::Verified(files) = self.access {
            Some(files)
        } else {
            None
        }
    }

    pub(super) fn install_ready(&self) -> bool {
        #[cfg(factory_install)]
        {
            matches!(self.access, Access::Verified(_) | Access::FactoryReady)
        }
        #[cfg(not(factory_install))]
        {
            matches!(self.access, Access::Verified(_))
        }
    }
}

#[cfg(desktop_owner)]
impl Setup {
    pub(super) fn check_owner(&mut self, cx: &mut Context<Self>) {
        if self.backend != Backend::Usb || self.flow != Some(Flow::Install) || self.step != INSTALL
        {
            return;
        }
        let target = if let Some(lan) = &self.lan_stock {
            install::Target {
                medium: install::Medium::Lan,
                lan_model: Some(lan.model),
                unit: Some(lan.unit),
                address: lan.ip.to_string(),
                // Read-only check. Never select an import policy on the user's behalf.
                old_setup: OldSetup::Keep,
                resume: false,
                switched_618: lan.switched_618,
                relocated_hosts: None,
            }
        } else {
            let Some(hub) = self.found().filter(|h| supported(h)) else {
                return;
            };
            let Some(address) = self.hub_network().and_then(|w| w.address.clone()) else {
                return;
            };
            install::Target {
                medium: install::Medium::Usb,
                lan_model: None,
                unit: hub.unit,
                address,
                // Read-only check. Never select an import policy on the user's behalf.
                old_setup: OldSetup::Keep,
                resume: false,
                switched_618: false,
                relocated_hosts: None,
            }
        };
        let key = self.owner.key.clone();
        let hosts = self.owner.hosts.clone();
        self.owner.access = Access::Checking;
        self.owner.generation = Arc::new(());
        let id = self.owner.generation.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    #[cfg(factory_install)]
                    if target.medium == install::Medium::Usb && !target.is_lan() {
                        if let Ok(host) = install::host_at(&target.address) {
                            let ssh_open = hng_core::net::port_open(
                                &host,
                                hng_core::hub::root::SSH_PORT,
                                std::time::Duration::from_secs(2),
                            )
                            .unwrap_or(false);
                            if !ssh_open {
                                return Ok(None);
                            }
                        }
                    }
                    stock_backup::check_owner(target, key, hosts).map(Some)
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                if view.flow == Some(Flow::Install)
                    && view.step == INSTALL
                    && Arc::ptr_eq(&id, &view.owner.generation)
                {
                    view.owner.access = match result {
                        Ok(Some(files)) => Access::Verified(files),
                        #[cfg(factory_install)]
                        Ok(None) => Access::FactoryReady,
                        #[cfg(not(factory_install))]
                        Ok(None) => Access::Unchecked,
                        Err(e) => Access::Failed(e),
                    };
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn access_screen(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.backend != Backend::Usb {
            return None;
        }
        let (title, help, content) = match &self.owner.access {
            Access::Verified(_) => return None,
            #[cfg(factory_install)]
            Access::FactoryReady => return None,
            Access::Checking => (
                if cfg!(factory_install) {
                    "Checking your Hub"
                } else {
                    "Checking owner access"
                },
                if cfg!(factory_install) {
                    "Setup is checking whether this Hub has already been set up before. No settings are being changed."
                } else {
                    "Setup is matching the connected Hub to its trusted SSH record. No settings are being copied or installed."
                },
                status_chip(theme::primary(), "Checking the Hub…", true).into_any_element(),
            ),
            Access::Failed(error) => (
                if cfg!(factory_install) {
                    "Couldn’t verify this Hub"
                } else {
                    "Owner access unconfirmed"
                },
                if cfg!(factory_install) {
                    "This Hub has already been opened before, so Setup needs the matching owner file to continue safely. Check your connection and saved key, or go back and choose another file."
                } else {
                    "A factory Hub without SSH access can’t continue. If this Hub already accepts your key, check the network and owner files."
                },
                div().flex().flex_col().gap_2()
                    .child(problem_card(error.title.clone(), error.detail.clone()))
                    .child(div().flex().child(error.diagnostic.button(cx)))
                    .into_any_element(),
            ),
            Access::Unchecked => (
                "Reconnect your Hub",
                "Check the USB connection, network address and owner files before continuing.",
                div().into_any_element(),
            ),
        };
        Some(
            step_layout(
                self.narrow,
                hub_illustration(HubLook::Idle),
                title,
                help,
                content,
                footer(
                    Some(
                        secondary_button("back", "Back to Hub", cx, |view, w, cx| {
                            view.go_to(CONNECT, w, cx)
                        })
                        .into_any_element(),
                    ),
                    div(),
                ),
            )
            .into_any_element(),
        )
    }
}

#[cfg(all(test, desktop_owner))]
mod tests {
    use super::*;
    use gpui::TestAppContext;
    use hng_core::hub::stock_export::fixture;
    use hng_core::usb::device::{Model, VENDOR_ID};

    #[test]
    fn stock_profile_requires_standard_model_identity_and_confirmed_version() {
        assert_eq!(VENDOR_ID, 0x046d);
        let mut hub = detect::simulated_hub(Some("Example".into()));
        assert_eq!(Model::from_product_id(0xc129), Some(hub.model));
        assert!(!supported(&hub));
        hub.unit = Some(fixture::unit());
        assert!(supported(&hub));
        assert_eq!(hub.ssh_key, None);
        let target = install::Target {
            medium: install::Medium::Usb,
            lan_model: None,
            unit: hub.unit,
            address: "192.168.1.50".into(),
            old_setup: OldSetup::Keep,
            resume: false,
            switched_618: false,
            relocated_hosts: None,
        };
        assert!(target.verify_usb(&hub).is_ok());
        hub.model = Model::HubPro;
        assert!(!supported(&hub));
        hub.model = Model::Hub;
        for (skin, version, ok) in [
            (97, "4.15.600", true),
            (106, "4.15.600", true),
            (115, "4.15.600", false),
            (106, "4.15.330", false),
        ] {
            hub.system = System::Stock {
                version: Some(version.into()),
                skin: Some(skin),
            };
            assert_eq!(target.verify_usb(&hub).is_ok(), ok);
            assert_eq!(issue(&hub).is_none(), ok);
        }
        for system in [
            System::Unknown,
            System::HarmonyNg,
            System::Stock {
                version: None,
                skin: Some(106),
            },
        ] {
            hub.system = system;
            assert!(target.verify_usb(&hub).is_err());
        }
    }

    #[cfg(windows)]
    #[test]
    fn shared_folders_and_relative_paths_are_rejected_before_open() {
        for raw in [
            r"\\Mac\Home\key",
            r"\\?\UNC\server\share\key",
            r"C:relative",
            "key",
        ] {
            let p = Path::new(raw);
            assert!(!stock_backup::fixed_drive(p));
            assert!(inspect(Some(p), Some(p)).is_err());
        }
    }

    #[test]
    fn separate_owner_files_required_without_link_or_public_key_substitution() {
        let dir = tempfile::tempdir().unwrap();
        let key = dir.path().join("Windows clé 私");
        let hosts = dir.path().join("known_hosts");
        let valid = || inspect(Some(&key), Some(&hosts)).is_ok();
        assert!(!valid());
        std::fs::write(&key, "fixture").unwrap();
        std::fs::hard_link(&key, &hosts).unwrap();
        assert!(!valid());
        std::fs::remove_file(&hosts).unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&key, &hosts).unwrap();
            assert!(!valid());
            std::fs::remove_file(&hosts).unwrap();
        }
        std::fs::write(&hosts, "").unwrap();
        assert!(!valid());
        std::fs::write(&hosts, "fixture").unwrap();
        assert!(valid());
        let public = key.with_extension("pub");
        std::fs::write(&public, "fixture").unwrap();
        assert!(inspect(Some(&public), Some(&hosts)).is_err());
    }

    #[test]
    fn leaving_install_invalidates_pending_dialog_and_access() {
        let mut app = TestAppContext::single();
        let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
        win.update(&mut app, |view, w, cx| {
            view.begin(Flow::Install, w, cx);
            assert!(view.looks_on_usb());
            let generation = view.owner.generation.clone();
            view.owner.key = Some("fictional".into());
            view.owner.access = Access::Checking;
            view.go_start(cx);
            assert!(!Arc::ptr_eq(&generation, &view.owner.generation));
            assert!(view.owner.key.is_none());
            assert!(matches!(view.owner.access, Access::Unchecked));
        })
        .unwrap();
    }
}

#[cfg(all(test, desktop_owner, not(factory_install)))]
#[test]
fn missing_key_preview_can_select_both_examples_and_reach_backup_without_real_files() {
    let mut app = gpui::TestAppContext::single();
    let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
    win.update(&mut app, |view, w, cx| {
        view.open_on("owner-key-missing", w, cx);
        assert!(view.missing_stock_key);
        view.choose_owner(true, cx);
        assert!(view.missing_stock_key);
        view.choose_owner(false, cx);
        assert!(!view.missing_stock_key);
        view.detection = Detection::Found(detect::simulated_hub(Some("Example".into())));
        view.go_to(WIFI, w, cx);
        view.go_to(INSTALL, w, cx);
        assert!(view.backup_target().is_none());
        view.old_setup = Some(OldSetup::Keep);
        assert!(view.backup_target().is_some());
        assert!(view.owner.verified().is_none());
        assert!(view.backup_approval.is_none());
    })
    .unwrap();
}

#[cfg(all(test, factory_install))]
#[test]
fn factory_install_allows_usb_stock_hub_without_existing_owner_files() {
    use hng_core::hub::stock_export::fixture;
    let mut app = gpui::TestAppContext::single();
    let win = app.add_window(|w, cx| Setup::with_backend(Backend::Usb, w, cx));
    win.update(&mut app, |view, _, cx| {
        let mut hub = detect::simulated_hub(Some("Example".into()));
        hub.unit = Some(fixture::unit());
        hub.wifi = Some(Wifi {
            network: Some("Home".into()),
            state: "connected".into(),
            address: Some("192.168.1.50".into()),
            last_error: None,
        });
        view.detection = Detection::Found(hub);
        view.flow = Some(Flow::Install);
        view.lan_install = None;
        view.lan_stock = None;
        view.reset_owner(cx);
        view.owner.key = None;
        view.owner.hosts = None;
        assert!(!view.missing_stock_key);

        view.step = INSTALL;
        view.old_setup = Some(OldSetup::Keep);
        view.owner.access = Access::FactoryReady;
        assert!(view.owner.verified().is_none());
        assert!(view.owner.install_ready());
        assert!(view.backup_target().is_some());
    })
    .unwrap();
}

#[cfg(all(test, unix))]
mod revision_tests {
    use super::*;

    #[test]
    fn changing_either_file_after_review_invalidates_the_pair() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("owner");
        let hosts = dir.path().join("known_hosts");
        let snapshot = || files(Some(&marker), Some(&hosts)).ok();
        assert!(snapshot().is_none());
        std::fs::write(&marker, "fixture id").unwrap();
        std::fs::write(&hosts, "fixture hosts").unwrap();
        for path in [&marker, &hosts] {
            let before = snapshot().unwrap();
            let replacement = dir.path().join("replacement");
            std::fs::copy(path, &replacement).unwrap();
            std::fs::rename(replacement, path).unwrap();
            assert!(snapshot().unwrap() != before);
            let before = snapshot().unwrap();
            std::fs::write(path, "changed").unwrap();
            assert!(snapshot().unwrap() != before);
        }
        std::fs::remove_file(&hosts).unwrap();
        std::os::unix::fs::symlink(&marker, &hosts).unwrap();
        assert!(snapshot().is_none());
    }
}
