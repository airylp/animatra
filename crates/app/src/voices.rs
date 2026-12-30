//! Keeps the generated voices of the project up to date, in the background.

use crate::host::{Host, this_program};
use animatra_ai::paths;
use animatra_core::{Voice, voice};
use animatra_media as media;
use animatra_voice as engine;
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

type Job = Arc<Mutex<Option<Result<(), String>>>>;

#[derive(Clone, Default, PartialEq)]
pub enum Install {
    #[default]
    None,
    Running(f32),
    Failed(String),
}

#[derive(Default)]
pub struct Voices {
    pub install: Arc<Mutex<Install>>,
    /// Lines being made; the result arrives here.
    job: Option<Job>,
    pub error: Option<String>,
    /// Version of the project already attended, and the last one seen with its time.
    done: Option<(u64, u64)>,
    seen: Option<((u64, u64), Instant)>,
    /// Whether they were installed the last time: the film gets its voices as soon as they are.
    able: Option<bool>,
}

fn dir() -> PathBuf {
    paths::config().join("voices").join(engine::ENGINE)
}

/// Lines already made, shared by all projects.
fn cache(key: &str) -> PathBuf {
    paths::config().join("voices").join("lines").join(format!("{key}.wav"))
}

/// Whether a line is among those already made, from where any project can take it again.
pub fn made(key: &str) -> bool {
    cache(key).is_file() && cache(key).with_extension("mouth").is_file()
}

pub fn installed() -> bool {
    engine::installed(&dir())
}

/// Downloads the voices; for the command line.
pub fn install(progress: impl FnMut(u64, u64)) -> Result<(), String> {
    engine::install(&dir(), progress)
}

/// The process that loads the engine: `animatra __voice LINES.json`.
pub fn speak(file: &Path) -> Result<(), String> {
    let lines: Vec<engine::Line> = serde_json::from_str(&fs::read_to_string(file).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    engine::speak(&dir(), &lines)
}

/// Makes the lines that are not in the cache.
pub fn make(lines: &[voice::Wanted]) -> Result<(), String> {
    let missing: Vec<_> = lines.iter().filter(|w| !cache(&w.key).with_extension("mouth").is_file()).collect();
    if missing.is_empty() {
        return Ok(());
    }
    if !installed() {
        return Err("the voices are not installed".into());
    }
    let work = crate::host::temp("voices");
    fs::create_dir_all(&work).and_then(|()| fs::create_dir_all(cache("x").parent().unwrap())).map_err(|e| e.to_string())?;
    let raw = |w: &voice::Wanted| work.join(format!("{}.wav", w.key));
    let r = (|| {
        let spec: Vec<_> = missing.iter().map(|w| engine::Line { text: w.text.clone(), lang: w.lang.into(), speaker: w.voice.speaker, speed: w.voice.speed, out: raw(w) }).collect();
        let file = work.join("lines.json");
        fs::write(&file, serde_json::to_string(&spec).unwrap()).map_err(|e| e.to_string())?;
        // The libraries of the engine look for each other in its folder.
        let mut c = this_program()?;
        for v in ["LD_LIBRARY_PATH", "DYLD_LIBRARY_PATH"] {
            c.env(v, dir());
        }
        let o = c.arg("__voice").arg(&file).stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
        if !o.status.success() {
            return Err(String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("the voices failed").to_owned());
        }
        for w in &missing {
            let out = cache(&w.key);
            media::dress(&raw(w), &out, engine::RATE, w.voice.pitch, w.voice.effect)?;
            // Written last: it tells that the line is complete.
            fs::write(out.with_extension("mouth"), media::mouth(&out)?).map_err(|e| e.to_string())?;
        }
        Ok(())
    })();
    let _ = fs::remove_dir_all(work);
    r
}

/// Something short to try a voice, in the language of the script.
pub fn sample(host: &Host, character: &str) -> Result<voice::Wanted, String> {
    let p = host.project();
    let c = p.character(character).ok_or_else(|| format!("there is no character «{character}»"))?;
    let lang = animatra_core::text::language(&p.script);
    let own = p.shots().find(|(_, s)| s.kind == animatra_core::LineKind::Dialogue && s.character.as_deref() == Some(character)).map(|(_, s)| s.text.clone());
    let text = own.unwrap_or_else(|| match lang {
        "es" => format!("Hola, soy {}. Esta es mi voz.", c.name),
        "fr" => format!("Bonjour, je suis {}. Voici ma voix.", c.name),
        _ => format!("Hello, I am {}. This is my voice.", c.name),
    });
    Ok(voice::wanted(&text, lang, &c.voice.clone().unwrap_or_else(Voice::default), "", engine::ENGINE))
}

pub fn file(w: &voice::Wanted) -> PathBuf {
    cache(&w.key)
}

impl Voices {
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    pub fn start_install(&self) {
        let mut s = self.install.lock().unwrap();
        if matches!(*s, Install::Running(_)) {
            return;
        }
        *s = Install::Running(0.0);
        let state = self.install.clone();
        thread::spawn(move || {
            let r = install(|n, total| *state.lock().unwrap() = Install::Running(n as f32 / total as f32));
            *state.lock().unwrap() = r.map_or_else(Install::Failed, |()| Install::None);
        });
    }

}

impl Host {
    /// To be called often. Returns at once.
    pub fn attend_voices(&mut self) {
        let v = &mut self.voices;
        if let Some(job) = &v.job {
            let Some(r) = job.lock().unwrap().take() else { return };
            v.job = None;
            v.error = r.err();
            if v.error.is_some() {
                // It is tried again after the next change.
                v.done = Some((self.epoch, self.editor.revision));
            }
        }
        // Looked at only while it can change.
        if self.voices.able != Some(true) {
            let able = Some(installed());
            if able != self.voices.able {
                (self.voices.able, self.voices.done) = (able, None);
            }
        }
        let now = (self.epoch, self.editor.revision);
        if self.voices.done == Some(now) {
            return;
        }
        // It waits for a pause, so as not to follow every step of a slider.
        match self.voices.seen {
            Some((s, t)) if s == now => {
                if t.elapsed() < Duration::from_millis(500) {
                    return;
                }
            }
            _ => return self.voices.seen = Some((now, Instant::now())),
        }
        let base = self.base();
        let p = self.project();
        let lines = voice::lines(p, engine::ENGINE);
        let placed = |w: &voice::Wanted| p.audio.iter().any(|a| a.speech.as_ref() == Some(&w.key) && a.shot.as_ref() == Some(&w.shot) && base.join(&a.path).is_file());
        let (mut ready, mut missing) = (HashMap::new(), vec![]);
        for w in lines.iter().filter(|w| !placed(w)) {
            match fs::read_to_string(cache(&w.key).with_extension("mouth")).ok().and_then(|m| Some((place(&w.key, &base)?, m))) {
                Some(r) => drop(ready.insert(w.key.clone(), r)),
                None => missing.push(w.clone()),
            }
        }
        let able = self.voices.able == Some(true);
        self.editor.amend(|p| voice::settle(p, &lines, &ready, !able));
        self.voices.done = Some((self.epoch, self.editor.revision));
        if !missing.is_empty() && able {
            let job = Arc::new(Mutex::new(None));
            self.voices.job = Some(job.clone());
            self.voices.done = None;
            thread::spawn(move || {
                let r = make(&missing);
                *job.lock().unwrap() = Some(r);
            });
        }
    }

    /// Copies the generated lines next to a project that gets a folder.
    pub fn bring_voices(&mut self, dir: &Path) {
        self.editor.amend(|p| {
            for a in p.audio.iter_mut().filter(|a| Path::new(&a.path).is_absolute()) {
                if let Some(path) = a.speech.as_ref().and_then(|k| place(k, dir)) {
                    a.path = path;
                }
            }
        });
    }
}

/// Path of a line for a project in `base`: a copy that travels with it, or the shared one.
fn place(key: &str, base: &Path) -> Option<String> {
    let from = cache(key);
    if base.as_os_str().is_empty() {
        return from.is_file().then(|| from.to_string_lossy().into_owned());
    }
    let to = base.join("voices").join(format!("{key}.wav"));
    if !to.is_file() {
        fs::create_dir_all(to.parent()?).ok()?;
        fs::copy(from, &to).ok()?;
    }
    Some(format!("voices/{key}.wav"))
}
