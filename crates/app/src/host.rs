//! The open project and everything that can be done with it. The window and the AI assistants
//! share this object; it does not know about either.

use animatra_ai::{Content, Reply, paths, tools};
use animatra_core::{Author, Command, Editor, Project, eval, library::Library, shots};
use animatra_media as media;
use crate::voices::Install;
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Child, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

/// Extension of the project files.
pub const EXT: &str = "animatra";

pub enum Outcome {
    Now(Reply),
    /// Slow work, to be run in another thread.
    Later(Box<dyn FnOnce() -> Reply + Send>),
}

#[derive(Default)]
pub enum Export {
    #[default]
    None,
    Running { done: u32, total: u32, child: Child },
    Done(PathBuf),
    Failed(String),
}

#[derive(Default)]
pub struct Host {
    pub editor: Editor,
    pub path: Option<PathBuf>,
    pub export: Arc<Mutex<Export>>,
    /// Moment that an assistant asked to show, and whether to play from there.
    pub seek: Option<(f32, bool)>,
    /// Last changes made by an assistant, for the interface.
    pub log: Vec<String>,
    /// The same news for the web page, which may ask later: the number tells whether they are new.
    pub last_seek: (u64, f32, bool),
    pub last_change: (u64, String),
    /// Grows when another project is opened.
    pub epoch: u64,
    /// The current call comes from a person in the web page, not from an assistant.
    by_user: bool,
    pub voices: crate::voices::Voices,
}

pub fn library() -> Library {
    Library::new(paths::library())
}

pub fn temp(ext: &str) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir().join(format!("animatra-{}-{}.{ext}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)))
}

pub fn this_program() -> Result<std::process::Command, String> {
    Ok(media::quiet(std::env::current_exe().map_err(|e| e.to_string())?))
}

impl Host {
    pub fn project(&self) -> &Project {
        self.editor.project()
    }

    /// Folder where relative audio paths start.
    pub fn base(&self) -> PathBuf {
        self.path.as_ref().and_then(|p| p.parent()).map_or_else(PathBuf::new, Path::to_path_buf)
    }

    pub fn open(&mut self, path: &Path) -> Result<(), String> {
        let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        self.editor = Editor::new(Project::from_json(&text)?);
        self.epoch += 1;
        self.path = Some(std::path::absolute(path).unwrap_or(path.into()));
        Ok(())
    }

    /// Opens a file when the program starts. Unsaved work of another project is set aside as a
    /// normal project, and its path returned; if it is of the same project, it is recovered.
    pub fn open_keeping(&mut self, path: &Path) -> Result<Option<PathBuf>, String> {
        let wanted = std::path::absolute(path).unwrap_or(path.into());
        let mut old = Host::default();
        if old.recover() && old.editor.dirty() {
            if old.path.as_ref() == Some(&wanted) {
                *self = old;
                return Ok(None);
            }
            let dir = paths::config().join("recovered");
            fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let mut n = 1;
            let file = loop {
                let f = dir.join(format!("recovered-{n}.{EXT}"));
                if !f.exists() {
                    break f;
                }
                n += 1;
            };
            self.open(path)?;
            old.save(Some(file.clone()))?;
            return Ok(Some(file));
        }
        self.open(path).map(|_| None)
    }

    pub fn new_project(&mut self, title: &str) {
        self.editor = Editor::new(Project { title: title.into(), ..Default::default() });
        self.epoch += 1;
        self.path = None;
    }

    pub fn save(&mut self, path: Option<PathBuf>) -> Result<PathBuf, String> {
        let mut path = path.or(self.path.clone()).ok_or("give a path to save the project the first time")?;
        if path.extension().is_none_or(|e| e != EXT) {
            path.set_extension(EXT);
        }
        let path = std::path::absolute(&path).map_err(|e| e.to_string())?;
        let dir = path.parent().ok_or("invalid path")?.to_path_buf();
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        // The sounds travel with the project.
        let old = self.base();
        if old != dir && !old.as_os_str().is_empty() {
            for a in &self.project().audio {
                let (from, to) = (old.join(&a.path), dir.join(&a.path));
                // A generated line that is missing will be made again.
                if Path::new(&a.path).is_relative() && !to.exists() && (a.speech.is_none() || from.exists()) {
                    fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?;
                    fs::copy(&from, &to).map_err(|e| format!("{}: {e}", from.display()))?;
                }
            }
        }
        self.bring_voices(&dir);
        // Written aside and renamed: a failure never leaves half a project.
        let part = path.with_extension("animatra.part");
        fs::write(&part, self.project().to_json()).and_then(|_| fs::rename(&part, &path)).map_err(|e| e.to_string())?;
        self.path = Some(path.clone());
        self.editor.saved_revision = self.editor.revision;
        clear_autosave();
        Ok(path)
    }

    /// Copy of the unsaved work, recovered at the next start.
    pub fn autosave(&self) {
        let file = paths::autosave();
        let v = json!({"path": self.path, "saved": !self.editor.dirty(), "project": self.project()});
        let _ = fs::create_dir_all(paths::config());
        let _ = fs::write(&file, v.to_string());
    }

    pub fn recover(&mut self) -> bool {
        let Ok(text) = fs::read_to_string(paths::autosave()) else { return false };
        let Ok(mut v) = serde_json::from_str::<Value>(&text) else { return false };
        let Ok(p) = Project::from_json(&v["project"].take().to_string()) else { return false };
        self.editor = Editor::new(p);
        self.editor.revision = 1;
        if v["saved"] == true {
            self.editor.saved_revision = 1;
            clear_autosave();
        }
        self.path = v["path"].as_str().map(PathBuf::from);
        true
    }

    /// Copies a sound into the folder of the project, if it is already saved.
    pub fn bring_audio(&self, path: &str) -> Result<String, String> {
        let from = self.base().join(path);
        let from = std::path::absolute(&from).map_err(|e| e.to_string())?;
        let ok = from.extension().and_then(|e| e.to_str()).is_some_and(|e| ["wav", "mp3", "ogg", "m4a", "flac", "aac", "opus"].contains(&e.to_lowercase().as_str()));
        if !ok || !from.is_file() {
            return Err(format!("{} is not an audio file", from.display()));
        }
        let base = self.base();
        if base.as_os_str().is_empty() {
            return Ok(from.to_string_lossy().into_owned());
        }
        if let Ok(r) = from.strip_prefix(&base) {
            return Ok(r.to_string_lossy().into_owned());
        }
        let dir = base.join("audio");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let (stem, ext) = (from.file_stem().unwrap_or_default().to_string_lossy().into_owned(), from.extension().unwrap_or_default().to_string_lossy().into_owned());
        let mut to = dir.join(from.file_name().unwrap_or_default());
        let mut n = 2;
        while to.exists() {
            to = dir.join(format!("{stem}-{n}.{ext}"));
            n += 1;
        }
        fs::copy(&from, &to).map_err(|e| e.to_string())?;
        Ok(format!("audio/{}", to.file_name().unwrap_or_default().to_string_lossy()))
    }

    /// A call from an assistant.
    pub fn call(&mut self, tool: &str, args: Value) -> Outcome {
        let own = tool.strip_prefix("user:");
        self.by_user = own.is_some();
        let r = match own.and_then(|t| t.strip_prefix("__")) {
            Some(t) => self.page(t, &args),
            None => self.dispatch(own.unwrap_or(tool), args),
        };
        match r {
            Ok(o) => o,
            Err(e) => Outcome::Now(Err(e)),
        }
    }

    fn dispatch(&mut self, tool: &str, mut args: Value) -> Result<Outcome, String> {
        let text = |s: String| Ok(Outcome::Now(Ok(vec![Content::text(s)])));
        let str_of = |v: &Value, k: &str| v[k].as_str().map(str::to_owned);
        if !args.is_object() {
            args = json!({});
        }
        if tools::EDITS.contains(&tool) {
            args["command"] = tool.into();
            if tool == "add_audio" {
                let path = self.bring_audio(args["path"].as_str().unwrap_or_default())?;
                if args["voice"] == true {
                    args["mouth"] = media::mouth(&self.base().join(&path))?.into();
                }
                args["path"] = path.into();
            }
            let group = args.as_object_mut().and_then(|a| a.remove("group"));
            if tool == "add_take" && !self.by_user {
                args["author"] = Author::Ai.key().into();
            }
            if tool == "update_take" && !self.by_user {
                args["changes"]["author"] = Author::Ai.key().into();
            }
            let c: Command = serde_json::from_value(args).map_err(|e| e.to_string())?;
            let msg = match group.as_ref().and_then(Value::as_str) {
                Some(g) => self.editor.run_grouped(c, g)?,
                None => self.editor.run(c)?,
            };
            self.tell(&msg);
            return text(msg);
        }
        match tool {
            "get_project" => text(self.describe()),
            "get_shot_catalog" => {
                let lines: Vec<String> = shots::CATALOG.iter().map(|r| format!("{} {}: {}. Use: {}", r.group, r.key, r.shows, r.use_for)).collect();
                text(lines.join("\n"))
            }
            "undo" | "redo" => {
                let done = if tool == "undo" { self.editor.undo() } else { self.editor.redo() };
                if !done {
                    return Err(format!("nothing to {tool}"));
                }
                self.tell(tool);
                text(format!("{tool} done"))
            }
            "seek" => {
                let t = self.moment(&args, 0.0)?;
                self.last_seek = (self.last_seek.0 + 1, t, args["play"].as_bool().unwrap_or(false));
                self.seek = Some((t, args["play"].as_bool().unwrap_or(false)));
                text(format!("Showing second {t:.1}"))
            }
            "render_frame" => {
                let t = self.moment(&args, 0.5)?;
                let take = str_of(&args, "take_id");
                Ok(self.draw(960, vec![(t, take)]))
            }
            "storyboard" => {
                let only: Vec<&str> = args["shots"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                let p = self.project();
                if let Some(id) = only.iter().find(|id| p.shot(id).is_none()) {
                    return Err(format!("there is no shot «{id}»"));
                }
                let mut t = 0.0;
                let mut moments = vec![];
                for (_, s) in p.shots() {
                    if only.is_empty() || only.contains(&s.id.as_str()) {
                        moments.push((t + s.duration * 0.5, None));
                    }
                    t += s.duration;
                }
                Ok(self.draw(480, moments))
            }
            "compare_takes" => {
                let id = str_of(&args, "shot").ok_or("which shot?")?;
                let shot = self.project().shot(&id).ok_or_else(|| format!("there is no shot «{id}»"))?;
                let t = self.moment(&args, 0.5)?;
                Ok(self.draw(640, shot.takes.iter().map(|k| (t, Some(k.id.clone()))).collect()))
            }
            "library_list" => {
                let v = library().list();
                text(if v.is_empty() { "The library is empty".into() } else { serde_json::to_string_pretty(&v).unwrap() })
            }
            "library_save" => {
                let id = str_of(&args, "character").ok_or("which character?")?;
                let c = self.project().character(&id).ok_or_else(|| format!("there is no character «{id}»"))?;
                library().save(c)?;
                text(format!("{} saved to the library", c.name))
            }
            "library_use" => {
                let id = str_of(&args, "id").ok_or("which one?")?;
                let data = library().get(&id).ok_or_else(|| format!("«{id}» is not in the library"))?;
                let msg = self.editor.run(Command::ImportCharacter { data, replace: str_of(&args, "replace") })?;
                self.tell(&msg);
                text(msg)
            }
            "new_project" | "open_project" if self.editor.dirty() => Err("the current project has unsaved changes: use save_project first".into()),
            "new_project" => {
                self.new_project(args["title"].as_str().unwrap_or("Untitled"));
                text("New project".into())
            }
            "open_project" => {
                self.open(Path::new(args["path"].as_str().ok_or("which file?")?))?;
                text(self.describe())
            }
            "save_project" => {
                let p = self.save(str_of(&args, "path").map(PathBuf::from))?;
                text(format!("Saved in {}", p.display()))
            }
            "export_video" => {
                let p = PathBuf::from(args["path"].as_str().ok_or("where?")?);
                self.start_export(&p)?;
                text("Export started; check it with export_status".into())
            }
            "export_status" => text(match &*self.export.lock().unwrap() {
                Export::None => "Nothing is being exported".into(),
                Export::Running { done, total, .. } => format!("Frame {done} of {total}"),
                Export::Done(p) => format!("Finished: {}", p.display()),
                Export::Failed(e) => format!("Failed: {e}"),
            }),
            _ => Err(format!("unknown tool «{tool}»")),
        }
    }

    fn tell(&mut self, msg: &str) {
        if !self.by_user {
            self.log.push(msg.into());
            self.last_change = (self.last_change.0 + 1, msg.into());
        }
    }

    /// What only the web page asks for. Assistants cannot reach these: some discard work.
    fn page(&mut self, tool: &str, args: &Value) -> Result<Outcome, String> {
        let json = |v: Value| Ok(Outcome::Now(Ok(vec![Content::text(v.to_string())])));
        let discard = args["discard"] == true;
        match tool {
            "state" => {
                let version = format!("{}.{}.{}", std::process::id(), self.epoch, self.editor.revision);
                let mut v = json!({
                    "version": version, "dirty": self.editor.dirty(), "undo": self.editor.can_undo(), "redo": self.editor.can_redo(),
                    "file": self.path.as_ref().and_then(|p| p.file_stem()).map(|n| n.to_string_lossy()),
                    "seek": self.last_seek, "change": self.last_change,
                    "export": match &*self.export.lock().unwrap() {
                        Export::None => Value::Null,
                        Export::Running { done, total, .. } => json!({"progress": *done as f32 / (*total).max(1) as f32}),
                        Export::Done(p) => json!({"done": p.file_name().map(|n| n.to_string_lossy())}),
                        Export::Failed(e) => json!({"failed": e}),
                    },
                });
                let install = self.voices.install.lock().unwrap().clone();
                v["voices"] = json!({
                    "installed": crate::voices::installed(), "available": animatra_voice::available(), "busy": self.voices.busy(), "error": self.voices.error,
                    "installing": if let Install::Running(x) = &install { Some(x) } else { None }, "failed": if let Install::Failed(e) = &install { Some(e) } else { None },
                });
                if args["version"] != version.as_str() {
                    v["project"] = serde_json::from_str(&self.project().to_json()).unwrap();
                }
                json(v)
            }
            "snapshot" => json(json!({"project": self.project().to_json(), "base": self.base()})),
            "projects" => json(self.projects().iter().map(|p| json!({"path": p, "name": p.file_stem().map(|n| n.to_string_lossy())})).collect()),
            "files" => json(self.files()),
            "clean" => {
                let wanted: Vec<String> = serde_json::from_value(args["files"].clone()).map_err(|e| e.to_string())?;
                let (count, bytes) = crate::files::clean(&self.files(), &self.base(), &wanted)?;
                json(json!({"count": count, "bytes": bytes}))
            }
            "new" | "open" if self.editor.dirty() && !discard => Err("unsaved".into()),
            "new" => {
                self.new_project(args["title"].as_str().unwrap_or("Untitled"));
                clear_autosave();
                json(Value::Null)
            }
            "open" => {
                let path = PathBuf::from(args["path"].as_str().ok_or("which file?")?);
                // Only the projects of the list.
                if !self.projects().contains(&path) {
                    return Err("that project is not in the list".into());
                }
                self.open(&path)?;
                clear_autosave();
                json(Value::Null)
            }
            "save" => {
                let path = match args["name"].as_str() {
                    Some(n) => {
                        let p = paths::projects().join(format!("{}.{EXT}", file_name(n)));
                        if p.exists() && self.path.as_ref() != Some(&p) && args["replace"] != true {
                            return Err("exists".into());
                        }
                        Some(p)
                    }
                    None if self.path.is_none() => return Err("name".into()),
                    None => None,
                };
                let p = self.save(path)?;
                json(json!(p))
            }
            "install_voices" => {
                self.voices.start_install();
                json(Value::Null)
            }
            "say" => {
                let w = crate::voices::sample(self, args["character"].as_str().unwrap_or_default())?;
                Ok(Outcome::Later(Box::new(move || {
                    crate::voices::make(std::slice::from_ref(&w))?;
                    Ok(vec![Content::text(serde_json::json!(crate::voices::file(&w)).to_string())])
                })))
            }
            "audio" => {
                let from = PathBuf::from(args["path"].as_str().ok_or("which file?")?);
                json(json!(self.bring_audio(&from.to_string_lossy())?))
            }
            "export" => {
                let dir = if self.path.is_some() { self.base() } else { paths::projects() };
                fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                self.start_export(&dir.join(format!("{}.mp4", file_name(&self.project().title))))?;
                json(Value::Null)
            }
            "cancel_export" => {
                self.cancel_export();
                json(Value::Null)
            }
            "exported" => match &*self.export.lock().unwrap() {
                Export::Done(p) => json(json!(p)),
                _ => Err("there is no finished video".into()),
            },
            _ => Err(format!("unknown request «{tool}»")),
        }
    }

    /// What the project takes on disk.
    fn files(&self) -> Value {
        let videos = if self.path.is_some() { self.base() } else { paths::projects() };
        let mut names = vec![file_name(&self.project().title)];
        names.extend(self.path.as_ref().and_then(|p| p.file_stem()).map(|n| n.to_string_lossy().into_owned()).filter(|n| *n != names[0]));
        let last = if let Export::Done(p) = &*self.export.lock().unwrap() { Some(p.clone()) } else { None };
        // A generated line comes back from the lines already made; a recording would be lost.
        let lost = |a: &&animatra_core::AudioClip| a.speech.as_ref().is_none_or(|k| !crate::voices::made(k));
        let undo = self.editor.history().flat_map(|p| &p.audio).filter(lost).map(|a| a.path.clone()).collect();
        crate::files::report(self.project(), self.path.as_deref(), &videos, &names, last.as_deref(), &undo)
    }

    /// Projects that the web page can open: those of its folder and of the current one.
    fn projects(&self) -> Vec<PathBuf> {
        let mut dirs = vec![paths::projects()];
        if self.path.is_some() && self.base() != dirs[0] {
            dirs.push(self.base());
        }
        let files = dirs.iter().filter_map(|d| fs::read_dir(d).ok()).flatten().flatten().map(|e| e.path());
        let mut v: Vec<_> = files.filter(|p| p.extension().is_some_and(|e| e == EXT)).collect();
        v.sort();
        v
    }

    /// Second of the film for `{time}` or `{shot}`; `inside` is the point of the shot.
    fn moment(&self, args: &Value, inside: f32) -> Result<f32, String> {
        let p = self.project();
        if let Some(t) = args["time"].as_f64() {
            return Ok((t as f32).clamp(0.0, p.duration()));
        }
        let id = args["shot"].as_str().ok_or("give a time or a shot")?;
        let s = p.shot(id).ok_or_else(|| format!("there is no shot «{id}»"))?;
        Ok(p.shot_start(id).unwrap_or(0.0) + s.duration * inside)
    }

    fn describe(&self) -> String {
        let p = self.project();
        // Through text, so that 0.9 does not become 0.8999999761581421.
        let mut v: Value = serde_json::from_str(&p.to_json()).unwrap();
        // The user can hear them only if they are installed; the technical details are left out.
        v["voices_installed"] = crate::voices::installed().into();
        for a in v["audio"].as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
            a.remove("mouth");
            let made = a.remove("speech").is_some();
            a.insert("generated".into(), made.into());
        }
        v["duration"] = ((p.duration() as f64 * 10.0).round() / 10.0).into();
        v["file"] = json!(self.path);
        v["unsaved_changes"] = self.editor.dirty().into();
        let mut t = 0.0;
        for s in v["scenes"].as_array_mut().into_iter().flatten().flat_map(|s| s["shots"].as_array_mut().unwrap()) {
            s["starts_at"] = ((t * 10.0f64).round() / 10.0).into();
            t += s["duration"].as_f64().unwrap_or(0.0);
        }
        let jumps: Vec<String> = eval::axis_jumps(p).iter().map(|(a, b)| format!("the cut from {a} to {b} jumps over the 180° line")).collect();
        v["warnings"] = json!(jumps);
        v.to_string()
    }

    fn draw(&self, width: u32, moments: Vec<(f32, Option<String>)>) -> Outcome {
        let p = self.project().clone();
        Outcome::Later(Box::new(move || {
            let files = render_images(&p, width, &moments)?;
            let mut out = Vec::new();
            for ((t, take), png) in moments.iter().zip(files) {
                let shot = p.shots().find(|(_, s)| p.shot_start(&s.id).is_some_and(|a| (a..a + s.duration).contains(t))).map_or("end", |(_, s)| &s.id);
                out.push(Content::text(format!("{shot}, second {t:.1}{}", take.as_ref().map_or(String::new(), |t| format!(", {t}")))));
                out.push(Content::png(&png));
            }
            Ok(out)
        }))
    }

    pub fn start_export(&mut self, out: &Path) -> Result<(), String> {
        if out.extension().is_none_or(|e| !e.eq_ignore_ascii_case("mp4")) {
            return Err("the video must end in .mp4".into());
        }
        let mut state = self.export.lock().unwrap();
        if matches!(&*state, Export::Running { .. }) {
            return Err("another export is in progress".into());
        }
        let copy = temp(EXT);
        fs::write(&copy, self.project().to_json()).map_err(|e| e.to_string())?;
        let out = std::path::absolute(out).map_err(|e| e.to_string())?;
        let mut child = this_program()?
            .arg("export").arg(&copy).arg(&out).arg("--base").arg(self.base())
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let (stdout, stderr) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
        *state = Export::Running { done: 0, total: 1, child };
        let shared = self.export.clone();
        let errors = std::thread::spawn(move || std::io::read_to_string(stderr).unwrap_or_default());
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Some((a, b)) = line.split_once('/')
                    && let (Ok(a), Ok(b)) = (a.parse(), b.parse())
                    && let Export::Running { done, total, .. } = &mut *shared.lock().unwrap()
                {
                    (*done, *total) = (a, b);
                }
            }
            let err = errors.join().unwrap_or_default();
            let _ = fs::remove_file(copy);
            let mut s = shared.lock().unwrap();
            // Cancelled exports have already left this state.
            let Export::Running { child, .. } = &mut *s else { return };
            *s = match child.wait() {
                Ok(c) if c.success() => Export::Done(out),
                _ => Export::Failed(err.lines().last().unwrap_or("unknown error").to_owned()),
            };
        });
        Ok(())
    }

    pub fn cancel_export(&mut self) {
        let mut s = self.export.lock().unwrap();
        if let Export::Running { child, .. } = &mut *s {
            let _ = child.kill();
            let _ = child.wait();
            *s = Export::None;
        }
    }
}

/// A title as the name of a file, without anything that could lead to another folder.
fn file_name(title: &str) -> String {
    let clean: String = title.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { '-' } else { c }).take(80).collect();
    match clean.trim().trim_matches('.').trim() {
        "" => "Untitled".into(),
        n => n.into(),
    }
}

pub fn clear_autosave() {
    let _ = fs::remove_file(paths::autosave());
}

/// PNG images of several moments, drawn by another process so the window never stops.
pub fn render_images(p: &Project, width: u32, moments: &[(f32, Option<String>)]) -> Result<Vec<Vec<u8>>, String> {
    if p.shots().next().is_none() {
        return Err("the project has no shots yet: write the script first".into());
    }
    let (file, dir) = (temp(EXT), temp("frames"));
    fs::write(&file, p.to_json()).map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let spec = json!(moments);
    let o = this_program()?.arg("__frames").arg(&file).arg(&dir).arg(width.to_string()).arg(spec.to_string()).stdin(Stdio::null()).output();
    let r = o.map_err(|e| e.to_string()).and_then(|o| {
        if !o.status.success() {
            return Err(String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("could not draw").to_owned());
        }
        (0..moments.len()).map(|i| fs::read(dir.join(format!("{i}.png"))).map_err(|e| e.to_string())).collect()
    });
    let _ = fs::remove_file(file);
    let _ = fs::remove_dir_all(dir);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_cannot_leave_the_folder() {
        assert_eq!(file_name("../../etc/passwd"), "-..-etc-passwd");
        assert_eq!((file_name(".."), file_name("¿Qué? ")), ("Untitled".into(), "¿Qué-".into()));
    }

    #[test]
    fn an_assistant_cannot_use_the_requests_of_the_page() {
        let mut h = Host::default();
        assert!(matches!(h.call("__new", json!({"discard": true})), Outcome::Now(Err(_))));
        assert!(matches!(h.call("user:__state", json!({})), Outcome::Now(Ok(_))));
    }
}
