//! Stateless Mac adapter to the same Apple TV workflow as Setup and iOS.
//! The view owns the original snapshot until final readback. Nothing here sends requests.
use hng_plugins::{
    api::Call,
    pair::{
        self,
        apple_tv::{self, Choice, Inventory},
        AppleTvTarget, Next,
    },
    release_library, Entry, OnHub,
};
use serde_json::{json, Value};

const CHANGED: &str = "The Apple TV plugin changed. Refresh and start again.";
const BAD: &str = "Refresh Apple TV setup and try again.";

fn plugin(raw: &Value) -> Result<Entry, &'static str> {
    let hub = OnHub::inventory(raw).map_err(|_| BAD)?;
    if !hub.active("apple-tv")
        || raw["plugins"].as_array().is_some_and(|rows| {
            rows.iter()
                .any(|r| r["id"] == "apple-tv" && r["update_pending"] == true)
        })
    {
        return Err("Start the Apple TV plugin and finish any pending update first.");
    }
    release_library(vec![], &hub)
        .into_iter()
        .find(|e| e.id() == "apple-tv" && e.device_setup().is_some())
        .ok_or("Use the supported Apple TV plugin with four-digit pairing.")
}

fn devices(data: &Value) -> Result<Inventory, &'static str> {
    apple_tv::read(200, data.to_string().as_bytes()).map_err(|_| "Refresh the Hub’s devices.")
}
fn write(call: Call) -> Result<Value, &'static str> {
    let path = match call.path {
        "/api/plugins/pair" => "pair",
        "/ir/new-device" => "new",
        "/api/device-save" => "update",
        _ => return Err(BAD),
    };
    Ok(json!({"operation":path,"body":call.body.ok_or(BAD)?}))
}
fn saved(data: &Value) -> Result<String, &'static str> {
    pair::read_saved(200, data.to_string().as_bytes())
        .map_err(|_| "Save unconfirmed. Refresh devices before trying again.")
}
fn choice_data(inv: &Inventory, choice: &Choice) -> Value {
    let (kind, id) = match choice {
        Choice::New => ("new", ""),
        Choice::Use(s) => ("use", s.as_str()),
        Choice::Combine(s) => ("combine", s.as_str()),
        Choice::Finish(s) => ("finish", s.as_str()),
    };
    json!({"kind":kind,"id":id,"name":inv.name(id)})
}
pub fn render(input: &Value) -> Result<Value, String> {
    evaluate(input).map_err(str::to_owned)
}
fn evaluate(i: &Value) -> Result<Value, &'static str> {
    let text = |k: &str| i[k].as_str().unwrap_or_default();
    let op = text("op");
    let entry = plugin(&i["plugins"])?;
    let (installed, definition) = entry.device_setup().ok_or(CHANGED)?;
    let spec = installed.pairing().ok_or(CHANGED)?;
    let inv = devices(&i["before"])?;
    if op == "load" {
        return Ok(json!({"saved":inv.saved().map(|(name,t)|json!({
            "name":name,"host":t.host(),"port":t.port()
        })).collect::<Vec<_>>()}));
    }
    let target = AppleTvTarget::parse(text("host"), text("port"))?;
    let choices = inv.choices(&target)?;
    if matches!(op, "start" | "pin" | "save" | "verify" | "finish") {
        if plugin(&i["currentPlugins"])?.installed != entry.installed {
            return Err(CHANGED);
        }
        if matches!(op, "start" | "pin" | "save") && devices(&i["current"])? != inv {
            return Err("The device list changed. Refresh and choose again.");
        }
    }
    if op == "start" || op == "pin" {
        let pin = if op == "pin" {
            let code = text("code");
            if code.len() != 4 || !code.bytes().all(|b| b.is_ascii_digit()) {
                return Err("Enter the four digits shown on Apple TV.");
            }
            Some(code)
        } else {
            None
        };
        return write(target.request(spec, pin));
    }
    let mut config = definition.config(&[
        ("host".into(), target.host().to_owned()),
        ("port".into(), target.port().to_string()),
    ]);
    if i["reuse"] == true {
        if !inv.saved().any(|(_, t)| t == target) {
            return Err("Choose a saved Apple TV.");
        }
    } else {
        let answer = pair::read(200, i["answer"].to_string().as_bytes()).map_err(|_| BAD)?;
        match pair::next(spec.kind, &answer, i["submitted"] == true) {
            Next::EnterCode if op == "review" => return Ok(json!({"needsCode":true})),
            Next::Done(fields) => config.extend(fields),
            _ => return Err("Couldn’t confirm pairing. Check the address and request a new code."),
        }
    }
    if op == "review" {
        return Ok(
            json!({"options":choices.iter().map(|c|choice_data(&inv,c)).collect::<Vec<_>>()}),
        );
    }
    let choice = choices
        .iter()
        .find(|c| choice_data(&inv, c) == i["choice"])
        .ok_or(BAD)?;
    let name = text("name").trim();
    if matches!(choice, Choice::New)
        && (name.is_empty() || name.len() > 63 || name.chars().any(char::is_control))
    {
        return Err("Enter an Apple TV name up to 63 bytes long.");
    }
    let plan = inv.plan(&target, choice, definition, name, &config)?;
    if op == "save" {
        return match plan.write {
            Some(call) => write(call),
            None => Ok(json!({"checkOnly":true})),
        };
    }
    if !matches!(op, "verify" | "finish") {
        return Err(BAD);
    }
    let id = if plan.write.is_some() {
        saved(&i["receipt"])?
    } else {
        plan.id.clone().ok_or(BAD)?
    };
    let now = devices(&i["current"])?;
    let hide = plan.verify(&now, &id)?;
    if op == "finish" {
        if plan.duplicate_id() != Some(saved(&i["hideReceipt"])?.as_str()) || hide.is_some() {
            return Err(
                "Couldn’t confirm that the separate network row was hidden. Refresh devices.",
            );
        }
    } else if let Some(hide) = hide {
        return write(hide);
    }
    Ok(json!({"confirmed":true,"device":id}))
}
