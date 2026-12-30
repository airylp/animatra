//! Sound mix, subtitles and video files. FFmpeg does the encoding as a separate program.

use animatra_core::Project;
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};

/// FFmpeg to use: `ANIMATRA_FFMPEG`, the one next to the program, or the one of the system.
pub fn ffmpeg() -> PathBuf {
    tool("ANIMATRA_FFMPEG", "ffmpeg")
}

pub fn ffplay() -> PathBuf {
    tool("ANIMATRA_FFPLAY", "ffplay")
}

fn tool(var: &str, name: &str) -> PathBuf {
    if let Some(p) = std::env::var_os(var) {
        return p.into();
    }
    let exe = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let beside = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join(&exe)));
    // Applications opened from the Finder do not receive the PATH of the terminal.
    let brew = ["/opt/homebrew/bin", "/usr/local/bin"].map(|d| Path::new(d).join(&exe));
    beside.into_iter().chain(brew.into_iter().filter(|_| cfg!(target_os = "macos"))).find(|p| p.is_file()).unwrap_or_else(|| exe.into())
}

/// A program that never opens a console window on Windows.
pub fn quiet(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c
}

pub fn has_ffmpeg() -> bool {
    quiet(ffmpeg()).arg("-version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// Inputs and filter that mix the sounds of the film: `(arguments, filter)`.
/// `first` is the index of the first audio input. `None` if there is no sound.
fn mix(p: &Project, base: &Path, first: usize) -> Result<Option<(Vec<String>, String)>, String> {
    let (mut args, mut filter, mut names) = (vec![], String::new(), String::new());
    let mut n = 0;
    for a in &p.audio {
        let Some(start) = p.audio_start(a) else { continue };
        let path = base.join(&a.path);
        if !path.is_file() {
            return Err(format!("missing audio file: {}", path.display()));
        }
        args.extend(["-i".into(), path.to_string_lossy().into_owned()]);
        let ms = (start * 1000.0).round() as u64;
        filter += &format!("[{}:a]aresample=48000,aformat=channel_layouts=stereo,volume={:.3},adelay={ms}:all=1[a{n}];", first + n, a.gain);
        names += &format!("[a{n}]");
        n += 1;
    }
    if n == 0 {
        return Ok(None);
    }
    // The limiter avoids clipping when several sounds coincide.
    filter += &format!("{names}amix=inputs={n}:normalize=0:dropout_transition=0,alimiter=limit=0.95,apad[mix]");
    Ok(Some((args, filter)))
}

/// Writes the sound of the film to a WAV file. Returns false if it has none.
pub fn write_mix(p: &Project, base: &Path, out: &Path) -> Result<bool, String> {
    let Some((args, filter)) = mix(p, base, 0)? else { return Ok(false) };
    let o = quiet(ffmpeg())
        .args(["-y", "-loglevel", "error"])
        .args(args)
        .args(["-filter_complex", &filter, "-map", "[mix]", "-t", &format!("{:.3}", p.duration())])
        .arg(out)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("could not run FFmpeg: {e}"))?;
    if o.status.success() { Ok(true) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_owned()) }
}

/// Encodes frames as they arrive.
pub struct Encoder {
    child: Child,
    out: PathBuf,
    part: PathBuf,
}

impl Encoder {
    /// H.264 + AAC in MP4, with the settings YouTube recommends.
    pub fn start(p: &Project, base: &Path, out: &Path, width: u32, height: u32) -> Result<Self, String> {
        if out.extension().is_none_or(|e| !e.eq_ignore_ascii_case("mp4")) {
            return Err("the video must end in .mp4".into());
        }
        let sound = mix(p, base, 1)?;
        // The old video is only replaced when the new one is complete.
        let part = out.with_extension("part.mp4");
        let mut c = quiet(ffmpeg());
        c.args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba"]);
        c.args(["-s", &format!("{width}x{height}"), "-r", &p.fps.to_string(), "-i", "-"]);
        if let Some((args, filter)) = &sound {
            c.args(args).args(["-filter_complex", filter, "-map", "0:v", "-map", "[mix]", "-c:a", "aac", "-b:a", "320k", "-shortest"]);
        }
        c.args(["-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p"]);
        c.args(["-c:v", "libx264", "-preset", "medium", "-crf", "17", "-g", &(p.fps / 2).max(1).to_string(), "-bf", "2"]);
        c.args(["-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-movflags", "+faststart"]);
        c.arg(&part).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());
        let child = c.spawn().map_err(|e| format!("could not run FFmpeg ({e}). Install it or set ANIMATRA_FFMPEG"))?;
        Ok(Self { child, out: out.into(), part })
    }

    pub fn frame(&mut self, rgba: &[u8]) -> Result<(), String> {
        let r = self.child.stdin.as_mut().ok_or("the video is already closed")?.write_all(rgba);
        r.map_err(|e| {
            let mut msg = String::new();
            if let Some(mut s) = self.child.stderr.take() {
                let _ = std::io::Read::read_to_string(&mut s, &mut msg);
            }
            format!("FFmpeg stopped: {e}. {}", msg.trim())
        })
    }

    pub fn finish(mut self) -> Result<PathBuf, String> {
        drop(self.child.stdin.take());
        let o = self.child.wait_with_output().map_err(|e| e.to_string())?;
        if !o.status.success() {
            let _ = std::fs::remove_file(&self.part);
            return Err(format!("FFmpeg failed: {}", String::from_utf8_lossy(&o.stderr).trim()));
        }
        std::fs::rename(&self.part, &self.out).map_err(|e| e.to_string())?;
        Ok(self.out)
    }
}

/// Subtitles of the film in SubRip format.
pub fn srt(p: &Project) -> String {
    let stamp = |t: f32| {
        let ms = (t * 1000.0).round() as u64;
        format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
    };
    let (mut out, mut t, mut n) = (String::new(), 0.0, 0);
    for (_, s) in p.shots() {
        if s.kind == animatra_core::LineKind::Dialogue {
            n += 1;
            out += &format!("{n}\n{} --> {}\n{}\n\n", stamp(t), stamp(t + s.duration - 0.1), s.text);
        }
        t += s.duration;
    }
    out
}
