//! Leaving a screen that covers the main window, and the keys of the window as a whole.
use super::*;
use crate::ui::{button, card, small, Style};

actions!(companion, [Save, Refresh, NewActivity, Find]);

/// Ctrl on Windows and Linux, Command on a Mac.
#[cfg(target_os = "macos")]
macro_rules! main_key {
    () => {
        "cmd"
    };
}
#[cfg(not(target_os = "macos"))]
macro_rules! main_key {
    () => {
        "ctrl"
    };
}

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(concat!(main_key!(), "-s"), Save, Some("Companion")),
        KeyBinding::new(concat!(main_key!(), "-r"), Refresh, Some("Companion")),
        KeyBinding::new("f5", Refresh, Some("Companion")),
        KeyBinding::new(concat!(main_key!(), "-n"), NewActivity, Some("Companion")),
        KeyBinding::new(concat!(main_key!(), "-f"), Find, Some("Companion")),
    ]);
}

/// The key that does the same as the button with this label, as a tooltip names it.
pub fn key_name(label: &str) -> Option<String> {
    let key = match label {
        "Create activity" => "N",
        "Refresh" => "R",
        "Cancel" | "Close" | "Done" | "Back" => return Some("Esc".into()),
        _ => return None,
    };
    Some(if cfg!(target_os = "macos") {
        format!("⌘{key}")
    } else {
        format!("Ctrl+{key}")
    })
}

impl Companion {
    fn covered(&self) -> bool {
        self.editor.is_some()
            || self.mapper.is_some()
            || self.library.is_some()
            || self.plugins.is_some()
    }

    /// Goes back to the main window. Changes that are not saved are asked about first,
    /// however often this is called: only the question's own button drops them.
    pub fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending.is_some() {
            return;
        }
        let changed = self.editor.as_ref().is_some_and(|e| e.changed(cx))
            || self.mapper.as_ref().is_some_and(|d| d.dirty());
        if changed {
            self.leaving = true;
        } else {
            self.discard(window, cx);
        }
        cx.notify()
    }

    fn discard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // While a save is on its way, whether it fails decides if there is still something to lose.
        if self.pending.is_some() {
            return;
        }
        self.leaving = false;
        self.editor = None;
        self.mapper = None;
        self.problem = None;
        window.focus(&self.pad, cx);
        cx.notify()
    }

    pub fn close_plugins(&mut self, cx: &mut Context<Self>) {
        self.plugins = None;
        if !self.demo() {
            self.refresh(cx)
        }
        cx.notify()
    }

    /// The question of [`Self::leave`].
    pub fn leaving_card(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.leaving.then(|| {
            div()
                .flex_none()
                .px(px(16.))
                .pt(px(12.))
                .child(
                    card()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(10.))
                        .py(px(12.))
                        .child(
                            small("Leave without saving your changes?")
                                .flex_1()
                                .min_w(px(200.))
                                .text_color(theme::text()),
                        )
                        .child(button(
                            "keep-editing",
                            "Keep editing",
                            Style::Normal,
                            true,
                            cx,
                            |this, _, cx| {
                                this.leaving = false;
                                cx.notify()
                            },
                        ))
                        .child(button(
                            "discard-changes",
                            "Discard changes",
                            Style::Danger,
                            self.pending.is_none(),
                            cx,
                            |this, window, cx| this.discard(window, cx),
                        )),
                )
                .into_any_element()
        })
    }

    /// Escape takes back the topmost thing. Tells whether there was one.
    pub fn step_back(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.menu || self.sidebar {
            self.menu = false;
            self.sidebar = false;
        } else if self.leaving && (self.editor.is_some() || self.mapper.is_some()) {
            self.leaving = false;
        } else if let Some(panel) = &self.library {
            panel.clone().update(cx, |panel, cx| panel.back(cx));
        } else if let Some(page) = &self.plugins {
            if page.idle() {
                self.close_plugins(cx)
            }
        } else if self.editor.is_some() || self.mapper.is_some() {
            self.leave(window, cx)
        } else if self.hub.is_some() && !self.filter.read(cx).text().is_empty() {
            set(&self.filter, "", cx);
            window.focus(&self.pad, cx)
        } else {
            return false;
        }
        cx.notify();
        true
    }

    pub fn on_save(&mut self, _: &Save, _: &mut Window, cx: &mut Context<Self>) {
        if self.editor.is_some() {
            self.save(cx)
        } else if self.mapper.is_some() {
            self.save_map(cx)
        }
    }
    pub fn on_refresh(&mut self, _: &Refresh, _: &mut Window, cx: &mut Context<Self>) {
        if self.hub.is_none() {
            if self.login.is_none() {
                self.discover(cx)
            }
        } else if self.plugins.as_ref().is_some_and(|page| page.idle()) {
            self.fetch_plugins(false, cx)
        } else if !self.covered() && !self.demo() {
            self.refresh(cx)
        }
    }
    pub fn on_new(&mut self, _: &NewActivity, window: &mut Window, cx: &mut Context<Self>) {
        if self.hub.is_some() && !self.covered() {
            self.open_editor(true, window, cx)
        }
    }
    pub fn on_find(&mut self, _: &Find, window: &mut Window, cx: &mut Context<Self>) {
        if self.covered() || !matches!(self.page, Page::Device(_)) {
            return;
        }
        if self.tab == Tab::Pad && !self.split() {
            self.tab = Tab::Commands
        }
        window.focus(&self.filter.read(cx).focus_handle(cx), cx);
        cx.notify()
    }
}

#[test]
fn changes_that_are_not_saved_are_asked_about() {
    let mut cx = gpui::TestAppContext::single();
    cx.update(bind_keys);
    let win = cx.add_window(|window, cx| Companion::new(window, cx, true, None));
    win.update(&mut cx, |app, w, cx| {
        app.page = Page::Device("1".into());
        app.open_editor(false, w, cx);
        assert!(
            app.step_back(w, cx) && app.editor.is_none(),
            "nothing to lose"
        );

        app.open_editor(false, w, cx);
        app.editor.as_mut().unwrap().draft.value["hideOnRemote"] = serde_json::json!(true);
        app.step_back(w, cx);
        assert!(app.leaving && app.editor.is_some());
        app.step_back(w, cx);
        assert!(!app.leaving && app.editor.is_some(), "Escape keeps editing");
        app.leave(w, cx);
        app.leave(w, cx);
        assert!(
            app.leaving && app.editor.is_some(),
            "a double click on Close keeps the changes"
        );
        app.pending = Some("Saving");
        app.discard(w, cx);
        assert!(app.editor.is_some(), "a save on its way may still fail");
        app.pending = None;
        app.discard(w, cx);
        assert!(!app.leaving && app.editor.is_none());

        app.open_editor(true, w, cx);
        assert!(
            app.step_back(w, cx) && app.editor.is_none(),
            "an empty activity"
        );
        assert!(!app.step_back(w, cx));
    })
    .unwrap();
}
