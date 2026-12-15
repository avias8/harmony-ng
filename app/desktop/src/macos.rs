//! What the setup app needs only on macOS: the menu bar (Command-Q, and an Edit menu whose
//! commands reach the text fields), and the Harmony-NG folder when the system runs the app from a
//! copy of it.

use std::path::{Path, PathBuf};

use gpui::{App, KeyBinding, Menu, MenuItem, OsAction};
use hng_core::hub::backup;

use crate::text_field::{Copy, Cut, Paste, SelectAll};
use crate::Quit;

fn bind_quit(cx: &mut App, quit: impl Fn(&App) + Clone + 'static) {
    cx.on_action(move |_: &Quit, cx| {
        // GPUI takes the active window out of App during action dispatch.
        // Read every window once it is back, still refusing unknown/busy state.
        let quit = quit.clone();
        cx.defer(move |cx| {
            #[cfg(feature = "owner-setup")]
            if cx
                .windows()
                .iter()
                .filter_map(|w| w.downcast::<crate::Setup>())
                .any(|window| !window.read(cx).is_ok_and(|setup| setup.can_close()))
            {
                return;
            }
            quit(cx)
        });
    });
    cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
}

/// The app menu and the Edit menu. macOS shows the Edit commands' keys from the text fields'
/// bindings (`text_field::bind_keys`).
pub fn menus(cx: &mut App) {
    bind_quit(cx, App::quit);
    cx.set_menus(vec![
        Menu {
            name: "Harmony-NG Setup".into(),
            items: vec![MenuItem::action("Quit Harmony-NG Setup", Quit)],
            disabled: false,
        },
        Menu {
            name: "Edit".into(),
            items: vec![
                MenuItem::os_action("Cut", Cut, OsAction::Cut),
                MenuItem::os_action("Copy", Copy, OsAction::Copy),
                MenuItem::os_action("Paste", Paste, OsAction::Paste),
                MenuItem::separator(),
                MenuItem::os_action("Select All", SelectAll, OsAction::SelectAll),
            ],
            disabled: false,
        },
    ]);
}

/// A downloaded app opened where it was unpacked runs from a random read-only copy (App
/// Translocation), away from the Harmony-NG folder it sits in. The folder is then found from the
/// app's real place, and named to `hng-core` with [`backup::FOLDER_ENV`]. Called at the start of
/// `main`, before any other thread.
pub fn find_folder_when_translocated() {
    if std::env::var_os(backup::FOLDER_ENV).is_some() {
        return;
    }
    let Some(bundle) = std::env::current_exe().ok().as_deref().and_then(bundle_of) else {
        return;
    };
    let Some(original) = translocation::original_path(&bundle) else {
        return;
    };
    let starts = original.parent().map(Path::to_owned);
    let starts = starts
        .as_deref()
        .and_then(backup::packaged_folder)
        .into_iter()
        .chain(starts);
    if let Some(folder) = backup::find_harmony_folder(None, starts) {
        std::env::set_var(backup::FOLDER_ENV, folder);
    }
}

/// Resolve only the package beside this app, including Gatekeeper translocation.
/// Never choose a helper from the working directory or an environment override.
#[cfg(feature = "owner-setup")]
pub(crate) fn bundled_archiver() -> Option<PathBuf> {
    let bundle = bundle_of(&std::env::current_exe().ok()?)?;
    let original = translocation::original_path(&bundle).unwrap_or(bundle);
    Some(backup::packaged_folder(original.parent()?)?.join("tools/bin/busybox"))
}

/// The `.app` that holds `exe`.
fn bundle_of(exe: &Path) -> Option<PathBuf> {
    exe.ancestors()
        .find(|p| p.extension().is_some_and(|e| e == "app"))
        .map(Path::to_owned)
}

mod translocation {
    //! The Security framework's calls for App Translocation (macOS 10.12 and later).
    use std::os::raw::c_void;
    use std::path::{Path, PathBuf};

    use core_foundation::base::TCFType;
    use core_foundation::url::{CFURLRef, CFURL};

    #[link(name = "Security", kind = "framework")]
    extern "C" {
        fn SecTranslocateIsTranslocatedURL(
            path: CFURLRef,
            is_translocated: *mut bool,
            error: *mut *mut c_void,
        ) -> bool;
        fn SecTranslocateCreateOriginalPathForURL(
            translocated: CFURLRef,
            error: *mut *mut c_void,
        ) -> CFURLRef;
    }

    /// Where the bundle at `path` really is, when the system runs it from a translocated copy.
    pub fn original_path(path: &Path) -> Option<PathBuf> {
        let url = CFURL::from_path(path, true)?;
        let mut translocated = false;
        // SAFETY: `url` is a valid CFURL for the call; the error out-pointer may be null.
        let asked = unsafe {
            SecTranslocateIsTranslocatedURL(
                url.as_concrete_TypeRef(),
                &mut translocated,
                std::ptr::null_mut(),
            )
        };
        if !asked || !translocated {
            return None;
        }
        // SAFETY: as above; a non-null result is a CFURL we own (the Create rule).
        let original = unsafe {
            SecTranslocateCreateOriginalPathForURL(url.as_concrete_TypeRef(), std::ptr::null_mut())
        };
        if original.is_null() {
            return None;
        }
        // SAFETY: non-null and owned, per the Create rule.
        unsafe { CFURL::wrap_under_create_rule(original) }.to_path()
    }
}

/// GPUI's drawn fields have no native NSTextField for macOS to fill. Ask
/// Passwords explicitly, only for an existing account on a real Hub.
pub fn autofill_button(cx: &mut gpui::Context<crate::Setup>) -> impl gpui::IntoElement {
    use crate::flows::{Flow, WORK};
    use crate::install::Stop;

    crate::secondary_button(
        "hub-autofill",
        "AutoFill with Passwords",
        cx,
        |setup, _, cx| {
            let flow = setup.flow;
            let attempt = setup.login.attempt.clone();
            let host = match flow {
                Some(Flow::Plugins) => setup.plugins.host.clone(),
                Some(Flow::Remotes) => setup.remotes.host.clone(),
                _ => None,
            };
            let Some(host) = host else { return };
            let task = cx.spawn(async move |this, cx| {
                let result = hng_apple_passwords::pick().await;
                this.update(cx, |setup, cx| {
                    if setup.flow != flow
                        || setup.step != WORK
                        || !setup.login.attempt.current(&attempt)
                        || !setup.show_login()
                    {
                        return;
                    }
                    let problem = match flow {
                        Some(Flow::Plugins) => {
                            let p = &mut setup.plugins;
                            if p.host.as_ref() != Some(&host)
                                || p.busy.is_some()
                                || !p.auth.as_ref().is_some_and(|a| a.auth_enabled)
                                || p.session.as_ref().is_some_and(|s| s.signed_in())
                            {
                                return;
                            }
                            &mut p.problem
                        }
                        Some(Flow::Remotes) => {
                            let r = &mut setup.remotes;
                            if r.host.as_ref() != Some(&host)
                                || r.busy.is_some()
                                || r.session.is_some()
                            {
                                return;
                            }
                            &mut r.problem
                        }
                        _ => return,
                    };
                    match result {
                        Ok(Some(login)) => {
                            setup.login.autofill(&login.username, &login.password, cx);
                            *problem = None;
                        }
                        Ok(None) => return,
                        Err(help) => *problem = Some(Stop::new("AutoFill unavailable", help)),
                    }
                    cx.notify();
                })
                .ok();
            });
            setup._work.push(task);
        },
    )
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    #[cfg(feature = "owner-setup")]
    #[test]
    fn quit_from_menu_and_keyboard_after_a_backup_failure() {
        use crate::{detect::Backend, stock_backup::Page, Quit, Setup};
        use gpui::TestAppContext;
        use std::{cell::Cell, rc::Rc, time::Duration};

        let mut app = TestAppContext::single();
        // GPUI's test platform ignores quit. Count actual calls to the exit hook.
        let exits = Rc::new(Cell::new(0));
        let counter = exits.clone();
        app.update(|cx| super::bind_quit(cx, move |_| counter.set(counter.get() + 1)));
        let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
        win.update(&mut app, |setup, w, cx| {
            setup.open_on("install-backup-no-metadata", w, cx);
            setup.begin_settings_backup(cx);
        })
        .unwrap();
        app.run_until_parked();
        app.executor().advance_clock(Duration::from_secs(1));
        app.run_until_parked();
        win.update(&mut app, |setup, _, _| {
            assert!(matches!(setup.stock_backup, Some(Page::Limited(_))));
            // The window's watcher captured the simulated backend. Exercise
            // the real exit guard without ever starting a USB operation.
            setup.backend = Backend::Usb;
            assert!(setup.can_close());
        })
        .unwrap();
        app.refresh().unwrap();
        app.dispatch_action(win.into(), Quit);
        app.simulate_keystrokes(win.into(), "cmd-q");
        assert_eq!(exits.get(), 2, "both quit routes should reach the platform");

        for page in [
            Page::Busy(Default::default()),
            Page::Cancelling(Default::default()),
        ] {
            let previous = win
                .update(&mut app, |setup, _, _| setup.stock_backup.replace(page))
                .unwrap();
            app.dispatch_action(win.into(), Quit);
            app.simulate_keystrokes(win.into(), "cmd-q");
            assert_eq!(exits.get(), 2, "backup and cleanup must block both routes");
            win.update(&mut app, |setup, _, _| setup.stock_backup = previous)
                .unwrap();
        }
        win.update(&mut app, |setup, _, _| setup.install.running = true)
            .unwrap();
        app.dispatch_action(win.into(), Quit);
        app.simulate_keystrokes(win.into(), "cmd-q");
        assert_eq!(
            exits.get(),
            2,
            "a running installation must block both routes"
        );

        win.update(&mut app, |setup, _, cx| {
            setup.install.running = false;
            setup.backend = Backend::Simulated;
            setup.go_start(cx);
        })
        .unwrap();
        app.simulate_keystrokes(win.into(), "cmd-q");
        assert_eq!(exits.get(), 3, "Stop here must leave Setup quittable");
    }

    #[test]
    fn the_bundle_of_the_program() {
        let exe = Path::new("/x/Harmony-NG/Harmony-NG Setup.app/Contents/MacOS/harmony-ng-setup");
        assert_eq!(
            super::bundle_of(exe).as_deref(),
            Some(Path::new("/x/Harmony-NG/Harmony-NG Setup.app"))
        );
        assert_eq!(
            super::bundle_of(Path::new("/x/target/debug/harmony-ng-setup")),
            None
        );
    }

    #[test]
    fn a_bundle_that_is_not_translocated() {
        assert_eq!(
            super::translocation::original_path(&std::env::temp_dir()),
            None
        );
    }
}
