//! Registers Animatra in the AI assistants installed on this computer.

use crate::paths::{config_base, home};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

enum Way {
    /// The assistant has its own command to add and remove servers.
    Cli { program: &'static str, add: &'static [&'static str], remove: &'static [&'static str] },
    /// A JSON file, with the key that holds the servers.
    File { path: PathBuf, key: &'static str },
}

pub struct Assistant {
    pub id: &'static str,
    pub name: &'static str,
    way: Way,
}

/// In the commands, `@` becomes the path of Animatra.
pub fn assistants() -> Vec<Assistant> {
    let base = config_base();
    let code = base.join("Code/User");
    let a = |id, name, way| Assistant { id, name, way };
    let file = |path, key| Way::File { path, key };
    vec![
        a("claude", "Claude Code", Way::Cli { program: "claude", add: &["mcp", "add", "--scope", "user", "animatra", "--", "@", "mcp"], remove: &["mcp", "remove", "--scope", "user", "animatra"] }),
        a("claude-desktop", "Claude Desktop", file(base.join("Claude/claude_desktop_config.json"), "mcpServers")),
        a("codex", "Codex CLI", Way::Cli { program: "codex", add: &["mcp", "add", "animatra", "--", "@", "mcp"], remove: &["mcp", "remove", "animatra"] }),
        a("gemini", "Gemini CLI", Way::Cli { program: "gemini", add: &["mcp", "add", "--scope", "user", "animatra", "@", "mcp"], remove: &["mcp", "remove", "--scope", "user", "animatra"] }),
        a("cursor", "Cursor", file(home().join(".cursor/mcp.json"), "mcpServers")),
        a("windsurf", "Windsurf", file(home().join(".codeium/windsurf/mcp_config.json"), "mcpServers")),
        a("vscode", "VS Code (Copilot)", file(code.join("mcp.json"), "servers")),
        a("lmstudio", "LM Studio (local models)", file(home().join(".lmstudio/mcp.json"), "mcpServers")),
    ]
}

/// Looks for a program in PATH, plus the folders where these tools install themselves.
pub fn which(program: &str) -> Option<PathBuf> {
    let extra = [home().join(".local/bin"), home().join(".claude/local"), PathBuf::from("/usr/local/bin"), PathBuf::from("/opt/homebrew/bin")];
    let path = env::var_os("PATH").unwrap_or_default();
    let names: Vec<String> = if cfg!(windows) { ["exe", "cmd", "bat"].iter().map(|e| format!("{program}.{e}")).collect() } else { vec![program.into()] };
    env::split_paths(&path).chain(extra).flat_map(|d| names.iter().map(move |n| d.join(n)).collect::<Vec<_>>()).find(|p| p.is_file())
}

/// Configuration for any other client that supports MCP over standard input and output.
pub fn generic(exe: &Path) -> Value {
    json!({"mcpServers": {"animatra": {"command": exe, "args": ["mcp"]}}})
}

impl Assistant {
    pub fn find(id: &str) -> Option<Self> {
        assistants().into_iter().find(|a| a.id == id)
    }

    pub fn installed(&self) -> bool {
        match &self.way {
            Way::Cli { program, .. } => which(program).is_some(),
            // Its folder exists if the program has been opened at least once.
            Way::File { path, .. } => path.parent().is_some_and(Path::is_dir),
        }
    }

    pub fn connect(&self, exe: &Path) -> Result<String, String> {
        match &self.way {
            Way::Cli { program, add, remove } => {
                // Connecting again updates the path.
                let _ = run(program, remove, exe);
                run(program, add, exe)?;
            }
            Way::File { path, key } => edit(path, key, |servers| {
                let mut v = json!({"command": exe, "args": ["mcp"]});
                if *key == "servers" {
                    v["type"] = "stdio".into();
                }
                servers.insert("animatra".into(), v);
            })?,
        }
        Ok(format!("{} connected. Restart it if it was open.", self.name))
    }

    pub fn disconnect(&self) -> Result<String, String> {
        match &self.way {
            Way::Cli { program, remove, .. } => run(program, remove, Path::new("")).map(|_| ())?,
            Way::File { path, key } if path.is_file() => edit(path, key, |servers| {
                servers.remove("animatra");
            })?,
            _ => {}
        }
        Ok(format!("{} disconnected.", self.name))
    }
}

fn run(program: &str, args: &[&str], exe: &Path) -> Result<String, String> {
    let bin = which(program).ok_or_else(|| format!("«{program}» is not installed"))?;
    let mut c = Command::new(bin);
    for a in args {
        if *a == "@" { c.arg(exe) } else { c.arg(a) };
    }
    let o = c.stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).trim().to_owned())
    } else {
        Err(format!("{program}: {}", String::from_utf8_lossy(if o.stderr.is_empty() { &o.stdout } else { &o.stderr }).trim()))
    }
}

/// Changes only our entry, keeping a copy of the previous file.
fn edit(path: &Path, key: &str, change: impl FnOnce(&mut serde_json::Map<String, Value>)) -> Result<(), String> {
    let old = fs::read_to_string(path).unwrap_or_default();
    let mut root: Value = if old.trim().is_empty() { json!({}) } else { serde_json::from_str(&old).map_err(|e| format!("{} is not plain JSON ({e}); add Animatra by hand", path.display()))? };
    let servers = root.as_object_mut().ok_or("unexpected configuration")?.entry(key).or_insert_with(|| json!({}));
    change(servers.as_object_mut().ok_or("unexpected configuration")?);
    if !old.is_empty() {
        fs::write(path.with_extension("json.bak"), &old).map_err(|e| e.to_string())?;
    }
    if let Some(d) = path.parent() {
        fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    fs::write(path, serde_json::to_string_pretty(&root).unwrap() + "\n").map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editing_keeps_the_other_servers() {
        let dir = env::temp_dir().join(format!("animatra-connect-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("mcp.json");
        fs::write(&path, r#"{"theme":"dark","mcpServers":{"other":{"command":"x"}}}"#).unwrap();
        let a = Assistant { id: "t", name: "Test", way: Way::File { path: path.clone(), key: "mcpServers" } };
        a.connect(Path::new("/opt/animatra")).unwrap();
        let v: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!((&v["theme"], &v["mcpServers"]["other"]["command"]), (&json!("dark"), &json!("x")));
        assert_eq!(v["mcpServers"]["animatra"]["command"], "/opt/animatra");
        a.disconnect().unwrap();
        let v: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert!(v["mcpServers"].get("animatra").is_none() && v["mcpServers"].get("other").is_some());
        fs::write(&path, "{ // comment\n}").unwrap();
        assert!(a.connect(Path::new("x")).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ // comment\n}");
        fs::remove_dir_all(dir).unwrap();
    }
}
