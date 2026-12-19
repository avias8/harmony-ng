//! Stock backup fallback. The offer owns the original SSH connection. Consuming
//! it cannot reconnect, change credentials or authorize a subsequent attempt.
use super::*;
use export::temporary::{self, Failure as ToolFailure, Problem};

#[cfg(target_os = "macos")]
use crate::macos::bundled_archiver;

#[cfg(target_os = "android")]
fn bundled_archiver() -> Option<PathBuf> {
    hng_core::hub::backup::harmony_folder().map(|dir| dir.join("tools/bin/busybox"))
}

#[cfg(any(windows, target_os = "linux"))]
fn bundled_archiver() -> Option<PathBuf> {
    // Use only the packaged payload beside Setup. The core verifies its size and hash.
    let exe = std::env::current_exe().ok()?;
    let folder = hng_core::hub::backup::packaged_folder(exe.parent()?)?;
    Some(folder.join("tools/bin/busybox"))
}

pub(crate) struct Request {
    pub(super) selected: Selection,
    pub(super) reason: export::Error,
    session: Option<ssh::Session>,
    pub(super) id: Arc<()>,
}

pub(crate) enum Stage {
    Offer(Box<Request>),
    Working(Arc<Mutex<String>>),
    Stopped(Stop, Option<PathBuf>),
}

pub(super) fn offer(
    selected: Selection,
    reason: export::Error,
    session: Option<ssh::Session>,
) -> Page {
    Page::Limited(Stage::Offer(Box::new(Request {
        selected,
        reason,
        session,
        id: Arc::new(()),
    })))
}

fn stopped(stop: Stop, saved: Option<PathBuf>) -> Page {
    Page::Limited(Stage::Stopped(stop, saved))
}

// Even a valid archive is never returned as a continuation receipt when
// cleanup failed. Retain the saved path for manual recovery.
pub(super) fn outcome(selected: Selection, result: Result<Receipt, ToolFailure>) -> Page {
    match result {
        Ok(receipt) => Page::Saved(Arc::new(Saved { selected, receipt: Some(receipt), temporary: true })),
        Err(ToolFailure::SavedWithoutCleanup { path }) => stopped(
            Stop::new("Backup verified • removal unconfirmed",
                "Keep the TAR and its SHA-256 file. Setup couldn’t confirm removal of BusyBox from Hub memory. Stop here and check the Hub before retrying.")
                .with_diagnostic(Diagnostic::VerifiedCleanupUnconfirmed), Some(path)),
        Err(ToolFailure::CleanupUnconfirmed(problem)) => stopped(
            Stop::new("Tool removal unconfirmed",
                format!("{problem} A temporary file may remain in Hub memory. Stop here and check the Hub before retrying."))
                .with_diagnostic(Diagnostic::CleanupUnconfirmed(problem)), None),
        Err(ToolFailure::Failed(problem)) => stopped(
            Stop::new("Backup stopped", format!("{problem} Check the Hub and the extracted Setup folder before starting a new backup."))
                .with_diagnostic(Diagnostic::Temporary(problem)), None),
    }
}

fn run(mut request: Request, progress: &Arc<Mutex<String>>) -> Result<Page, Stop> {
    let selected = request.selected;
    let unit = selected.unit()?;
    let mut notify = progress_text(progress, true);
    let result = match (selected.backend, request.session.as_mut()) {
        (Backend::Usb, Some(session)) => {
            selected.owner_paths()?;
            if selected.target.is_lan() {
                export::verify_selected(session, unit).map_err(backup_problem)?;
            } else {
                selected
                    .target
                    .verify_usb(&status::over_usb().map_err(|e| install::usb_stop(&e))?)?;
            }
            let dir = unit.backup_dir(&private_root()?);
            match bundled_archiver() {
                Some(tool) => {
                    temporary::export_with_consent(session, unit, &dir, &tool, &mut notify)
                }
                None => Err(Problem::Bundle.into()),
            }
        }
        (Backend::Simulated, None) => {
            // Synthetic archive only. The core tests exercise the transfer and
            // removal protocol with an in-memory Remote.
            #[cfg(test)]
            let dir = fixture_dir();
            #[cfg(all(not(test), target_os = "android"))]
            let dir = private_root()?.join("Preview");
            #[cfg(all(not(test), not(target_os = "android")))]
            let dir = std::env::temp_dir()
                .join("Harmony-NG Preview")
                .join("Simulated Hub");
            let captured = fixture::capture(fixture::Case::Good, &dir, &mut notify)
                .map_err(|e| ToolFailure::Failed(Problem::Backup(e)));
            let captured = captured.and_then(|receipt| {
                if selected.rehearsal == Some(Rehearsal::MissingCleanup) {
                    Err(ToolFailure::SavedWithoutCleanup { path: receipt.path().to_owned() })
                } else {
                    Ok(receipt)
                }
            });
            captured
        }
        _ => return Err(install::identity_stop()),
    };
    #[cfg(target_os = "android")]
    if selected.backend == Backend::Usb && result.is_ok() {
        selected.owner_paths()?;
    }
    Ok(outcome(selected, result))
}

impl Setup {
    fn same_selection(&self, selected: &Selection) -> bool {
        if !self.backup_target().is_some_and(|t| selected.matches(&t, self.backend)) {
            return false;
        }
        if self.backend == Backend::Simulated { return true; }
        selected.key == self.owner.key && selected.hosts == self.owner.hosts
            && selected.revision == self.owner.verified()
    }

    pub(super) fn allow_once(&mut self, id: &Arc<()>, cx: &mut Context<Self>) {
        let Some(Page::Limited(Stage::Offer(r))) = &self.stock_backup else {
            return;
        };
        if !Arc::ptr_eq(&r.id, id) {
            return;
        }
        if !self.same_selection(&r.selected) {
            self.stock_backup = Some(stopped(install::identity_stop(), None));
            cx.notify();
            return;
        }
        let label = if r.selected.target.is_lan() { "Rechecking Hub and owner files" } else { "Rechecking USB and owner files" };
        let progress = Arc::new(Mutex::new(label.into()));
        let Some(Page::Limited(Stage::Offer(request))) = self
            .stock_backup
            .replace(Page::Limited(Stage::Working(progress.clone())))
        else {
            unreachable!()
        };
        self.monitor_backup(progress.clone(), cx);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let shared = progress.clone();
            let page =
                cx.background_executor()
                    .spawn(async move {
                        run(*request, &shared).unwrap_or_else(|stop| stopped(stop, None))
                    })
                    .await;
            let _ = this.update(cx, |view, cx| {
                if !view.backup_running(&progress) {
                    return;
                }
                view.stock_backup = Some(match page {
                    Page::Saved(saved) if !view.same_selection(&saved.selected) => stopped(
                        install::identity_stop(),
                        saved.receipt.as_ref().map(|r| r.path().to_owned()),
                    ),
                    other => other,
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn compat_view(
        &self,
        stage: &Stage,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let stop = |cx: &mut Context<Self>| {
            primary_button("backup-stop", "Stop here", true, cx, |v, _, cx| {
                v.go_start(cx)
            })
        };
        match stage {
            Stage::Offer(request) => {
                let id = request.id.clone();
                let address = &request.selected.target.address;
                let reason = if request.reason == export::Error::Metadata {
                    "Your Hub’s original software can’t provide the file details needed for a complete backup."
                } else {
                    "Your Hub’s original software lacks the tools needed for a complete backup."
                };
                let text = if request.selected.backend == Backend::Simulated {
                    "This preview simulates BusyBox and creates a sample backup on this device. It won’t contact a Hub.".into()
                } else {
                    format!("Setup can run a verified backup utility (BusyBox) once in the memory of the Hub at {address}. It will save your settings, remove the utility and check that it’s gone. An interruption could leave the utility in memory. This won’t install firmware or change your configuration.")
                };
                let body = div().flex().flex_col().gap_2()
                    .child(notice_card(theme::warning(), "Temporary tool • one backup", text))
                    // Keep consent away from both Back up and Continue in the footer.
                    .child(div().flex().flex_wrap().gap_2()
                        .child(primary_button("allow-once", "Allow once", true, cx, move |v, _, cx| v.allow_once(&id, cx)))
                        .child(secondary_button("retry-read-only", "Retry read-only", cx, |v, _, cx| v.retry_backup(cx))))
                    .child(div().flex().child(Diagnostic::Export(request.reason).button(cx)));
                step_layout(narrow, hub_illustration(HubLook::Idle), "Additional backup support required", reason, body,
                    footer(None, stop(cx))).into_any_element()
            }
            Stage::Working(progress) => step_layout(narrow, hub_illustration(HubLook::Working),
                "Backing up settings", if self.lan_stock.is_some() { "Keep the Hub powered and connected to Ethernet until the tool is removed." } else { "Keep USB and Wi-Fi connected until Setup has checked the backup and removed the temporary tool." },
                notice_card(theme::primary(), "Temporary BusyBox", progress.lock().unwrap_or_else(|e| e.into_inner()).clone()),
                div()).into_any_element(),
            Stage::Stopped(problem, path) => {
                let mut body = div().flex().flex_col().gap_3()
                    .child(notice_card(theme::warning(), problem.title.clone(), problem.detail.clone()))
                    .child(div().flex().child(problem.diagnostic.button(cx)));
                if let Some(path) = path {
                    #[cfg(target_os = "android")]
                    {
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        let detail = if self.backend == Backend::Simulated {
                            format!("The preview retained the sample {name}. No Hub was contacted.")
                        } else {
                            format!("Keep the app installed. Reconnect the same Hub in Recovery to find {name}.")
                        };
                        body = body.child(notice_card(theme::text(), "Saved privately in this app", detail));
                    }
                    #[cfg(not(target_os = "android"))]
                    {
                        let path = path.clone();
                        body = body.child(div().flex().child(secondary_button("backup-reveal", reveal_label(), cx, move |_, _, cx| cx.reveal_path(&path))));
                    }
                }
                step_layout(narrow, hub_illustration(HubLook::Stopped), "Installation blocked",
                    "No firmware was installed.", body, footer(None, stop(cx))).into_any_element()
            }
        }
    }
}
