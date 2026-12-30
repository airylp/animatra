use animatra_ai::{Content, link, mcp, tools};
use animatra_core::Command;
use serde_json::{Value, json};

fn talk(messages: &[Value]) -> Vec<Value> {
    let input = messages.iter().map(|m| m.to_string() + "\n").collect::<String>();
    let mut out = Vec::new();
    mcp::run(input.as_bytes(), &mut out, |name, _| if name == "undo" { Err("nothing to undo".into()) } else { Ok(vec![Content::text(name)]) }).unwrap();
    String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

#[test]
fn speaks_the_protocol() {
    let r = talk(&[
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"get_project"}}),
        json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"undo"}}),
        json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"rm"}}),
    ]);
    assert_eq!(r.len(), 5);
    assert_eq!(r[0]["result"]["protocolVersion"], "2025-06-18");
    assert!(r[1]["result"]["tools"].as_array().unwrap().len() > 25);
    assert_eq!(r[2]["result"]["content"][0], json!({"type":"text","text":"get_project"}));
    assert_eq!(r[3]["result"]["isError"], true);
    assert_eq!(r[4]["error"]["code"], -32602);
}

/// The schema offered to the assistant and the commands of the core must not drift apart.
#[test]
fn every_editing_tool_is_a_command() {
    for name in tools::EDITS {
        let e = serde_json::from_value::<Command>(json!({"command": name})).err().map(|e| e.to_string()).unwrap_or_default();
        assert!(!e.contains("unknown variant"), "{name}: {e}");
    }
    for t in tools::list().iter().filter(|t| tools::EDITS.contains(&t["name"].as_str().unwrap())) {
        // An example with every field filled from its schema.
        let mut c = json!({"command": t["name"]});
        for (k, s) in t["inputSchema"]["properties"].as_object().unwrap() {
            c[k] = match s["type"].as_str().unwrap() {
                "string" => s.get("enum").map_or(json!("x"), |e| e[0].clone()),
                "array" => json!([0.0, 0.0]),
                "object" => json!({}),
                "boolean" => json!(true),
                _ => json!(1),
            };
        }
        serde_json::from_value::<Command>(c.clone()).unwrap_or_else(|e| panic!("{c}: {e}"));
    }
}

#[test]
fn the_link_needs_its_token() {
    let dir = std::env::temp_dir().join(format!("animatra-link-{}", std::process::id()));
    // Only this test reads the variable.
    unsafe { std::env::set_var("ANIMATRA_HOME", &dir) };
    let (tx, rx) = std::sync::mpsc::channel();
    link::listen(tx).unwrap();
    std::thread::spawn(move || rx.iter().for_each(|c: link::Incoming| c.reply.send(Ok(vec![Content::text(c.tool)])).unwrap()));
    let mut c = link::Client::connect().unwrap();
    assert_eq!(c.call("hello", json!({})).unwrap().unwrap(), vec![Content::text("hello")]);

    use std::io::{Read, Write};
    let a: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("link.json")).unwrap()).unwrap();
    let mut s = std::net::TcpStream::connect(("127.0.0.1", a["port"].as_u64().unwrap() as u16)).unwrap();
    s.write_all(b"{\"token\":\"guess\",\"tool\":\"undo\"}\n").unwrap();
    let mut answer = String::new();
    s.read_to_string(&mut answer).unwrap();
    assert_eq!(answer, "");
    std::fs::remove_dir_all(dir).unwrap();
}
