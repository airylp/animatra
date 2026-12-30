//! Minimal Model Context Protocol server over standard input and output.

use crate::{Content, Reply, tools};
use serde_json::{Value, json};
use std::io::{BufRead, Write};

const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

pub const INSTRUCTIONS: &str = "Animatra makes animated 3D short films. You and the user edit the same project at the same time: \
the user sees every change at once and can undo it.\n\
Usual order: get_project to see what there is; write_script with the screenplay (scene headings INT./EXT., action paragraphs, and character \
names in capitals above their lines; put the look of each character in parentheses the first time it appears); then improve the proposed \
characters with update_character, choose cameras with choose_take or add_take (see get_shot_catalog and explain your choice in `reason`), \
and check the result with storyboard, compare_takes or render_frame. Rewriting the script keeps the shots whose line did not change. \
Look at a frame before saying that something looks right. Ask before exporting a video or opening another project.";

/// Attends requests until the input is closed.
pub fn run(input: impl BufRead, mut output: impl Write, mut call: impl FnMut(&str, Value) -> Reply) -> std::io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let answer = match serde_json::from_str::<Value>(&line) {
            Ok(m) => handle(&m, &mut call),
            Err(e) => Some(error(Value::Null, -32700, &format!("invalid JSON: {e}"))),
        };
        if let Some(a) = answer {
            writeln!(output, "{a}")?;
            output.flush()?;
        }
    }
    Ok(())
}

fn error(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

fn handle(m: &Value, call: &mut impl FnMut(&str, Value) -> Reply) -> Option<Value> {
    // Notifications have no id and get no answer.
    let id = m.get("id").filter(|i| !i.is_null())?.clone();
    let result = match m["method"].as_str().unwrap_or_default() {
        "initialize" => {
            let asked = m["params"]["protocolVersion"].as_str().unwrap_or_default();
            let version = VERSIONS.iter().find(|v| **v == asked).unwrap_or(&VERSIONS[0]);
            json!({
                "protocolVersion": version,
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "animatra", "title": "Animatra", "version": env!("CARGO_PKG_VERSION")},
                "instructions": INSTRUCTIONS,
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools::list()}),
        "tools/call" => {
            let name = m["params"]["name"].as_str().unwrap_or_default();
            if !tools::list().iter().any(|t| t["name"] == name) {
                return Some(error(id, -32602, &format!("unknown tool: {name}")));
            }
            let args = m["params"].get("arguments").cloned().unwrap_or_else(|| json!({}));
            match call(name, args) {
                Ok(content) => json!({"content": content, "isError": false}),
                Err(e) => json!({"content": [Content::text(e)], "isError": true}),
            }
        }
        other => return Some(error(id, -32601, &format!("unknown method: {other}"))),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}
