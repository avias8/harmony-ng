use super::*;
use gpui::TestAppContext;

fn settle(app: &mut TestAppContext) {
    app.run_until_parked();
    app.executor().advance_clock(Duration::from_secs(1));
    app.run_until_parked();
}

fn idle(view: &Setup) {
    assert!(!view.install.running && view.install.installed.is_none());
    assert!(view.backup_approval.is_none());
}

fn sample(view: &Setup) -> Receipt {
    let Some(Page::Saved(saved)) = &view.stock_backup else {
        panic!("expected a saved, verified preview")
    };
    saved.receipt.clone().expect("expected backup receipt")
}

// Each sample was created by this specific preview with create_new.
fn discard_sample(r: &Receipt) {
    assert!(r.path().starts_with(fixture_dir()));
    std::fs::remove_file(r.path().with_extension("tar.sha256")).unwrap();
    std::fs::remove_file(r.path()).unwrap();
}

#[test]
fn no_tar_stops_on_disk_and_requires_explicit_choice() {
    for stop in [true, false] {
        let mut app = TestAppContext::single();
        let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
        win.update(&mut app, |this, w, cx| {
            this.open_on("install-backup-no-tar", w, cx);
            this.begin_settings_backup(cx);
            let Some(Page::Busy(first)) = &this.stock_backup else {
                panic!("copy not started")
            };
            let first = first.clone();
            this.begin_settings_backup(cx);
            this.go_start(cx);
            this.continue_from_backup(cx);
            assert!(this.backup_running(&first));
            assert!(!this.looks_on_usb());
            idle(this);
        })
        .unwrap();
        settle(&mut app);
        let receipt = win
            .update(&mut app, |this, w, cx| {
                let r = sample(this);
                assert_eq!(r.method(), export::Method::ComputerArchive);
                r.verify(fixture::unit()).unwrap();
                this.on_submit(&Submit, w, cx);
                assert!(matches!(this.stock_backup, Some(Page::Saved(_))));
                idle(this);
                if stop {
                    this.go_start(cx);
                    assert!(this.stock_backup.is_none() && this.flow.is_none());
                    this.continue_from_backup(cx);
                } else {
                    this.continue_from_backup(cx);
                    this.continue_from_backup(cx);
                    assert!(this.copying_stock());
                }
                r
            })
            .unwrap();
        settle(&mut app);
        win.update(&mut app, |this, _, cx| {
            idle(this);
            assert_eq!(
                matches!(this.stock_backup, Some(Page::PreviewComplete)),
                !stop
            );
            this.go_start(cx);
            idle(this);
        })
        .unwrap();
        receipt.verify(fixture::unit()).unwrap();
        discard_sample(&receipt);
    }
}

#[test]
fn cancellation_discards_copy_and_approval_results() {
    for approving in [false, true] {
        let mut app = TestAppContext::single();
        let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
        win.update(&mut app, |this, w, cx| {
            this.open_on("install-backup-no-tar", w, cx);
            this.begin_settings_backup(cx);
            if !approving {
                this.cancel_backup(cx);
            }
        })
        .unwrap();
        settle(&mut app);
        if approving {
            win.update(&mut app, |this, _, cx| {
                this.continue_from_backup(cx);
                assert!(this.copying_stock());
                this.cancel_backup(cx);
            })
            .unwrap();
            settle(&mut app);
        }
        win.update(&mut app, |this, _, _| {
            idle(this);
            assert!(this.stock_backup.is_none() && this.flow.is_none());
        })
        .unwrap();
    }
}

#[test]
fn failures_cannot_continue_even_after_retry() {
    for (case, why) in [
        ("no-tools", export::Error::Tools),
        ("no-metadata", export::Error::Metadata),
        ("interrupted", export::Error::Connection),
        ("truncated", export::Error::Archive),
        ("missing", export::Error::Archive),
    ] {
        let mut app = TestAppContext::single();
        let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
        win.update(&mut app, |this, w, cx| {
            this.open_on(&format!("install-backup-{case}"), w, cx);
            this.begin_settings_backup(cx);
        })
        .unwrap();
        let title = backup_problem(why).title;
        for retry in [true, false] {
            settle(&mut app);
            win.update(&mut app, |this, w, cx| {
                this.on_submit(&Submit, w, cx);
                this.continue_from_backup(cx);
                match &this.stock_backup {
                    Some(Page::Failed(f)) => assert_eq!(f.stop.title, title),
                    #[cfg(desktop_owner)]
                    Some(Page::Limited(compat::Stage::Offer(r))) => assert_eq!(r.reason, why),
                    _ => panic!("{case} did not pause on the backup failure screen"),
                }
                idle(this);
                if retry {
                    this.retry_backup(cx);
                    assert!(this.copying_stock());
                } else {
                    this.go_start(cx);
                    assert!(this.stock_backup.is_none() && this.flow.is_none());
                }
            })
            .unwrap();
        }
    }
}

#[test]
fn stale_selection_or_changed_file_blocks_consent_and_retry_preserves_old_copy() {
    for change in ["choice", "address", "file", "disconnected"] {
        let mut app = TestAppContext::single();
        let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
        win.update(&mut app, |this, w, cx| {
            this.open_on("install-backup-empty", w, cx);
            this.begin_settings_backup(cx);
        })
        .unwrap();
        settle(&mut app);
        let receipt = win
            .update(&mut app, |this, _, cx| {
                let r = sample(this);
                assert!(r.empty_cache());
                match change {
                    "file" => {
                        std::fs::write(r.path().with_extension("tar.sha256"), b"changed").unwrap()
                    }
                    "choice" => this.old_setup = Some(OldSetup::StartFresh),
                    "address" => {
                        if let Some(Page::Saved(s)) = &mut this.stock_backup {
                            Arc::make_mut(s).selected.target.address = "192.0.2.7".into()
                        }
                    }
                    _ => this.detection = Detection::Found(detect::simulated_hub(None)),
                }
                this.continue_from_backup(cx);
                r
            })
            .unwrap();
        settle(&mut app);
        win.update(&mut app, |this, _, cx| {
            idle(this);
            assert!(
                matches!(&this.stock_backup, Some(Page::Failed(_))),
                "{change}"
            );
            this.retry_backup(cx);
            assert_eq!(this.copying_stock(), change == "file");
        })
        .unwrap();
        settle(&mut app);
        win.update(&mut app, |this, _, cx| {
            idle(this);
            if change == "file" {
                let fresh = sample(this);
                assert_ne!(fresh.path(), receipt.path());
                fresh.verify(fixture::unit()).unwrap();
                discard_sample(&fresh);
            } else {
                assert!(matches!(&this.stock_backup, Some(Page::Failed(_))));
                receipt.verify(fixture::unit()).unwrap();
            }
            this.go_start(cx);
        })
        .unwrap();
        discard_sample(&receipt);
    }
}

#[test]
fn only_the_normal_stock_install_step_can_begin() {
    let mut app = TestAppContext::single();
    let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
    win.update(&mut app, |this, w, cx| {
        this.open_on("install-backup", w, cx);
        this.missing_stock_key = true;
        assert!(this.backup_target().is_none());
        this.missing_stock_key = false;
        let mut hub = detect::simulated_hub(Some("Example".into()));
        for system in [System::Unknown, System::HarmonyNg] {
            hub.system = system;
            this.detection = Detection::Found(hub.clone());
            this.begin_settings_backup(cx);
            assert!(this.stock_backup.is_none());
        }
        this.go_start(cx);
        this.begin_settings_backup(cx);
        assert!(this.stock_backup.is_none());
        idle(this);
    })
    .unwrap();
}

#[test]
fn wrapping_display_never_alters_copy_target() {
    let path = Path::new(r"C:\A long fake tester folder with spaces\logitech\stock_2026-12-14.tar");
    assert_eq!(
        wrapped_path(path).replace('\u{200b}', ""),
        path.to_string_lossy()
    );
}

#[test]
fn existing_trust_selection_is_explicit_and_does_not_open_real_files_in_preview() {
    let mut app = TestAppContext::single();
    let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
    win.update(&mut app, |this, w, cx| {
        this.open_on("install-backup-trust", w, cx);
        this.begin_settings_backup(cx);
    })
    .unwrap();
    settle(&mut app);
    win.update(&mut app, |this, _, cx| {
        assert!(matches!(&this.stock_backup,Some(Page::Failed(f)) if f.stop.title==TRUST_MISSING));
        idle(this);
        this.choose_trust_file(cx);
        assert!(matches!(&this.stock_backup,Some(Page::Failed(f)) if f.stop.title==TRUST_SELECTED));
        idle(this);
        this.retry_backup(cx);
    })
    .unwrap();
    settle(&mut app);
    win.update(&mut app, |this, _, cx| {
        let r = sample(this);
        assert_eq!(r.method(), export::Method::ComputerArchive);
        idle(this);
        this.go_start(cx);
        discard_sample(&r);
    })
    .unwrap();
}

#[cfg(all(desktop_owner, not(factory_install)))]
#[test]
fn approval_is_bound_to_both_selected_files_even_after_reboot() {
    let dir = tempfile::tempdir().unwrap();
    let key = dir.path().join("clé propriétaire");
    let hosts = dir.path().join("trusted hosts");
    std::fs::write(&key, "fictional").unwrap();
    std::fs::write(&hosts, "fictional").unwrap();
    let target = install::Target {
        medium: install::Medium::Usb,
        lan_model: None,
        unit: Some(fixture::unit()),
        address: "192.0.2.11".into(),
        old_setup: OldSetup::Keep,
        resume: true,
        switched_618: false,
        relocated_hosts: None,
    };
    for changed in [&key, &hosts] {
        let selected = Selection {
            target: target.clone(),
            backend: Backend::Usb,
            key: Some(key.clone()),
            hosts: Some(hosts.clone()),
            rehearsal: None,
            revision: Some(owner_files::files(Some(&key), Some(&hosts)).unwrap()),
        };
        let receipt = fixture::capture(fixture::Case::Good, &fixture_dir(), &mut |_| {}).unwrap();
        let approval = Approval(Saved {
            selected,
            receipt: Some(receipt),
            temporary: false,
        });
        assert_eq!(
            approval.owner_paths().unwrap(),
            (key.clone(), hosts.clone())
        );
        std::fs::rename(changed, changed.with_extension("old")).unwrap();
        std::fs::write(changed, "fictional").unwrap();
        assert!(approval.owner_paths().is_err());
        assert!(install::run(
            Backend::Usb,
            Some(&approval),
            Phase::Key,
            &target,
            &mut |_| {}
        )
        .is_err());
        discard_sample(approval.0.receipt.as_ref().unwrap());
    }
}

#[cfg(desktop_owner)]
mod limited_hubs {
    use super::*;
    use compat::Stage;
    use export::temporary::{Failure as ToolError, Problem};

    fn offer(view: &Setup) -> &compat::Request {
        let Some(Page::Limited(Stage::Offer(r))) = &view.stock_backup else {
            panic!("expected explicit consent")
        };
        r
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn mac_quit_after_temporary_backup_and_on_home_respects_active_work() {
        use crate::{macos, Quit};
        use gpui::VisualTestContext;
        use std::{cell::Cell, rc::Rc};

        let mut app = TestAppContext::single();
        let exits = Rc::new(Cell::new(0));
        let counter = exits.clone();
        app.update(|cx| macos::bind_quit(cx, move |_| counter.set(counter.get() + 1)));
        let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
        let mut window = VisualTestContext::from_window(win.into(), &app);
        let mut check = |app: &mut TestAppContext, allowed: bool| {
            let before = exits.get();
            app.dispatch_action(win.into(), Quit);
            app.simulate_keystrokes(win.into(), "cmd-q");
            assert_eq!(exits.get(), before + if allowed { 2 } else { 0 });
            assert_eq!(window.simulate_close(), allowed);
        };

        win.update(&mut app, |v, w, cx| {
            v.open_on("install-backup-no-metadata", w, cx);
            v.begin_settings_backup(cx);
        })
        .unwrap();
        settle(&mut app);
        win.update(&mut app, |v, _, cx| {
            let id = offer(v).id.clone();
            v.allow_once(&id, cx);
        })
        .unwrap();
        settle(&mut app);
        let receipt = win
            .update(&mut app, |v, _, _| {
                assert!(matches!(&v.stock_backup, Some(Page::Saved(s)) if s.temporary));
                idle(v);
                let receipt = sample(v);
                receipt.verify(fixture::unit()).unwrap();
                // The watcher captured Simulated. Only exercise the USB exit guard.
                v.backend = Backend::Usb;
                receipt
            })
            .unwrap();
        check(&mut app, true);
        win.update(&mut app, |v, _, cx| {
            v.backend = Backend::Simulated;
            v.go_start(cx);
            assert!(v.flow.is_none() && v.stock_backup.is_none());
            v.backend = Backend::Usb;
        })
        .unwrap();
        check(&mut app, true);
        discard_sample(&receipt);

        win.update(&mut app, |v, _, _| {
            v.stock_backup = Some(Page::Limited(Stage::Working(Arc::new(
                std::sync::Mutex::new("Confirming removal".into()),
            ))));
        })
        .unwrap();
        check(&mut app, false);
        win.update(&mut app, |v, _, _| {
            v.stock_backup = None;
            v.maintain.run.running = true;
        })
        .unwrap();
        check(&mut app, false);
        win.update(&mut app, |v, _, _| {
            v.maintain.run.running = false;
            v.handset = Some(handset::Page::Installing("Fixture".into()));
        })
        .unwrap();
        check(&mut app, false);
        win.update(&mut app, |v, _, _| {
            v.handset = None;
            v.wifi.attempt = Attempt::Running {
                ssid: "Fixture".into(),
                started: std::time::Instant::now(),
            };
        })
        .unwrap();
        check(&mut app, false);
        win.update(&mut app, |v, _, _| v.wifi.attempt = Attempt::None)
            .unwrap();
        settle(&mut app);
        assert_eq!(exits.get(), 4, "blocked quits must never be replayed");
        check(&mut app, true);
    }

    #[test]
    fn automatic_read_only_choice_never_prompts_or_installs() {
        use export::Method::*;
        for (case, expected) in [
            ("good", HubArchive),
            ("no-tar", ComputerArchive),
            ("no-find", ComputerArchive),
        ] {
            let mut app = TestAppContext::single();
            let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
            win.update(&mut app, |v, w, cx| {
                v.open_on(&format!("install-backup-{case}"), w, cx);
                v.begin_settings_backup(cx);
            })
            .unwrap();
            settle(&mut app);
            win.update(&mut app, |v, _, _| {
                idle(v);
                let r = sample(v);
                assert_eq!(r.method(), expected);
                assert!(matches!(&v.stock_backup, Some(Page::Saved(s)) if !s.temporary));
                r.verify(fixture::unit()).unwrap();
                discard_sample(&r);
            })
            .unwrap();
        }
    }

    #[test]
    fn consent_is_per_attempt_and_installation_needs_a_separate_decision() {
        for case in ["no-tools", "no-metadata"] {
            let mut app = TestAppContext::single();
            let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
            win.update(&mut app, |v, w, cx| {
                v.open_on(&format!("install-backup-{case}"), w, cx);
                v.begin_settings_backup(cx);
            })
            .unwrap();
            settle(&mut app);
            let stale = win
                .update(&mut app, |v, w, cx| {
                    v.on_submit(&Submit, w, cx);
                    v.continue_from_backup(cx);
                    idle(v);
                    let id = offer(v).id.clone();
                    v.retry_backup(cx);
                    id
                })
                .unwrap();
            settle(&mut app);
            win.update(&mut app, |v, _, cx| {
                v.allow_once(&stale, cx);
                let id = offer(v).id.clone();
                assert!(!Arc::ptr_eq(&id, &stale));
                v.allow_once(&id, cx);
                v.allow_once(&id, cx);
                v.continue_from_backup(cx);
                v.cancel_backup(cx);
                v.go_start(cx);
                assert!(v.copying_stock());
                assert!(matches!(
                    v.stock_backup,
                    Some(Page::Limited(Stage::Working(_)))
                ));
                idle(v);
            })
            .unwrap();
            settle(&mut app);
            let receipt = win
                .update(&mut app, |v, w, cx| {
                    v.on_submit(&Submit, w, cx);
                    idle(v);
                    assert!(matches!(&v.stock_backup, Some(Page::Saved(s)) if s.temporary));
                    let r = sample(v);
                    r.verify(fixture::unit()).unwrap();
                    if case == "no-tools" {
                        std::fs::write(r.path().with_extension("tar.sha256"), b"changed").unwrap();
                    }
                    v.continue_from_backup(cx);
                    r
                })
                .unwrap();
            settle(&mut app);
            win.update(&mut app, |v, _, _| {
                idle(v);
                if case == "no-tools" {
                    assert!(matches!(v.stock_backup, Some(Page::Failed(_))));
                } else {
                    assert!(matches!(v.stock_backup, Some(Page::PreviewComplete)));
                }
            })
            .unwrap();
            discard_sample(&receipt);
        }
    }

    #[test]
    fn decline_and_changed_selection_discard_the_offer() {
        for declined in [true, false] {
            let mut app = TestAppContext::single();
            let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
            win.update(&mut app, |v, w, cx| {
                v.open_on("install-backup-no-metadata", w, cx);
                v.begin_settings_backup(cx);
            })
            .unwrap();
            settle(&mut app);
            win.update(&mut app, |v, _, cx| {
                let id = offer(v).id.clone();
                if declined {
                    v.go_start(cx)
                } else {
                    v.old_setup = Some(OldSetup::StartFresh)
                }
                v.allow_once(&id, cx);
                idle(v);
                assert!(matches!(
                    v.stock_backup,
                    None | Some(Page::Limited(Stage::Stopped(_, None)))
                ));
            })
            .unwrap();
        }
    }

    #[test]
    fn unconfirmed_removal_never_provides_install_approval() {
        let mut app = TestAppContext::single();
        let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
        win.update(&mut app, |v, w, cx| {
            v.open_on("install-backup-no-tools", w, cx);
            v.begin_settings_backup(cx);
        })
        .unwrap();
        settle(&mut app);
        win.update(&mut app, |v, _, cx| {
            let selected = offer(v).selected.clone();
            let r = fixture::capture(fixture::Case::Good, &fixture_dir(), &mut |_| {}).unwrap();
            for error in [
                ToolError::Failed(Problem::Readback),
                ToolError::CleanupUnconfirmed(Problem::Transfer),
                ToolError::SavedWithoutCleanup {
                    path: r.path().to_owned(),
                },
            ] {
                let saved = matches!(error, ToolError::SavedWithoutCleanup { .. });
                v.stock_backup = Some(compat::outcome(selected.clone(), Err(error)));
                v.continue_from_backup(cx);
                v.retry_backup(cx);
                idle(v);
                let Some(Page::Limited(Stage::Stopped(stop, path))) = &v.stock_backup else {
                    panic!("expected hard stop")
                };
                assert_eq!(path.as_deref(), saved.then_some(r.path()));
                let report = stop.diagnostic.report();
                assert!(!report.contains("tar"));
                assert!(report.ends_with(if saved {
                    "VerifiedCleanupUnconfirmed"
                } else if stop.diagnostic == Diagnostic::Temporary(Problem::Readback) {
                    "Temporary(Readback)"
                } else {
                    "CleanupUnconfirmed(Transfer)"
                }));
                r.verify(fixture::unit()).unwrap();
            }
            discard_sample(&r);
        })
        .unwrap();
    }
}

#[cfg(windows)]
#[test]
fn windows_backup_stays_on_a_local_drive_and_handles_unicode() {
    for path in [
        r"\\Mac\Home\Backup",
        r"\\server\share",
        "relative",
        r"C:\OneDrive - Example",
    ] {
        assert!(backup_root(Some(path.into())).is_err());
    }
    let local = tempfile::tempdir().unwrap();
    let base = local.path().join("Données privées");
    let root = backup_root(Some(base.clone())).unwrap();
    assert!(root.starts_with(&base));
    let receipt = fixture::capture(fixture::Case::Good, &root, &mut |_| {}).unwrap();
    receipt.verify(fixture::unit()).unwrap();
    let blocked = base.join("file in the way");
    std::fs::write(&blocked, "untouched").unwrap();
    let path = backup_root(Some(blocked.clone())).unwrap();
    assert_eq!(
        fixture::capture(fixture::Case::NoMetadata, &path, &mut |_| {}).unwrap_err(),
        export::Error::Local
    );
    assert_eq!(std::fs::read(blocked).unwrap(), b"untouched");
    receipt.verify(fixture::unit()).unwrap();
}

#[test]
fn diagnostic_is_independent_of_paths_hosts_and_error_text() {
    for (problem, code) in [
        (export::Error::Enumeration, "Enumeration"),
        (export::Error::FileMetadata, "FileMetadata"),
        (export::Error::ArchiveRead, "ArchiveRead"),
    ] {
        assert!(backup_problem(problem)
            .diagnostic
            .report()
            .ends_with(&format!(" / Export({code})")));
    }
    let mut stop = access_problem(&SshError::KnownHostsFile {
        path: "private-path".into(),
        reason: "sensitive-host".into(),
    });
    stop.title = "device-id".into();
    stop.detail = "ssh-output".into();
    let report = stop.diagnostic.report();
    assert!(report.ends_with("TrustMissing"));
    for secret in ["private-path", "sensitive-host", "device-id", "ssh-output"] {
        assert!(!report.contains(secret));
    }
    assert_ne!(
        backup_problem(export::Error::Archive).diagnostic,
        backup_problem(export::Error::Digest).diagnostic
    );
}

#[test]
fn bundled_tool_failures_keep_their_own_diagnostic() {
    use export::temporary::{Failure, Problem};
    let missing = missing_busybox();
    assert!(missing.diagnostic.report().ends_with(" / Temporary(Bundle)"));
    assert!(missing.detail.contains("Extract the whole Setup ZIP"));
    for (failure, code) in [
        (Failure::Failed(Problem::Storage), "Temporary(Storage)"),
        (Failure::Failed(Problem::Backup(export::Error::Read)), "Temporary(Backup(Read))"),
        (Failure::CleanupUnconfirmed(Problem::Probe), "CleanupUnconfirmed(Probe)"),
        (Failure::SavedWithoutCleanup { path: "private-path".into() }, "VerifiedCleanupUnconfirmed"),
    ] {
        let stop = helper_problem(failure);
        let report = stop.diagnostic.report();
        assert!(report.ends_with(&format!(" / {code}")), "{report}");
        assert!(!report.contains("private-path") && !stop.detail.contains("private-path"));
        if !code.starts_with("Temporary(Backup") {
            assert!(stop.detail.ends_with("Nothing was installed."), "{}", stop.detail);
        }
    }
    // A failure inside the tool keeps the matching backup title.
    assert_eq!(
        helper_problem(Failure::Failed(Problem::Backup(export::Error::Changed))).title,
        backup_problem(export::Error::Changed).title
    );
}

#[cfg(all(debug_assertions, target_os = "macos", desktop_owner))]
#[test]
fn consent_and_install_stay_separate_across_window_and_display_changes() {
    use gpui::VisualTestContext;
    let mut app = TestAppContext::single();
    let win = app.open_window(size(px(904.), px(768.)), |w, cx| {
        Setup::with_backend(Backend::Simulated, w, cx)
    });
    let mut screen = VisualTestContext::from_window(win.into(), &app);
    for (width, height, scale) in [
        (904., 768., 1.),
        (560., 520., 1.),
        (800., 620., 2.),
        (1280., 800., 2.),
    ] {
        screen.simulate_resize(size(px(width), px(height)));
        screen.simulate_scale_factor_change(scale);
        win.update(&mut app, |v, w, cx| {
            v.open_on("install-backup-no-metadata", w, cx);
            cx.notify();
        })
        .unwrap();
        settle(&mut app);
        let start = screen.debug_bounds("start").unwrap();
        win.update(&mut app, |v, w, cx| {
            assert_eq!(w.viewport_size(), size(px(width), px(height)));
            assert_eq!(w.scale_factor(), scale);
            v.begin_settings_backup(cx);
        })
        .unwrap();
        settle(&mut app);
        let allow = screen.debug_bounds("allow-once").unwrap();
        let retry = screen.debug_bounds("retry-read-only").unwrap();
        let stop = screen.debug_bounds("backup-stop").unwrap();
        let inside = |b: Bounds<gpui::Pixels>| {
            assert!(
                b.left() >= px(0.) && b.right() <= px(width),
                "{width} {b:?}"
            );
            assert!(b.size.width > px(0.) && b.size.height > px(0.));
        };
        for b in [allow, retry, stop] {
            inside(b);
        }
        assert!(!allow.intersects(&start) && !allow.intersects(&retry));
        assert!(stop.bottom() <= px(height));
        screen.simulate_keystrokes("enter enter");
        win.update(&mut app, |v, w, cx| {
            v.on_submit(&Submit, w, cx);
            idle(v);
            let Some(Page::Limited(compat::Stage::Offer(r))) = &v.stock_backup else {
                panic!("Submission advanced consent");
            };
            let id = r.id.clone();
            v.allow_once(&id, cx);
            v.allow_once(&id, cx);
        })
        .unwrap();
        settle(&mut app);
        let install = screen.debug_bounds("backup-continue").unwrap();
        let stop = screen.debug_bounds("backup-stop").unwrap();
        for b in [install, stop, screen.debug_bounds("backup-reveal").unwrap()] {
            inside(b);
        }
        assert!(install.bottom() <= px(height) && stop.bottom() <= px(height));
        assert!(!install.intersects(&stop) && !install.intersects(&start));
        assert!(
            !install.intersects(&allow),
            "{width}x{height} {install:?} {allow:?}"
        );
        screen.simulate_keystrokes("enter enter");
        win.update(&mut app, |v, w, cx| {
            v.on_submit(&Submit, w, cx);
            idle(v);
            let receipt = sample(v);
            v.go_start(cx);
            discard_sample(&receipt);
        })
        .unwrap();
        settle(&mut app);
    }
}

#[test]
fn queued_continue_cannot_approve_a_reopened_checkpoint() {
    let mut app = TestAppContext::single();
    let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
    win.update(&mut app, |v, w, cx| {
        v.open_on("install-backup-good", w, cx);
        v.begin_settings_backup(cx);
    })
    .unwrap();
    settle(&mut app);
    let receipt = win
        .update(&mut app, |v, _, cx| {
            let Some(Page::Saved(stale)) = v.stock_backup.take() else {
                panic!("expected saved preview");
            };
            let shown = Arc::new((*stale).clone());
            v.stock_backup = Some(Page::Saved(shown.clone()));
            v.continue_displayed(&stale, cx);
            assert!(matches!(v.stock_backup, Some(Page::Saved(_))));
            idle(v);
            v.continue_displayed(&shown, cx);
            v.continue_displayed(&shown, cx);
            assert!(matches!(v.stock_backup, Some(Page::Busy(_))));
            shown.receipt.clone().expect("expected backup receipt")
        })
        .unwrap();
    settle(&mut app);
    win.update(&mut app, |v, _, _| {
        idle(v);
        assert!(matches!(v.stock_backup, Some(Page::PreviewComplete)));
    })
    .unwrap();
    discard_sample(&receipt);
}

#[test]
fn lan_install_flow_probes_binds_identity_and_preserves_backup_gate() {
    let mut app = TestAppContext::single();
    let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
    win.update(&mut app, |v, w, cx| {
        v.detection = Detection::Looking;
        v.start_lan_install(w, cx);
        assert!(v.flow == Some(Flow::Install));
        assert!(!v.on_install_network());
        assert!(!v.looks_on_usb());
        let lan = v.lan_install.as_ref().unwrap();
        lan.ip.update(cx, |f, cx| f.set_text("192.168.1.51", cx));
        lan.serial
            .update(cx, |f, cx| f.set_text("", cx));
        v.probe_lan_install("pro-2400", cx);
    })
    .unwrap();
    settle(&mut app);
    win.update(&mut app, |v, w, cx| {
        let stock = v.lan_stock.as_ref().expect("Pro 2400 should be confirmed");
        assert_eq!(stock.model, "Pro 2400");
        assert_eq!(stock.skin, "115");
        assert!(v.on_install_network());
        v.go_to(WIFI, w, cx);
        v.go_to(INSTALL, w, cx);
        v.old_setup = Some(OldSetup::Keep);
        let target = v.backup_target().expect("LAN backup_target without USB");
        assert!(target.is_lan());
        assert_eq!(target.lan_model, Some("Pro 2400"));
        assert_eq!(target.address, "192.168.1.51");
        v.begin_settings_backup(cx);
    })
    .unwrap();
    settle(&mut app);
    let receipt = win
        .update(&mut app, |v, _, _| {
            let Some(Page::Saved(saved)) = &v.stock_backup else {
                panic!("expected saved LAN backup");
            };
            let mut changed_ip = v.install_target().unwrap();
            changed_ip.address = "192.168.1.52".into();
            assert!(!saved.selected.matches(&changed_ip, Backend::Simulated));
            let mut changed_model = v.install_target().unwrap();
            changed_model.lan_model = Some("Standard Hub");
            assert!(!saved.selected.matches(&changed_model, Backend::Simulated));
            let mut changed_unit = v.install_target().unwrap();
            changed_unit.unit = UnitId::from_serial("00000000000000-000001");
            assert!(!saved.selected.matches(&changed_unit, Backend::Simulated));
            saved.receipt.clone().expect("expected backup receipt")
        })
        .unwrap();
    discard_sample(&receipt);
}
