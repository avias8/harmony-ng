//! Exercise the binary through actual newline-delimited MCP messages without hardware.
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
};

#[test]
fn client_sees_only_read_tools_and_cannot_call_hidden_routes() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_hng-mcp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    {
        let mut request = |id: u64, method: &str, params: Value| -> Value {
            let mut msg = json!({"jsonrpc":"2.0","method":method,"params":params});
            if id != 0 {
                msg["id"] = json!(id);
            }
            writeln!(input, "{msg}").unwrap();
            input.flush().unwrap();
            if id == 0 {
                return Value::Null;
            }
            let mut line = String::new();
            output.read_line(&mut line).unwrap();
            let v: Value = serde_json::from_str(&line).unwrap();
            assert_eq!(v["id"], id);
            v
        };
        let hello = request(
            1,
            "initialize",
            json!({"protocolVersion":"2025-11-25","capabilities":{},
            "clientInfo":{"name":"hng-test","version":"1"}}),
        );
        assert_eq!(hello["result"]["serverInfo"]["name"], "hng-mcp");
        request(0, "notifications/initialized", json!({}));
        let list = request(2, "tools/list", json!({}));
        let tools = list["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 11);
        assert!(tools
            .iter()
            .all(|t| t["annotations"]["readOnlyHint"] == true));
        for (index, name) in [
            "harmony_start_activity",
            "harmony_power_off",
            "harmony_install",
            "harmony_update_plugin",
        ]
        .iter()
        .enumerate()
        {
            let r = request(
                3 + index as u64,
                "tools/call",
                json!({"name":name,"arguments":{"hub":"test","activity_id":"12"}}),
            );
            assert_eq!(r["error"]["code"], -32602);
        }
        let models = request(
            7,
            "tools/call",
            json!({"name":"harmony_remote_models","arguments":{}}),
        );
        assert!(!models["result"]["structuredContent"]["models"]
            .as_array()
            .unwrap()
            .is_empty());
        let bad = request(
            8,
            "tools/call",
            json!({"name":"harmony_status","arguments":{"hub":"lab","url":"http://example.invalid"}}),
        );
        assert!(bad["error"].is_object() || bad["result"]["isError"] == true);
    }
    drop(input);
    assert!(child.wait().unwrap().success());
}
