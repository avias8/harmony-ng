//! In-app Logitech stock firmware updater over USB HID.
//!
//! Powered by `hng_core::stock_fw`: lets a user on older stock firmware (e.g. `4.15.330`)
//! download the latest official `.hfw2` bundle from Logitech SUS or pick a local `.hfw2`
//! file, flash it over USB HID with live progress and checksum verification, and wait for
//! the Hub to reconnect on USB — all without touching a terminal.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hng_core::hub::status;
use hng_core::stock_fw::{self, DefaultHttpClient, FlashOptions, FlashStage, StockFwError};
use hng_core::usb::device::Model;

use super::*;

#[derive(Clone)]
pub(super) struct HubFirmwareInfo {
    pub current: String,
    pub newest: String,
    pub skin: u32,
    pub model: Model,
}

pub(super) enum Page {
    Prompt(HubFirmwareInfo),
    Working {
        progress: Arc<Mutex<String>>,
    },
    Done {
        before: String,
        /// Read from the Hub after its restart; `None` when it gave no version.
        version: Option<String>,
    },
    Failed {
        info: HubFirmwareInfo,
        title: String,
        detail: String,
    },
}

/// One user of the Hub's USB connection at a time. A look that began just before the update
/// ends first: on Windows both could have the Hub open and read each other's answers.
pub(super) fn usb_turn() -> std::sync::MutexGuard<'static, ()> {
    static USB: Mutex<()> = Mutex::new(());
    USB.lock().unwrap_or_else(|e| e.into_inner())
}

const LOCAL_FILE_NOTE: &str = "Setup can't read the version of a file you choose. An older file \
     replaces newer firmware, so check it first.";

/// Whether dotted version `a` is older than `b`; `None` when one is not a dotted number.
fn older(a: &str, b: &str) -> Option<bool> {
    let parts = |v: &str| {
        v.trim()
            .split('.')
            .map(|n| n.parse::<u32>().ok())
            .collect::<Option<Vec<_>>>()
    };
    Some(parts(a)? < parts(b)?)
}

/// The Hub's Logitech version after the restart. It can answer on USB before it knows its
/// version, so this asks again for a while.
fn read_version() -> Option<String> {
    let end = std::time::Instant::now() + Duration::from_secs(90);
    loop {
        if let Ok(hub) = status::over_usb() {
            if let System::Stock {
                version: Some(version),
                ..
            } = hub.system
            {
                return Some(version.trim().to_owned());
            }
        }
        if std::time::Instant::now() >= end {
            return None;
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

/// Title, explanation and whether the update did what was asked, from what the Hub answers.
fn done_words(before: &str, version: Option<&str>) -> (String, String, bool) {
    let before = before.trim();
    match version {
        None => (
            "Setup could not read the Hub's version".to_owned(),
            "The update was sent and the Hub is back on USB, but it gave no version. Return to \
             setup to check it again."
                .to_owned(),
            false,
        ),
        Some(v) if v == before => (
            format!("Your Hub still runs Logitech firmware {v}"),
            "Its version is the same as before the update.".to_owned(),
            false,
        ),
        Some(v) if older(v, before) == Some(true) => (
            format!("Your Hub now runs Logitech firmware {v}"),
            format!("This is older than {before}, which it ran before."),
            false,
        ),
        Some(v) => (
            format!("Logitech firmware updated to {v}"),
            "Your Hub has reconnected on USB and is ready to continue Harmony-NG setup.".to_owned(),
            true,
        ),
    }
}

fn firmware_cache_dir() -> PathBuf {
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let base =
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"));
    #[cfg(target_os = "linux")]
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")));
    #[cfg(target_os = "android")]
    let base = hng_android_platform::files();
    base.unwrap_or_else(std::env::temp_dir)
        .join("Harmony-NG")
        .join("Firmware")
}

fn flash_bundle_path(
    bundle_path: &std::path::Path,
    progress: &Arc<Mutex<String>>,
) -> Result<Option<String>, (String, String)> {
    let set = |msg: String| {
        *progress.lock().unwrap_or_else(|e| e.into_inner()) = msg;
    };
    set("Reading firmware bundle".to_owned());
    let bundle = stock_fw::parse_hfw2_file(bundle_path).map_err(|e| {
        (
            "Invalid firmware bundle".to_owned(),
            format!("{e}. Choose an official Harmony .hfw2 file."),
        )
    })?;

    let mut last = None;
    let flashed = stock_fw::flash_hub_over_usb(
        &bundle,
        &FlashOptions::default(),
        &mut |stage| {
            let words = match stage {
                FlashStage::ResettingFs => "Resetting USB filesystem".to_owned(),
                FlashStage::Writing { image, sent, total } => {
                    format!("Flashing {image}, {}%", sent * 100 / total.max(1))
                }
                FlashStage::VerifyingChecksum { image } => {
                    format!("Verifying checksum for {image}")
                }
                FlashStage::FinalizingReset => {
                    "Triggering bootloader update — keep USB connected".to_owned()
                }
            };
            if last.as_ref() != Some(&words) {
                set(words.clone());
                last = Some(words);
            }
        },
    )
    .map_err(|e| match e {
        StockFwError::SkinMismatch { reason, .. } => (
            "Firmware bundle is for a different model".to_owned(),
            format!("{reason}. Nothing was written to the Hub."),
        ),
        StockFwError::ChecksumFailed { image, detail } => (
            "Firmware checksum check failed".to_owned(),
            format!(
                "The Hub rejected {image} ({detail}). Nothing was applied; reconnect USB and try again."
            ),
        ),
        other => (
            "Firmware update did not finish".to_owned(),
            format!("{other}. Keep USB connected, wait a moment, and try again."),
        ),
    })?;

    if flashed.reset_triggered {
        set("Waiting for Hub to finish updating and reconnect on USB…".to_owned());
        stock_fw::wait_for_hub_reenumeration(Duration::from_secs(15), Duration::from_secs(90))
            .map_err(|e| {
                (
                    "Hub did not reconnect on USB in time".to_owned(),
                    format!(
                        "The update was sent, but Setup did not see the Hub return ({e}). Wait until its LED settles, reconnect USB, and check again."
                    ),
                )
            })?;
    }
    set("Reading the Hub's version".to_owned());
    Ok(read_version())
}

fn download_and_flash(
    info: &HubFirmwareInfo,
    progress: &Arc<Mutex<String>>,
) -> Result<Option<String>, (String, String)> {
    let set = |msg: String| {
        *progress.lock().unwrap_or_else(|e| e.into_inner()) = msg;
    };
    set("Checking Logitech update service…".to_owned());
    let http = DefaultHttpClient::new();
    let default_skin = stock_fw::default_hub_skin(info.model);
    let release = stock_fw::latest_firmware_for_hub(&http, info.skin, default_skin)
        .map_err(|e| {
            (
                "Could not reach Logitech's update service".to_owned(),
                format!(
                    "{e}. Logitech's update server may be offline. If you already have the .hfw2 file locally, choose \"Choose .hfw2 file…\" instead."
                ),
            )
        })?
        .ok_or_else(|| {
            (
                "No firmware download listed by Logitech".to_owned(),
                format!(
                    "Logitech's update service did not return a download for skin {}. Choose a local .hfw2 file if you have one, or continue setup with your current firmware.",
                    info.skin
                ),
            )
        })?;

    let dest = firmware_cache_dir().join(format!("hub_{}_{}.hfw2", release.skin, release.id));
    if !dest.is_file() {
        let mut last_pct = usize::MAX;
        set(format!("Downloading firmware {}…", release.id));
        stock_fw::download_bundle(&http, &release.uri, &dest, &mut |got, total| {
            if let Some(total) = total.filter(|&t| t > 0) {
                let pct = ((got * 100) / total) as usize;
                if pct != last_pct {
                    set(format!("Downloading firmware {}, {pct}%", release.id));
                    last_pct = pct;
                }
            }
        })
        .map_err(|e| {
            (
                "Firmware download failed".to_owned(),
                format!(
                    "{e}. Check your internet connection or choose a local .hfw2 file instead."
                ),
            )
        })?;
    }

    flash_bundle_path(&dest, progress)
}

/// `card`, and what to know about a chosen file where one can be chosen.
fn with_file_note(card: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(card)
        .when(!cfg!(target_os = "android"), |column| {
            column.child(
                div()
                    .text_size(px(14.0))
                    .line_height(px(20.0))
                    .text_color(theme::text_variant())
                    .child(LOCAL_FILE_NOTE),
            )
        })
}

impl Setup {
    pub(super) fn flashing_stock_fw(&self) -> bool {
        matches!(self.stock_fw, Some(Page::Working { .. }))
    }

    /// Returns stock firmware upgrade metadata when the connected USB Hub runs an older
    /// official Logitech firmware than the newest known version for its skin.
    pub(super) fn stock_fw_update_info(&self) -> Option<HubFirmwareInfo> {
        if cfg!(feature = "owner-setup") || cfg!(feature = "upgrade-only") {
            return None;
        }
        let hub = self.found()?;
        let System::Stock {
            version: Some(current),
            skin: Some(skin),
        } = &hub.system
        else {
            return None;
        };
        let newest = stock_fw::known_newest_firmware(*skin)?;
        if older(current, newest) == Some(false) {
            return None;
        }
        Some(HubFirmwareInfo {
            current: current.clone(),
            newest: newest.to_owned(),
            skin: *skin,
            model: hub.model,
        })
    }

    /// Inline notice card with an in-app "Update stock firmware" button when applicable.
    pub(super) fn stock_fw_notice_card(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let info = self.stock_fw_update_info()?;
        let open_info = info.clone();
        Some(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_4()
                .rounded_lg()
                .bg(theme::card())
                .border_1()
                .border_color(theme::divider())
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::primary())
                        .child(format!(
                            "Newer Logitech firmware available ({})",
                            info.newest
                        )),
                )
                .child(
                    div()
                        .text_size(px(14.0))
                        .line_height(px(20.0))
                        .text_color(theme::text_variant())
                        .child(format!(
                            "This Hub runs stock firmware {} (skin {}). You can update it to {} over USB right here before installing Harmony-NG, or continue as-is.",
                            info.current, info.skin, info.newest
                        )),
                )
                .child(
                    div().pt_1().child(secondary_button(
                        "open-stock-fw-update",
                        "Update stock firmware",
                        cx,
                        move |this, _, cx| {
                            this.stock_fw = Some(Page::Prompt(open_info.clone()));
                            cx.notify();
                        },
                    )),
                )
                .into_any_element(),
        )
    }

    fn start_stock_fw_job(
        &mut self,
        info: HubFirmwareInfo,
        local_file: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        if self.flashing_stock_fw() {
            return;
        }
        let progress = Arc::new(Mutex::new(
            if local_file.is_some() {
                "Preparing local firmware bundle…"
            } else {
                "Checking Logitech update service…"
            }
            .to_owned(),
        ));
        self.stock_fw = Some(Page::Working {
            progress: progress.clone(),
        });
        cx.notify();

        let tick_progress = progress.clone();
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(250))
                .await;
            let active = this
                .update(cx, |view, cx| {
                    let running = matches!(
                        &view.stock_fw,
                        Some(Page::Working { progress: p }) if Arc::ptr_eq(p, &tick_progress)
                    );
                    if running {
                        cx.notify();
                    }
                    running
                })
                .unwrap_or(false);
            if !active {
                return;
            }
        })
        .detach();

        let backend = self.backend;
        let run_info = info.clone();
        let run_progress = progress.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let _usb = usb_turn();
                    if backend == Backend::Simulated {
                        for step in [
                            "Checking firmware bundle…",
                            "Flashing hub.bin, 50%",
                            "Verifying checksum…",
                            "Waiting for Hub to restart on USB…",
                        ] {
                            *run_progress.lock().unwrap_or_else(|e| e.into_inner()) =
                                step.to_owned();
                            std::thread::sleep(Duration::from_millis(450));
                        }
                        Ok(Some(run_info.newest.clone()))
                    } else if let Some(path) = local_file {
                        flash_bundle_path(&path, &run_progress)
                    } else {
                        download_and_flash(&run_info, &run_progress)
                    }
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.stock_fw = Some(match result {
                    Ok(version) => Page::Done {
                        before: info.current,
                        version,
                    },
                    Err((title, detail)) => Page::Failed {
                        info,
                        title,
                        detail,
                    },
                });
                cx.notify();
            });
        })
        .detach();
    }

    #[cfg(not(target_os = "android"))]
    fn pick_local_hfw2(&mut self, info: HubFirmwareInfo, cx: &mut Context<Self>) {
        if self.backend == Backend::Simulated {
            self.start_stock_fw_job(info, Some(PathBuf::from("simulated.hfw2")), cx);
            return;
        }
        let choice = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose Harmony .hfw2 firmware file".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = choice.await else {
                return;
            };
            let [path] = paths.as_slice() else {
                return;
            };
            let path = path.clone();
            let _ = this.update(cx, |view, cx| {
                view.start_stock_fw_job(info, Some(path), cx);
            });
        })
        .detach();
    }

    pub(super) fn stock_fw_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let narrow = self.narrow || self.remotes.viewport_h < 665.0;
        match self.stock_fw.as_ref().expect("stock firmware page") {
            Page::Prompt(info) => {
                let dl_info = info.clone();
                #[cfg(not(target_os = "android"))]
                let pick_info = info.clone();
                let mut actions = div().flex().flex_wrap().gap_2();
                #[cfg(not(target_os = "android"))]
                {
                    actions = actions.child(secondary_button(
                        "stock-fw-pick",
                        "Choose .hfw2 file…",
                        cx,
                        move |this, _, cx| this.pick_local_hfw2(pick_info.clone(), cx),
                    ));
                }
                actions = actions.child(primary_button(
                    "stock-fw-download",
                    "Download & update",
                    true,
                    cx,
                    move |this, _, cx| this.start_stock_fw_job(dl_info.clone(), None, cx),
                ));
                step_layout(
                    narrow,
                    hub_illustration(HubLook::Idle),
                    format!("Update stock firmware to {}", info.newest),
                    format!(
                        "Your {} runs Logitech firmware {} (skin {}). Setup can flash {} over USB before installing Harmony-NG.",
                        info.model.name(),
                        info.current,
                        info.skin,
                        info.newest
                    ),
                    with_file_note(notice_card(
                        theme::warning(),
                        "Keep USB connected during the update",
                        "The Hub will restart into its built-in updater and reconnect on USB automatically. Do not unplug power or the data cable.",
                    )),
                    footer(
                        Some(
                            secondary_button("stock-fw-back", "Back to setup", cx, |this, _, cx| {
                                this.stock_fw = None;
                                cx.notify();
                            })
                            .into_any_element(),
                        ),
                        actions,
                    ),
                )
                .into_any_element()
            }
            Page::Working { progress } => {
                let status = progress.lock().unwrap_or_else(|e| e.into_inner()).clone();
                step_layout(
                    narrow,
                    hub_illustration(HubLook::Working),
                    "Updating the Logitech firmware",
                    "Keep the Hub plugged into USB and this window open until the update finishes.",
                    notice_card(theme::primary(), "USB firmware update", status),
                    div(),
                )
                .into_any_element()
            }
            Page::Done { before, version } => {
                let (title, help, updated) = done_words(before, version.as_deref());
                step_layout(
                    narrow,
                    hub_illustration(if updated {
                        HubLook::Live
                    } else {
                        HubLook::Stopped
                    }),
                    title,
                    help,
                    if updated {
                        notice_card(
                            theme::live(),
                            "Update complete",
                            "Return to setup to verify Wi-Fi and install Harmony-NG.",
                        )
                    } else {
                        notice_card(
                            theme::warning(),
                            "Check the version before you go on",
                            "You can return to setup and run the update again.",
                        )
                    },
                    footer(
                        None,
                        primary_button(
                            "stock-fw-done",
                            "Continue setup",
                            true,
                            cx,
                            |this, _, cx| {
                                this.stock_fw = None;
                                cx.notify();
                            },
                        ),
                    ),
                )
                .into_any_element()
            }
            Page::Failed {
                info,
                title,
                detail,
            } => {
                let retry_info = info.clone();
                #[cfg(not(target_os = "android"))]
                let pick_info = info.clone();
                let mut actions = div().flex().flex_wrap().gap_2();
                #[cfg(not(target_os = "android"))]
                {
                    actions = actions.child(secondary_button(
                        "stock-fw-failed-pick",
                        "Choose .hfw2 file…",
                        cx,
                        move |this, _, cx| this.pick_local_hfw2(pick_info.clone(), cx),
                    ));
                }
                actions = actions.child(primary_button(
                    "stock-fw-retry",
                    "Try again",
                    true,
                    cx,
                    move |this, _, cx| this.start_stock_fw_job(retry_info.clone(), None, cx),
                ));
                step_layout(
                    narrow,
                    hub_illustration(HubLook::Stopped),
                    title.clone(),
                    "You can try again, select a local .hfw2 file, or return to setup and continue with your current firmware.",
                    with_file_note(notice_card(
                        theme::warning(),
                        title.clone(),
                        detail.clone(),
                    )),
                    footer(
                        Some(
                            secondary_button(
                                "stock-fw-cancel",
                                "Back to setup",
                                cx,
                                |this, _, cx| {
                                    this.stock_fw = None;
                                    cx.notify();
                                },
                            )
                            .into_any_element(),
                        ),
                        actions,
                    ),
                )
                .into_any_element()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert_eq!(older("4.15.99", "4.15.600"), Some(true));
        assert_eq!(older("4.15.600", "4.15.600"), Some(false));
        assert_eq!(older("10.0.230", "4.15.600"), Some(false));
        assert_eq!(older("unknown", "4.15.600"), None);
    }

    #[test]
    fn the_status_check_waits_for_the_update() {
        let mut app = gpui::TestAppContext::single();
        let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
        win.update(&mut app, |view, w, cx| {
            view.begin(Flow::Install, w, cx);
            assert!(view.looks_on_usb());
            view.stock_fw = Some(Page::Working {
                progress: Default::default(),
            });
            assert!(!view.looks_on_usb());
            view.stock_fw = None;
            assert!(view.looks_on_usb());
        })
        .unwrap();
    }

    #[test]
    fn the_result_is_what_the_hub_answers() {
        let (title, _, updated) = done_words("4.15.330", Some("4.15.600"));
        assert!(updated && title.contains("updated to 4.15.600"));
        for (before, version, words) in [
            ("4.15.330", None, "could not read"),
            ("4.15.330 ", Some("4.15.330"), "still runs"),
            ("4.15.600", Some("4.15.330"), "now runs"),
        ] {
            let (title, _, updated) = done_words(before, version);
            assert!(!updated, "{title}");
            assert!(title.contains(words), "{title}");
        }
    }
}
