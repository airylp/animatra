//! Animatra in the browser. It serves the page and passes its requests to the application that is
//! running, with or without a window, so everybody works on the same project.
//!
//! The page and the viewer are public files. Everything else needs the key, which travels in the
//! link shown when it starts and is then kept in a cookie.

use crate::{chat::Chat, labels, serve};
use animatra_ai::{Content, Reply, connect, link, paths};
use animatra_core::{Project, shots};
use animatra_media as media;
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{Cursor, Read},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use tiny_http::{Header, Method, Request, Response, ResponseBox, Server};

const PAGE: &str = include_str!("../web/index.html");
const STYLE: &str = include_str!("../web/style.css");
const SCRIPT: &str = include_str!("../web/app.js");
/// The same moment in the three styles, side by side.
const STYLES: &[u8] = include_bytes!("../web/styles.webp");
const VIEWER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/viewer.js.gz"));
const WASM: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/viewer_bg.wasm.gz"));

/// Longest JSON request and longest sound accepted.
const MAX_JSON: u64 = 4 << 20;
const MAX_AUDIO: u64 = 200 << 20;

const POLICY: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; img-src 'self' data: blob:; media-src 'self' blob:; \
frame-ancestors 'none'; base-uri 'none'; form-action 'none'";

struct Site {
    key: String,
    /// Changes with the files, so that browsers never mix versions.
    version: String,
    chat: Mutex<Chat>,
    /// Avoids starting the application twice.
    starting: Mutex<()>,
}

/// The same key every time, so a saved link keeps working.
fn key() -> Result<String, String> {
    let file = paths::config().join("web.key");
    if let Ok(k) = fs::read_to_string(&file)
        && k.len() >= 32
    {
        return Ok(k);
    }
    let k = link::token().map_err(|e| e.to_string())?;
    link::write_private(&file, &k).map_err(|e| e.to_string())?;
    Ok(k)
}

fn hash(parts: &[&[u8]]) -> String {
    let h = parts.iter().flat_map(|p| p.iter()).fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3));
    format!("{h:016x}")
}

pub fn run(address: &str) -> Result<(), String> {
    if WASM.is_empty() {
        return Err("this program was built without the web page; run scripts/build-web.sh and build it again".into());
    }
    let server = Arc::new(Server::http(address).map_err(|e| format!("{address}: {e}"))?);
    let site = Arc::new(Site {
        key: key()?,
        version: hash(&[STYLE.as_bytes(), SCRIPT.as_bytes(), VIEWER, WASM]),
        chat: Mutex::default(),
        starting: Mutex::default(),
    });
    site.reach()?;
    println!("Animatra in the browser:\n\n  http://{address}/?key={}\n\nWhoever has this link can edit your project. Ctrl+C to stop.", site.key);
    let workers: Vec<_> = (0..8)
        .map(|_| {
            let (server, site) = (server.clone(), site.clone());
            thread::spawn(move || {
                while let Ok(mut r) = server.recv() {
                    let answer = site.answer(&mut r);
                    let _ = r.respond(answer);
                }
            })
        })
        .collect();
    workers.into_iter().for_each(|w| drop(w.join()));
    Ok(())
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name, value).expect("valid header")
}

fn plain(code: u16, text: &str) -> ResponseBox {
    Response::from_string(text).with_status_code(code).boxed()
}

fn json_of(v: &Value) -> ResponseBox {
    Response::from_string(v.to_string()).with_header(header("Content-Type", "application/json")).with_header(header("Cache-Control", "no-store")).boxed()
}

/// Text of an internal request, which is always JSON.
fn value(r: Reply) -> Result<Value, String> {
    match r?.first() {
        Some(Content::Text { text }) => serde_json::from_str(text).map_err(|e| e.to_string()),
        _ => Ok(Value::Null),
    }
}

impl Site {
    /// Connects to the application; if none is running, it starts one without a window here.
    fn reach(&self) -> Result<link::Client, String> {
        if let Ok(c) = link::Client::connect() {
            return Ok(c);
        }
        let _one = self.starting.lock().unwrap();
        if link::Client::connect().is_err() {
            thread::spawn(|| serve(None));
        }
        for _ in 0..50 {
            if let Ok(c) = link::Client::connect() {
                return Ok(c);
            }
            thread::sleep(Duration::from_millis(100));
        }
        Err("Animatra did not start".into())
    }

    fn call(&self, tool: &str, args: Value) -> Reply {
        let tool = format!("user:{tool}");
        // The first attempt fails if the application was closed or gave way to a window.
        self.reach()?.call(&tool, args.clone()).or_else(|_| self.reach()?.call(&tool, args))?
    }

    fn allowed(&self, r: &Request) -> bool {
        let cookies = r.headers().iter().filter(|h| h.field.equiv("Cookie")).flat_map(|h| h.value.as_str().split(';'));
        cookies.filter_map(|c| c.trim().strip_prefix("animatra_key=")).any(|k| same(k, &self.key))
    }

    fn answer(&self, r: &mut Request) -> ResponseBox {
        let url = r.url().to_owned();
        let (path, query) = url.split_once('?').unwrap_or((&url, ""));
        let get = matches!(r.method(), Method::Get);
        let file = |body: &'static [u8], kind: &str, zipped: bool| {
            // Their address carries the version, so they never need to be asked for again.
            let mut a = Response::new(200.into(), vec![header("Content-Type", kind), header("Cache-Control", "public, max-age=31536000, immutable")], body, Some(body.len()), None);
            if zipped {
                a.add_header(header("Content-Encoding", "gzip"));
            }
            a.boxed()
        };
        match path {
            "/" if get => {
                if let Some(k) = query.split('&').find_map(|q| q.strip_prefix("key=")) {
                    if !same(k, &self.key) {
                        return plain(403, "Wrong key. Use the link shown by «animatra web».");
                    }
                    // The key leaves the address bar at once.
                    let cookie = format!("animatra_key={k}; HttpOnly; SameSite=Strict; Path=/; Max-Age=31536000");
                    return Response::empty(303).with_header(header("Set-Cookie", &cookie)).with_header(header("Location", "/")).with_header(header("Referrer-Policy", "no-referrer")).boxed();
                }
                Response::from_string(PAGE.replace("{{v}}", &self.version))
                    .with_header(header("Content-Type", "text/html; charset=utf-8"))
                    .with_header(header("Cache-Control", "no-cache"))
                    .with_header(header("Content-Security-Policy", POLICY))
                    .with_header(header("Referrer-Policy", "no-referrer"))
                    .with_header(header("X-Content-Type-Options", "nosniff"))
                    .boxed()
            }
            "/style.css" if get => file(STYLE.as_bytes(), "text/css; charset=utf-8", false),
            "/app.js" if get => file(SCRIPT.as_bytes(), "text/javascript; charset=utf-8", false),
            "/styles.webp" if get => file(STYLES, "image/webp", false),
            "/viewer.js" if get => file(VIEWER, "text/javascript; charset=utf-8", true),
            "/viewer_bg.wasm" if get => file(WASM, "application/wasm", true),
            _ if !path.starts_with("/api/") => plain(404, "not found"),
            _ if !self.allowed(r) => plain(401, "missing key"),
            _ => self.api(r, get, &path[5..], query).unwrap_or_else(|e| json_of(&json!({"Err": e}))),
        }
    }

    fn api(&self, r: &mut Request, get: bool, path: &str, query: &str) -> Result<ResponseBox, String> {
        let body = |r: &mut Request| -> Result<Value, String> { serde_json::from_reader(r.as_reader().take(MAX_JSON)).map_err(|e| e.to_string()) };
        let ok = |v: Value| Ok(json_of(&json!({"Ok": v})));
        match (get, path) {
            (false, "call") => {
                let v = body(r)?;
                let reply = self.call(v["tool"].as_str().ok_or("which tool?")?, v["args"].clone());
                Ok(json_of(&serde_json::to_value(reply).map_err(|e| e.to_string())?))
            }
            (true, "options") => ok(json!({
                "options": labels::options(), "reasons": shots::REASONS, "chat": Chat::available(),
                "examples": [include_str!("../../../examples/the-kite.txt"), include_str!("../../../examples/el-gato-y-el-robot.txt")],
            })),
            (true, "chat") => ok(self.conversation()),
            (false, "chat") => {
                let text = body(r)?["text"].as_str().unwrap_or_default().to_owned();
                {
                    let mut c = self.chat.lock().unwrap();
                    c.draft = text;
                    c.send();
                }
                ok(self.conversation())
            }
            (true, "assistants") => ok(connect::assistants().iter().map(|a| json!({"id": a.id, "name": a.name, "found": a.installed()})).collect()),
            (false, "connect") => {
                let id = body(r)?["id"].as_str().unwrap_or_default().to_owned();
                let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                ok(connect::Assistant::find(&id).ok_or("unknown assistant")?.connect(&exe)?.into())
            }
            (false, "audio") => {
                let name = query.split('&').find_map(|q| q.strip_prefix("name=")).map(decode).unwrap_or_default();
                let name = Path::new(&name).file_name().and_then(|n| n.to_str()).filter(|n| !n.starts_with('.')).ok_or("invalid name")?.to_owned();
                let dir = paths::config().join("uploads").join(&link::token().map_err(|e| e.to_string())?[..12]);
                fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let file = dir.join(name);
                let done = (|| {
                    let n = std::io::copy(&mut r.as_reader().take(MAX_AUDIO + 1), &mut File::create(&file)?)?;
                    if n > MAX_AUDIO { Err(std::io::Error::other("the file is too large")) } else { Ok(()) }
                })();
                let placed = done.map_err(|e| e.to_string()).and_then(|()| value(self.call("__audio", json!({"path": file}))));
                // Copied next to the project; before the first save it is used from here.
                if placed.as_ref().ok().and_then(Value::as_str).is_none_or(|p| Path::new(p) != file) {
                    let _ = fs::remove_dir_all(&dir);
                }
                ok(placed?)
            }
            (true, "mix") => {
                let v = value(self.call("__snapshot", json!({})))?;
                let p = Project::from_json(v["project"].as_str().unwrap_or_default())?;
                let out = std::env::temp_dir().join(format!("animatra-mix-{}.wav", link::token().map_err(|e| e.to_string())?));
                let made = media::write_mix(&p, &PathBuf::from(v["base"].as_str().unwrap_or_default()), &out);
                let data = fs::read(&out);
                let _ = fs::remove_file(&out);
                if !made? {
                    return Ok(plain(204, ""));
                }
                let data = data.map_err(|e| e.to_string())?;
                let n = data.len();
                Ok(Response::new(200.into(), vec![header("Content-Type", "audio/wav"), header("Cache-Control", "no-store")], Cursor::new(data), Some(n), None).boxed())
            }
            (true, "voice") => {
                let id = query.split('&').find_map(|q| q.strip_prefix("character=")).map(decode).unwrap_or_default();
                let v = value(self.call("__say", json!({"character": id})))?;
                let f = File::open(v.as_str().ok_or("there is no voice")?).map_err(|e| e.to_string())?;
                Ok(Response::from_file(f).with_header(header("Content-Type", "audio/wav")).with_header(header("Cache-Control", "no-store")).boxed())
            }
            (true, "video") => {
                let v = value(self.call("__exported", json!({})))?;
                let p = PathBuf::from(v.as_str().ok_or("there is no video")?);
                let name = encode(&p.file_name().unwrap_or_default().to_string_lossy());
                let f = File::open(&p).map_err(|e| e.to_string())?;
                Ok(Response::from_file(f)
                    .with_header(header("Content-Type", "video/mp4"))
                    .with_header(header("Content-Disposition", &format!("attachment; filename*=UTF-8''{name}")))
                    .boxed())
            }
            _ => Ok(plain(404, "not found")),
        }
    }

    fn conversation(&self) -> Value {
        let mut c = self.chat.lock().unwrap();
        c.poll();
        json!({"busy": c.busy(), "messages": c.messages.iter().map(|(who, text)| json!([who.key(), text])).collect::<Vec<_>>()})
    }
}

/// Compares without revealing, by the time it takes, how much is right.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn decode(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| s.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[test]
fn names_survive_the_address() {
    assert_eq!(decode(&encode("¡Voz de Ana 100%.wav")), "¡Voz de Ana 100%.wav");
    assert!(same("abc", "abc") && !same("abc", "abd") && !same("abc", "ab"));
}
