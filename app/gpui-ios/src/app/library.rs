//! Native device picker. Only a small set of Hub routes can cross this bridge.
//! No local authentication material is passed to the public catalog clients.
use super::{Context, HngApp, Hub};
use serde_json::{Value, json};
use std::ffi::{CStr, CString, c_char, c_void};

struct Session {
    hub: Hub,
    finished: async_channel::Sender<()>,
}

unsafe extern "C" {
    fn hng_device_library(
        handle: *mut c_void,
        request: unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> *mut c_char,
        release: unsafe extern "C" fn(*mut c_void),
    );
}

unsafe extern "C" fn request(
    session: *mut c_void,
    route: *const c_char,
    body: *const c_char,
) -> *mut c_char {
    // SAFETY: LibrarySession keeps the boxed Session alive for the entire call.
    let hub = unsafe { &(*session.cast::<Session>()).hub };
    let route = unsafe { CStr::from_ptr(route) }.to_str().unwrap_or("");
    let response = match (route, body.is_null()) {
        ("inventory" | "activities", true) => hub.get(&format!("/api/{route}")),
        ("device-save" | "commands-batch" | "activity-save", false) => {
            let data = unsafe { CStr::from_ptr(body) }.to_bytes();
            let Ok(fields @ Value::Object(_)) = serde_json::from_slice(data) else {
                return std::ptr::null_mut();
            };
            hub.post(&format!("/api/{route}"), fields)
        }
        _ => return std::ptr::null_mut(),
    };
    let value = response.unwrap_or_else(|error| json!({"error":error.to_string()}));
    let Ok(text) = CString::new(value.to_string()) else {
        return std::ptr::null_mut();
    };
    // Swift releases the result with free().
    unsafe { libc::strdup(text.as_ptr()) }
}

unsafe extern "C" fn release(session: *mut c_void) {
    // SAFETY: exactly once from LibrarySession.deinit after all requests finish.
    let session = unsafe { Box::from_raw(session.cast::<Session>()) };
    let _ = session.finished.try_send(());
}

impl HngApp {
    pub(super) fn open_library(&mut self, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.clone() else { return };
        if self.login.as_ref().is_some_and(|l| l.role != "admin") {
            return;
        }
        let (finished, rx) = async_channel::bounded(1);
        let session = Box::into_raw(Box::new(Session { hub, finished }));
        // GPUI click handlers run on the main thread.
        unsafe { hng_device_library(session.cast(), request, release) };
        self.tasks.push(cx.spawn(async move |this, cx| {
            let _ = rx.recv().await;
            let _ = this.update(cx, |this, cx| this.reload(true, cx));
        }));
    }
}
