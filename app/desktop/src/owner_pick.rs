//! Choosing another owner key for one Hub or remote (full Setup).
//!
//! Setup logs in with the key remembered for the device (`~/.ssh/harmony_ng_owner_keys`), else
//! the newest `harmony_owner_*` key, and tries the other owner keys on this computer when the
//! device refuses it (`hng_core::owner_key`). This is the way to name the key outright: one that
//! is somewhere else, or one with a name Setup does not look for. A choice for a Hub whose factory
//! identity is known is remembered at once; otherwise it is remembered when the device takes it.
use super::*;
use hng_core::hub::unit_id::UnitId;
use hng_core::owner_key;
use std::path::PathBuf;

/// The device a key is chosen for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PickFor {
    /// A Hub; its factory identity when Setup already read it over USB.
    Hub(Option<UnitId>),
    Remote,
}

impl PickFor {
    fn noun(self) -> &'static str {
        match self {
            Self::Hub(_) => "Hub",
            Self::Remote => "remote",
        }
    }
}

/// The key chosen in this flow, and why the last choice could not be used.
#[derive(Default)]
pub(crate) struct OwnerPick {
    pub key: Option<PathBuf>,
    problem: Option<String>,
    /// Invalidates a file dialog left open across a reset.
    generation: Arc<()>,
}

impl OwnerPick {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Checks a chosen file and, for a Hub whose identity is known, remembers it for that Hub.
/// Returns the private key's path.
pub(crate) fn accept(path: &std::path::Path, device: PickFor) -> Result<PathBuf, String> {
    let key = owner_key::open(path).map_err(|e| format!("{e}."))?;
    if let PickFor::Hub(Some(unit)) = device {
        let dir = owner_key::ssh_dir().map_err(|e| format!("{e}."))?;
        owner_key::remember(&dir, &owner_key::Device::hub(unit), &key.private_path)
            .map_err(|e| format!("The choice could not be saved: {e}."))?;
    }
    Ok(key.private_path)
}

impl Setup {
    pub(crate) fn choose_owner_key(&mut self, device: PickFor, cx: &mut Context<Self>) {
        if self.backend == Backend::Simulated {
            self.owner_pick.key = Some("Example owner key".into());
            self.owner_pick.problem = None;
            cx.notify();
            return;
        }
        let generation = self.owner_pick.generation.clone();
        let choice = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Use this key".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = choice.await else {
                return;
            };
            let [path] = paths.as_slice() else {
                return;
            };
            let result = accept(path, device);
            let _ = this.update(cx, |view, cx| {
                if !Arc::ptr_eq(&generation, &view.owner_pick.generation) {
                    return;
                }
                match result {
                    Ok(key) => {
                        view.owner_pick.key = Some(key);
                        view.owner_pick.problem = None;
                    }
                    Err(problem) => view.owner_pick.problem = Some(problem),
                }
                // a failed look or check is retried with the new key by the person
                view.maintain.problem = None;
                cx.notify();
            });
        })
        .detach();
    }

    /// The row with the key in use and the way to choose another.
    pub(crate) fn owner_pick_row(&self, device: PickFor, cx: &mut Context<Self>) -> AnyElement {
        let noun = device.noun();
        let name = self
            .owner_pick
            .key
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned());
        let note = match (&self.owner_pick.problem, &name) {
            (Some(problem), _) => problem.clone(),
            (None, Some(name)) => {
                format!("Using {name} for this {noun}. Setup remembers the key each {noun} takes.")
            }
            (None, None) => format!(
                "Setup uses the key this {noun} took before, else the newest harmony_owner key in \
                 .ssh, and tries your other owner keys (also in .ssh/harmony) if it is refused."
            ),
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(secondary_button(
                        "owner-key-pick",
                        "Use another owner key…",
                        cx,
                        move |view, _, cx| view.choose_owner_key(device, cx),
                    ))
                    .when_some(name, |row, name| {
                        row.child(div().flex_1().min_w_0().truncate().child(name))
                    }),
            )
            .child(
                div()
                    .text_size(px(14.))
                    .text_color(if self.owner_pick.problem.is_some() {
                        theme::warning()
                    } else {
                        theme::text_variant()
                    })
                    .child(note),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chosen_key_must_be_a_usable_ed25519_pair() {
        let dir = tempfile::tempdir().unwrap();
        assert!(accept(&dir.path().join("missing"), PickFor::Remote).is_err());
        let made = owner_key::create(dir.path()).unwrap();
        assert_eq!(
            accept(&made.public_path, PickFor::Remote).unwrap(),
            made.private_path
        );
        std::fs::write(dir.path().join("rsa"), "x").unwrap();
        std::fs::write(dir.path().join("rsa.pub"), "ssh-rsa AAAAB3NzaC1yc2E x\n").unwrap();
        assert!(accept(&dir.path().join("rsa"), PickFor::Remote).is_err());
    }
}
