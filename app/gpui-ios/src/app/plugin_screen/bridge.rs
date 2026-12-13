//! The Hub only exposes initial codes to Setup via the owner's SSH session.
//! Decode the owner's setup text locally. Never log, persist or upload a payload.
use super::*;
use hng_plugins::matter;

pub(super) struct Recovery {
    input: Entity<TextInput>,
    codes: Option<(String, Option<matter::Qr>)>,
    invalid: bool,
}

// Weak-linked for the app's iOS 15 deployment target. The payload initializer
// and QR conversion are available from iOS 17.6.
#[cfg(target_os = "ios")]
fn decode(text: &str) -> Option<(String, Option<matter::Qr>)> {
    use objc2::{
        msg_send,
        rc::{Allocated, Retained},
        runtime::{AnyClass, AnyObject},
        sel,
    };
    use objc2_foundation::NSString;
    let class = AnyClass::get(c"MTRSetupPayload")?;
    let source = NSString::from_str(text);
    // SAFETY: MTRSetupPayload.h declares these NSString accessors and initializer.
    // The class and selector are checked on older systems before use.
    unsafe {
        let supported: bool = msg_send![class,instancesRespondToSelector:sel!(initWithPayload:)];
        if !supported {
            return None;
        }
        let allocated: Allocated<AnyObject> = msg_send![class, alloc];
        let payload: Option<Retained<AnyObject>> = msg_send![allocated,initWithPayload:&*source];
        let payload = payload?;
        let manual: Option<Retained<NSString>> = msg_send![&*payload, manualEntryCode];
        let qr: Option<Retained<NSString>> = msg_send![&*payload, qrCodeString];
        Some((
            matter::manual_code(&manual?.to_string())?,
            qr.and_then(|v| matter::qr(&v.to_string())),
        ))
    }
}

fn recover(text: &str) -> Option<(String, Option<matter::Qr>)> {
    let text = text.trim();
    if let Some(code) = matter::manual_code(text) {
        return Some((code, None));
    }
    if !text.starts_with("MT:") || text.len() > 256 || text.contains('*') {
        return None;
    }
    #[cfg(target_os = "ios")]
    return decode(text);
    #[cfg(not(target_os = "ios"))]
    None
}

impl Recovery {
    pub(super) fn new(cx: &mut Context<HngApp>) -> Self {
        Self {
            input: device::input("MT:… or manual code", true, cx),
            codes: None,
            invalid: false,
        }
    }
    pub(super) fn view(&self, cx: &mut Context<HngApp>) -> Div {
        let mut body = heading(
            "Pair with Matter",
            "For a bridge already in a home, use that home’s pairing mode to add another controller.",
        );
        if let Some((manual, qr)) = &self.codes {
            let mut display = card()
                .items_center()
                .child(row_title("Manual pairing code"))
                .child(ui::screen_title(manual.clone()));
            if let Some(qr) = qr {
                display = display.child(qr_code(qr))
            }
            body=body.child(display).child(ui::subtitle("In Home, choose Add Accessory and enter the code, or scan the QR code from another device."))
                .child(ui::button("clear-codes","Hide codes",Tone::Tonal).on_click(cx.listener(|this,_:&ClickEvent,_,cx|this.close_plugins(cx))));
        } else {
            body=body.child(card().child(row_title("First home"))
                .child(ui::subtitle("Open Matter in Mac Setup and select Show pairing code. Only use the code while Setup shows the unpaired bridge is ready."))
                .child(ui::subtitle("Enter the setup text for both codes on iOS 17.6 or later. If only the 11 digits are available, use manual pairing."))
                .child(self.input.clone())
                .when(self.invalid,|d|d.child(ui::subtitle("Check the setup text or use the 11-digit code.").text_color(theme::error())))
                .child(ui::button("show-codes","Show pairing code",Tone::Filled)
                    .on_click(cx.listener(|this,_:&ClickEvent,w,cx|{
                        w.dismiss_virtual_keyboard();
                        let Some(bridge)=&mut this.plugins.bridge else{return};
                        bridge.codes=recover(&bridge.input.read(cx).text());
                        bridge.invalid=bridge.codes.is_none();
                        bridge.input.update(cx,|f,cx|f.set_text("",cx));
                        if !bridge.invalid{
                            this.plugins.work=Some(cx.spawn(async move|this,cx|{
                                cx.background_executor().timer(std::time::Duration::from_secs(60)).await;
                                this.update(cx,|this,cx|{this.plugins.bridge=None;cx.notify()}).ok();
                            }));
                        }
                        cx.notify();
                    })))).child(ui::subtitle("Codes stay on this device and disappear after one minute. If the window closed, use Pair again in Setup."));
        }
        body
    }
}

#[test]
fn accepts_manual_format_without_fabricating_a_qr() {
    let (code, qr) = recover("3497-011-2332").unwrap();
    assert_eq!(code, "3497-011-2332");
    assert!(qr.is_none());
    assert!(recover("incomplete").is_none());
    assert!(recover("MT:A*B").is_none());
}
fn qr_code(qr: &matter::Qr) -> impl IntoElement {
    let module = (220.0 / (qr.size + 8) as f32).floor();
    let mut code = div()
        .flex_none()
        .flex()
        .flex_col()
        .p(px(module * 4.0))
        .rounded(px(8.0))
        .bg(gpui::rgb(0xffffff));
    for y in 0..qr.size {
        let mut row = div().flex().h(px(module));
        let mut x = 0;
        while x < qr.size {
            let dark = qr.is_dark(x, y);
            let start = x;
            while x < qr.size && qr.is_dark(x, y) == dark {
                x += 1;
            }
            let run = div().h_full().w(px(module * (x - start) as f32));
            row = row.child(if dark {
                run.bg(gpui::rgb(0x000000))
            } else {
                run
            });
        }
        code = code.child(row);
    }
    code
}

// The public Matter example already exercised by the shared library.
// Check the weak-linked framework without rendering a pairing secret.
#[cfg(all(target_os = "ios", target_abi = "sim", debug_assertions))]
pub(super) fn verify_example() {
    let (manual, qr) = recover("MT:Y.K9042C00KA0648G00").expect("Matter example must decode");
    assert!(qr.is_some() && manual == "3497-011-2332");
}
