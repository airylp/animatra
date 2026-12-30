#![cfg_attr(windows, windows_subsystem = "windows")]
//! Animatra: animated short films, edited together with an AI assistant.

mod chat;
mod files;
mod host;
mod icon;
mod labels;
mod lang;
mod ui;
mod voices;
mod web;
mod window;

use host::{Export, Host, Outcome};
use animatra_ai::{Content, Reply, connect, link, mcp};
use animatra_core::Project;
use animatra_engine::offline::{Request, render};
use animatra_media as media;
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{BufRead, IsTerminal, Write},
    path::{Path, PathBuf},
    process::{ExitCode, Stdio},
    sync::{Arc, Mutex, mpsc::{RecvTimeoutError, channel}},
    thread,
    time::{Duration, Instant},
};

const HELP: &str = "Animatra, animated short films with an AI assistant

  animatra [PROJECT.animatra]             open the application
  animatra connect [ASSISTANT|all]   connect an AI assistant (asks if none is given)
  animatra connect --list            assistants found on this computer
  animatra disconnect ASSISTANT      undo the connection
  animatra export PROJECT.animatra OUT.mp4
  animatra web [--listen ADDRESS:PORT]
                                      work from the browser
  animatra voices                    download the generated voices (135 MB)
  animatra call TOOL [JSON]          use a tool of the running application
  animatra tools                     list the tools
  animatra mcp                       MCP server (assistants run this one)
  animatra serve [PROJECT.animatra]       run without a window
  animatra --version";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let r = match a.as_slice() {
        ["--help" | "-h" | "help", ..] => print(HELP),
        ["--version" | "-V", ..] => print(&format!("animatra {}", env!("CARGO_PKG_VERSION"))),
        ["mcp", ..] => serve_mcp(),
        ["serve", rest @ ..] => serve(rest.first().copied()),
        ["web"] => web::run("127.0.0.1:8787"),
        ["web", "--listen", address] => web::run(address),
        ["call", tool, rest @ ..] => call(tool, rest.first().copied().unwrap_or("{}")),
        ["tools"] => print(&animatra_ai::tools::list().iter().map(|t| format!("{:18} {}", t["name"].as_str().unwrap(), t["description"].as_str().unwrap())).collect::<Vec<_>>().join("\n")),
        ["connect", rest @ ..] => connect_command(rest),
        ["disconnect", id] => connect::Assistant::find(id).ok_or_else(|| format!("unknown assistant «{id}»")).and_then(|a| a.disconnect()).map(|m| println!("{m}")),
        ["export", project, out, rest @ ..] => export(Path::new(project), Path::new(out), rest),
        ["voices"] => voices_command(),
        ["__voice", file] => voices::speak(Path::new(file)),
        ["--iconset", dir] => icon::iconset(Path::new(dir)),
        ["--ico", file] => icon::ico(Path::new(file)),
        ["__frames", project, dir, width, spec] => frames(Path::new(project), Path::new(dir), width, spec),
        [] => window::run(None),
        [file] if !file.starts_with('-') => window::run(Some(PathBuf::from(file))),
        _ => Err(format!("unknown option\n\n{HELP}")),
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn print(s: &str) -> Result<(), String> {
    println!("{s}");
    Ok(())
}

// ------------------------------------------------------------------ drawing

fn load(path: &Path) -> Result<Project, String> {
    Project::from_json(&fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?)
}

fn export(project: &Path, out: &Path, rest: &[&str]) -> Result<(), String> {
    let p = load(project)?;
    let base = match rest {
        ["--base", b] => PathBuf::from(b),
        _ => std::path::absolute(project).ok().and_then(|p| Some(p.parent()?.to_path_buf())).unwrap_or_default(),
    };
    let n = (p.duration() * p.fps as f32).round() as u32;
    let requests = (0..n).map(|i| Request { time: i as f32 / p.fps as f32, take: None }).collect();
    let (w, h) = (p.width, p.height);
    let encoder = Arc::new(Mutex::new(Some(media::Encoder::start(&p, &base, out, w, h)?)));
    let sink = encoder.clone();
    let subtitles = media::srt(&p);
    render(p, w, h, requests, Box::new(move |i, data| {
        sink.lock().unwrap().as_mut().ok_or("closed")?.frame(data)?;
        println!("{}/{n}", i + 1);
        Ok(())
    }))?;
    encoder.lock().unwrap().take().unwrap().finish()?;
    if !subtitles.is_empty() {
        fs::write(out.with_extension("srt"), subtitles).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn frames(project: &Path, dir: &Path, width: &str, spec: &str) -> Result<(), String> {
    let p = load(project)?;
    let w = width.parse::<u32>().map_err(|e| e.to_string())? / 2 * 2;
    let h = (w * p.height / p.width).max(2) / 2 * 2;
    let moments: Vec<(f32, Option<String>)> = serde_json::from_str(spec).map_err(|e| e.to_string())?;
    let requests = moments.into_iter().map(|(time, take)| Request { time, take }).collect();
    let dir = dir.to_path_buf();
    render(p, w, h, requests, Box::new(move |i, data| {
        image::save_buffer(dir.join(format!("{i}.png")), data, w, h, image::ColorType::Rgba8).map_err(|e| e.to_string())
    }))
}

// ------------------------------------------------------------------ assistants

/// Answers a call now, or in another thread if it is slow.
pub fn attend(host: &mut Host, c: link::Incoming) {
    match host.call(&c.tool, c.args) {
        Outcome::Now(r) => drop(c.reply.send(r)),
        Outcome::Later(f) => drop(thread::spawn(move || c.reply.send(f()))),
    }
}

/// Internal call that asks the application without a window to give way to one with a window.
pub const HANDOVER: &str = "__handover";

/// The application without a window, for servers and tests.
pub fn serve(file: Option<&str>) -> Result<(), String> {
    let mut host = Host::default();
    match file {
        Some(f) => host.open_keeping(Path::new(f)).map(drop)?,
        None => drop(host.recover()),
    }
    let (tx, rx) = channel();
    link::listen(tx).map_err(|e| e.to_string())?;
    eprintln!("Animatra is ready without a window. Ctrl+C to stop it.");
    loop {
        let before = host.editor.revision;
        host.attend_voices();
        keep(&host, before);
        let c = match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(c) => c,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        if c.tool == HANDOVER {
            // A window has been opened: it continues with this same project.
            host.autosave();
            let _ = c.reply.send(Ok(vec![Content::text("handed over")]));
            thread::sleep(Duration::from_millis(300));
            host.cancel_export();
            break;
        }
        let before = host.editor.revision;
        attend(&mut host, c);
        keep(&host, before);
    }
    Ok(())
}

/// Saves a copy of the unsaved work if there is something new.
fn keep(host: &Host, before: u64) {
    if host.editor.revision != before && host.editor.dirty() {
        host.autosave();
    }
}

fn voices_command() -> Result<(), String> {
    let l = lang::Lang::system();
    if !voices::installed() {
        let mut shown = u64::MAX;
        voices::install(|n, total| {
            let percent = n * 100 / total;
            if percent != shown {
                shown = percent;
                eprint!("\r  {percent} %");
            }
        })?;
        eprintln!();
    }
    println!("{}", l.t("The voices are ready.", "Las voces están listas.", "Les voix sont prêtes."));
    Ok(())
}

/// Connects to the application, opening it if it is closed.
fn reach() -> Result<link::Client, String> {
    if let Ok(c) = link::Client::connect() {
        return Ok(c);
    }
    let headless = cfg!(target_os = "linux") && env::var_os("DISPLAY").is_none() && env::var_os("WAYLAND_DISPLAY").is_none();
    let mut c = media::quiet(env::current_exe().map_err(|e| e.to_string())?);
    if headless {
        c.arg("serve");
    }
    // In its own group, so that closing the assistant does not close the application.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(30) {
        thread::sleep(Duration::from_millis(200));
        if let Ok(c) = link::Client::connect() {
            return Ok(c);
        }
    }
    Err("Animatra did not start".into())
}

fn serve_mcp() -> Result<(), String> {
    // The application opens with the first call, not when the assistant lists its tools.
    let mut client: Option<link::Client> = None;
    let input = std::io::stdin().lock();
    mcp::run(input, std::io::stdout().lock(), |tool, args| -> Reply {
        for _ in 0..2 {
            if client.is_none() {
                client = Some(reach()?);
            }
            match client.as_mut().unwrap().call(tool, args.clone()) {
                Ok(r) => return r,
                // The application was closed meanwhile.
                Err(_) => client = None,
            }
        }
        Err("the connection with Animatra was lost".into())
    })
    .map_err(|e| e.to_string())
}

fn call(tool: &str, args: &str) -> Result<(), String> {
    let args: Value = serde_json::from_str(args).map_err(|e| format!("invalid JSON: {e}"))?;
    for (i, c) in reach()?.call(tool, args)??.into_iter().enumerate() {
        match c {
            Content::Text { text } => println!("{text}"),
            Content::Image { .. } => println!("{}", json!({"image": i, "data": c})),
        }
    }
    Ok(())
}

fn connect_command(args: &[&str]) -> Result<(), String> {
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    let list = connect::assistants();
    let one = |a: &connect::Assistant| match a.connect(&exe) {
        Ok(m) => println!("  ✔ {m}"),
        Err(e) => println!("  ✖ {}: {e}", a.name),
    };
    match args {
        ["--list"] => {
            for a in &list {
                println!("{} {:15} {}", if a.installed() { "✔" } else { " " }, a.id, a.name);
            }
        }
        ["all"] => list.iter().filter(|a| a.installed()).for_each(one),
        [id] => println!("{}", connect::Assistant::find(id).ok_or_else(|| format!("unknown assistant «{id}»; see: animatra connect --list"))?.connect(&exe)?),
        _ => {
            let l = lang::Lang::system();
            println!("{}", l.t("Which AI assistant do you want to connect to Animatra?", "¿Qué asistente de IA quieres conectar con Animatra?", "Quel assistant IA voulez-vous connecter à Animatra ?"));
            for (i, a) in list.iter().enumerate() {
                println!("  {}) {}{}", i + 1, a.name, if a.installed() { l.t("  (found)", "  (encontrado)", "  (trouvé)") } else { "" });
            }
            println!("  {}) {}", list.len() + 1, l.t("Another one", "Otro", "Un autre"));
            println!("  Enter) {}", l.t("None for now", "Ninguno por ahora", "Aucun pour l'instant"));
            if !std::io::stdin().is_terminal() {
                return Ok(());
            }
            print!("> ");
            let _ = std::io::stdout().flush();
            let mut line = String::new();
            std::io::stdin().lock().read_line(&mut line).map_err(|e| e.to_string())?;
            // Several can be chosen: «1 5».
            for n in line.split([' ', ',']).filter_map(|w| w.trim().parse::<usize>().ok()) {
                match list.get(n.wrapping_sub(1)) {
                    Some(a) => one(a),
                    None if n == list.len() + 1 => {
                        println!("{}\n{}", l.t("Add this to the MCP configuration of your assistant:", "Agrega esto a la configuración MCP de tu asistente:", "Ajoutez ceci à la configuration MCP de votre assistant :"), serde_json::to_string_pretty(&connect::generic(&exe)).unwrap());
                    }
                    None => {}
                }
            }
        }
    }
    Ok(())
}

/// Progress of an export, from 0 to 1.
pub fn progress(e: &Export) -> Option<f32> {
    if let Export::Running { done, total, .. } = e { Some(*done as f32 / (*total).max(1) as f32) } else { None }
}
