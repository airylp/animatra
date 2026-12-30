//! Synthetic voices that run on this computer. The engine (sherpa-onnx) and the voices
//! (Supertonic 3) are downloaded once, checked, and loaded only by a separate process.

mod ffi;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

/// Changes when the same line would sound different, so that old recordings are not reused.
pub const ENGINE: &str = "supertonic-3";
pub const RATE: u32 = 44100;

const RELEASES: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download";
const MODEL: (&str, &str, u64) =
    ("tts-models/sherpa-onnx-supertonic-3-tts-int8-2026-05-11.tar.bz2", "82fa96f91c4ef8abaae3a14a3f4153facf88bed821d1f7331cec2700f432c427", 128_774_318);

/// Library for this system: name in the release, SHA-256 and size.
fn library() -> Option<(&'static str, &'static str, u64)> {
    Some(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => ("linux-x64-shared-lib", "aa6c181dc00285bb56ad0c9d7dcce77e536d44e265f96cb87da29cc8761ab242", 10_803_890),
        ("linux", "aarch64") => ("linux-aarch64-shared-cpu-lib", "1d2aa0aa974438cca101bb7cbf54995bf305ac0f6992d058f2b3fe29b5c2008c", 13_572_156),
        ("macos", "x86_64") => ("osx-x64-shared-lib", "eeec93f462987619adfa83799fecf81c7a919566909948f2bbfc241fba706397", 11_005_587),
        ("macos", "aarch64") => ("osx-arm64-shared-lib", "9a4eed2cc5315d1de1edd5bba8c826605f1c2e319410c50c900f1b5df172751c", 9_616_335),
        ("windows", "x86_64") => ("win-x64-shared-MT-Release-lib", "895a0160132486804490370626028fc97eac9c2fa3fcf6284b838ebbe4d15050", 8_720_908),
        ("windows", "aarch64") => ("win-arm64-shared-MT-Release-lib", "e8da283ed187faa322fe2037822e1cb91f37a78d83e31adb1d1961b8ab52a528", 8_283_983),
        _ => return None,
    })
}

/// A line to say, and the WAV file where it goes.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Line {
    pub text: String,
    pub lang: String,
    /// From 1.
    pub speaker: u32,
    pub speed: f32,
    pub out: PathBuf,
}

/// Whether there is an engine for this system.
pub fn available() -> bool {
    library().is_some()
}

/// The folder only gets its name when everything is in place.
pub fn installed(dir: &Path) -> bool {
    dir.join("voice.bin").is_file()
}

/// Downloads the engine and the voices into `dir`. `progress` receives bytes done and total.
pub fn install(dir: &Path, mut progress: impl FnMut(u64, u64)) -> Result<(), String> {
    if installed(dir) {
        return Ok(());
    }
    let (name, sha, size) = library().ok_or("there are no voices for this system")?;
    let part = dir.with_extension("part");
    let _ = fs::remove_dir_all(&part);
    fs::create_dir_all(&part).map_err(|e| e.to_string())?;
    let total = size + MODEL.2;
    let r = download(&format!("{RELEASES}/v2.0.4/sherpa-onnx-v2.0.4-{name}.tar.bz2"), sha, &part, |n| progress(n, total))
        .and_then(|()| download(&format!("{RELEASES}/{}", MODEL.0), MODEL.1, &part, |n| progress(size + n, total)))
        .and_then(|()| {
            let _ = fs::remove_dir_all(dir);
            fs::rename(&part, dir).map_err(|e| e.to_string())
        });
    if r.is_err() {
        let _ = fs::remove_dir_all(&part);
    }
    r
}

fn download(url: &str, sha: &str, dir: &Path, mut progress: impl FnMut(u64)) -> Result<(), String> {
    let mut r = ureq::get(url).call().map_err(|e| format!("could not download the voices: {e}"))?;
    let mut body = r.body_mut().with_config().limit(MODEL.2 * 2).reader();
    let file = dir.join("download");
    let mut out = fs::File::create(&file).map_err(|e| e.to_string())?;
    let (mut hash, mut done, mut buf) = (Sha256::new(), 0, vec![0; 1 << 16]);
    loop {
        let n = body.read(&mut buf).map_err(|e| format!("the download was interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        progress(done);
    }
    drop(out);
    if hash.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>() != sha {
        return Err("the download is damaged; try again".into());
    }
    let mut tar = tar::Archive::new(bzip2::read::BzDecoder::new(std::io::BufReader::new(fs::File::open(&file).map_err(|e| e.to_string())?)));
    for e in tar.entries().map_err(|e| e.to_string())? {
        let mut e = e.map_err(|e| e.to_string())?;
        let path = e.path().map_err(|e| e.to_string())?.into_owned();
        // Only the name counts: nothing can be written outside the folder.
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
        if e.header().entry_type().is_file() && !name.contains("cxx-api") && !name.ends_with(".lib") {
            std::io::copy(&mut e, &mut fs::File::create(dir.join(name)).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        }
    }
    fs::remove_file(file).map_err(|e| e.to_string())
}

/// Says the lines, one after another. Meant to run in a process of its own.
pub fn speak(dir: &Path, lines: &[Line]) -> Result<(), String> {
    let voice = ffi::Voice::load(dir)?;
    for l in lines {
        let samples = voice.say(&l.text, &l.lang, l.speaker.saturating_sub(1), l.speed)?;
        let part = l.out.with_extension("part");
        fs::write(&part, wav(&samples)).and_then(|()| fs::rename(&part, &l.out)).map_err(|e| format!("{}: {e}", l.out.display()))?;
    }
    Ok(())
}

/// 16-bit mono WAV.
fn wav(samples: &[f32]) -> Vec<u8> {
    let n = samples.len() as u32 * 2;
    let mut v = Vec::with_capacity(44 + n as usize);
    v.extend(b"RIFF");
    v.extend((36 + n).to_le_bytes());
    v.extend(b"WAVEfmt ");
    v.extend(16u32.to_le_bytes());
    v.extend(1u16.to_le_bytes());
    v.extend(1u16.to_le_bytes());
    v.extend(RATE.to_le_bytes());
    v.extend((RATE * 2).to_le_bytes());
    v.extend(2u16.to_le_bytes());
    v.extend(16u16.to_le_bytes());
    v.extend(b"data");
    v.extend(n.to_le_bytes());
    v.extend(samples.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()));
    v
}
