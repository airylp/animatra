//! Local link between the application and the programs that drive it.
//!
//! One JSON object per line over a loopback socket. The port and a random token are written to a
//! file that only the user can read; without the token nothing is accepted.

use crate::{Reply, paths};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    io::{self, BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::Path,
    sync::mpsc::{Sender, channel},
    thread,
    time::Duration,
};

#[derive(Serialize, Deserialize)]
struct Address {
    port: u16,
    token: String,
}

#[derive(Serialize, Deserialize)]
struct Call {
    token: String,
    tool: String,
    #[serde(default)]
    args: Value,
}

/// A call waiting for its answer.
pub struct Incoming {
    pub tool: String,
    pub args: Value,
    pub reply: Sender<Reply>,
}

/// Longest request accepted.
const MAX: u64 = 8 << 20;

/// Random key of 48 characters.
pub fn token() -> io::Result<String> {
    let mut b = [0u8; 24];
    getrandom::fill(&mut b).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

/// Writes a file that only the user can read.
pub fn write_private(path: &Path, text: &str) -> io::Result<()> {
    if let Some(d) = path.parent() {
        fs::create_dir_all(d)?;
    }
    let _ = fs::remove_file(path);
    let mut o = fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(path)?.write_all(text.as_bytes())
}

/// Starts listening; every call is sent to `calls`.
pub fn listen(calls: Sender<Incoming>) -> io::Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let address = Address { port: listener.local_addr()?.port(), token: token()? };
    write_private(&paths::link(), &serde_json::to_string(&address)?)?;
    thread::spawn(move || {
        for s in listener.incoming().flatten() {
            let (calls, token) = (calls.clone(), address.token.clone());
            thread::spawn(move || serve(s, &token, calls));
        }
    });
    Ok(())
}

fn serve(stream: TcpStream, token: &str, calls: Sender<Incoming>) {
    let Ok(mut out) = stream.try_clone() else { return };
    let mut input = BufReader::new(stream);
    loop {
        let mut line = String::new();
        if !matches!(input.by_ref().take(MAX).read_line(&mut line), Ok(n) if n > 0) {
            return;
        }
        // Without a valid token the connection is closed with no explanation.
        let Ok(c) = serde_json::from_str::<Call>(&line) else { return };
        if c.token != token {
            return;
        }
        let (reply, answer) = channel();
        let r = match calls.send(Incoming { tool: c.tool, args: c.args, reply }) {
            Ok(()) => answer.recv().unwrap_or_else(|_| Err("the application dropped the call".into())),
            Err(_) => {
                // Nobody attends here any more: the address is withdrawn, unless it is already
                // that of another application, and the client connects again.
                let ours = fs::read_to_string(paths::link()).is_ok_and(|t| t.contains(token));
                if ours {
                    let _ = fs::remove_file(paths::link());
                }
                return;
            }
        };
        let Ok(mut text) = serde_json::to_string(&r) else { return };
        text.push('\n');
        if out.write_all(text.as_bytes()).is_err() {
            return;
        }
    }
}

/// Client side: an open connection to the running application.
pub struct Client {
    token: String,
    input: BufReader<TcpStream>,
    out: TcpStream,
}

impl Client {
    pub fn connect() -> Result<Self, String> {
        let text = fs::read_to_string(paths::link()).map_err(|_| "Animatra is not running")?;
        let a: Address = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        let s = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, a.port).into(), Duration::from_secs(2)).map_err(|_| "Animatra is not running")?;
        let out = s.try_clone().map_err(|e| e.to_string())?;
        Ok(Self { token: a.token, input: BufReader::new(s), out })
    }

    /// `Err` outside means that the link broke; inside, that the tool failed.
    pub fn call(&mut self, tool: &str, args: Value) -> Result<Reply, String> {
        let c = Call { token: self.token.clone(), tool: tool.into(), args };
        let mut text = serde_json::to_string(&c).map_err(|e| e.to_string())?;
        text.push('\n');
        self.out.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
        let mut line = String::new();
        if self.input.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
            return Err("Animatra closed the connection".into());
        }
        serde_json::from_str(&line).map_err(|e| e.to_string())
    }
}
