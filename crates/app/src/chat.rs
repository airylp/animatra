//! Conversation with Claude inside the window, through the Claude Code already installed and
//! with the user's own account. It can only use the tools of Animatra.

use animatra_ai::connect::{generic, which};
use animatra_media::quiet;
use serde_json::Value;
use std::{
    io::Write,
    process::Stdio,
    sync::mpsc::{Receiver, channel},
    thread,
};

#[derive(Clone, PartialEq)]
pub enum Who {
    User,
    Assistant,
    Error,
}

impl Who {
    pub fn key(&self) -> &'static str {
        match self {
            Who::User => "user",
            Who::Assistant => "assistant",
            Who::Error => "error",
        }
    }
}

/// The text, and the session to continue later.
type Answer = Result<(String, Option<String>), String>;

#[derive(Default)]
pub struct Chat {
    pub messages: Vec<(Who, String)>,
    pub draft: String,
    session: Option<String>,
    waiting: Option<Receiver<Answer>>,
}

const ROLE: &str = "You are the assistant inside Animatra, an application for animated short films. The user sees the project \
on screen next to this conversation. Work only with the animatra tools. Answer in the language of the user, briefly and without \
Markdown tables.";

impl Chat {
    pub fn available() -> bool {
        which("claude").is_some()
    }

    pub fn busy(&self) -> bool {
        self.waiting.is_some()
    }

    pub fn send(&mut self) {
        let text = std::mem::take(&mut self.draft).trim().to_owned();
        if text.is_empty() || self.busy() {
            return;
        }
        self.messages.push((Who::User, text.clone()));
        let session = self.session.clone();
        let (tx, rx) = channel();
        self.waiting = Some(rx);
        thread::spawn(move || tx.send(ask(&text, session)));
    }

    /// Collects the answer, if it has arrived.
    pub fn poll(&mut self) {
        let Some(r) = self.waiting.as_ref().and_then(|w| w.try_recv().ok()) else { return };
        self.waiting = None;
        match r {
            Ok((text, session)) => {
                self.session = session.or(self.session.take());
                self.messages.push((Who::Assistant, text));
            }
            Err(e) => self.messages.push((Who::Error, e)),
        }
    }
}

fn ask(text: &str, session: Option<String>) -> Answer {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut c = quiet(which("claude").ok_or("Claude Code is not installed")?);
    c.args(["-p", "--output-format", "json", "--strict-mcp-config", "--mcp-config", &generic(&exe).to_string()]);
    // No files, no commands: only this project.
    c.args(["--tools", "", "--allowedTools", "mcp__animatra", "--append-system-prompt", ROLE]);
    if let Some(s) = session {
        c.args(["--resume", &s]);
    }
    let dir = animatra_ai::paths::config();
    let _ = std::fs::create_dir_all(&dir);
    let mut child = c.current_dir(dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    child.stdin.take().unwrap().write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    let o = child.wait_with_output().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_slice(&o.stdout).map_err(|_| String::from_utf8_lossy(&o.stderr).trim().to_owned())?;
    let answer = v["result"].as_str().unwrap_or_default().to_owned();
    if v["is_error"] == true || !o.status.success() {
        return Err(if answer.is_empty() { "Claude Code did not answer".into() } else { answer });
    }
    Ok((answer, v["session_id"].as_str().map(str::to_owned)))
}
