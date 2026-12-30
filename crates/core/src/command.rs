//! Every change to a project, as data. The interface and the AI use the same commands, so
//! anything an assistant does can be seen, reviewed and undone.

use crate::model::*;
use crate::text::slug;
use crate::{design, direct, voice};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Command {
    SetTitle { title: String },
    SetStyle { style: Style },
    SetFormat { width: u32, height: u32, fps: u32 },
    /// Replaces the script and rebuilds the scenes, keeping the shots whose line did not change.
    WriteScript { script: String },
    AddCharacter { name: String, #[serde(default)] description: String, #[serde(default)] design: Option<Value> },
    UpdateCharacter { character: String, #[serde(default)] name: Option<String>, #[serde(default)] approved: Option<bool>, #[serde(default)] design: Option<Value>, #[serde(default)] voice: Option<Value> },
    RemoveCharacter { character: String },
    ImportCharacter { data: Character, #[serde(default)] replace: Option<String> },
    SetScene { scene: String, #[serde(default)] place: Option<Place>, #[serde(default)] time: Option<DayTime> },
    PlaceActor { scene: String, character: String, x: f32, z: f32, #[serde(default)] facing: f32 },
    RemoveActor { scene: String, character: String },
    UpdateShot { shot: String, #[serde(default)] duration: Option<f32>, #[serde(default)] emotion: Option<Emotion> },
    SetAction { shot: String, character: String, clip: Clip, #[serde(default)] to: Option<[f32; 2]> },
    AddTake { shot: String, #[serde(flatten)] take: Take, #[serde(default = "yes")] choose: bool },
    UpdateTake { shot: String, take_id: String, changes: Value },
    ChooseTake { shot: String, take_id: String },
    RemoveTake { shot: String, take_id: String },
    AddAudio { path: String, #[serde(default)] shot: Option<String>, #[serde(default)] start: f32, #[serde(default)] gain: Option<f32>, #[serde(default)] voice: bool, #[serde(default)] mouth: String },
    UpdateAudio { audio: String, #[serde(default)] start: Option<f32>, #[serde(default)] gain: Option<f32> },
    RemoveAudio { audio: String },
    /// Turns the generated voices of the film on or off.
    SetVoices { on: bool },
}

fn yes() -> bool {
    true
}

/// Applies a partial JSON object over a value.
fn patch<T: Serialize + serde::de::DeserializeOwned>(base: &T, changes: Value) -> Result<T, String> {
    let mut v = serde_json::to_value(base).map_err(|e| e.to_string())?;
    let Value::Object(changes) = changes else { return Err("expected an object with the fields to change".into()) };
    let o = v.as_object_mut().ok_or("not an object")?;
    for (k, x) in changes {
        if !o.contains_key(&k) {
            return Err(format!("unknown field «{k}»; available: {}", o.keys().cloned().collect::<Vec<_>>().join(", ")));
        }
        o.insert(k, x);
    }
    serde_json::from_value(v).map_err(|e| e.to_string())
}

fn find_shot<'a>(p: &'a mut Project, id: &str) -> Result<&'a mut Shot, String> {
    p.scenes.iter_mut().flat_map(|s| &mut s.shots).find(|s| s.id == id).ok_or_else(|| format!("there is no shot «{id}»"))
}

fn find_scene<'a>(p: &'a mut Project, id: &str) -> Result<&'a mut Scene, String> {
    p.scenes.iter_mut().find(|s| s.id == id).ok_or_else(|| format!("there is no scene «{id}»"))
}

fn known(p: &Project, id: &str) -> Result<(), String> {
    p.character(id).map(|_| ()).ok_or_else(|| format!("there is no character «{id}»"))
}

fn within(name: &str, v: f32, lo: f32, hi: f32) -> Result<(), String> {
    if (lo..=hi).contains(&v) { Ok(()) } else { Err(format!("{name} must be between {lo} and {hi}")) }
}

fn free_id(taken: impl Fn(&str) -> bool, base: &str) -> String {
    if !taken(base) {
        return base.to_owned();
    }
    (2..).map(|n| format!("{base}-{n}")).find(|c| !taken(c)).unwrap()
}

/// Applies a command. On error the project may be half changed: use [`Editor::run`].
fn apply(p: &mut Project, c: Command) -> Result<String, String> {
    use Command::*;
    Ok(match c {
        SetTitle { title } => {
            p.title = title;
            "Title changed".into()
        }
        SetStyle { style } => {
            p.style = style;
            format!("Style: {}", style.key())
        }
        SetFormat { width, height, fps } => {
            if !(1..=60).contains(&fps) || !(160..=3840).contains(&width) || !(160..=3840).contains(&height) {
                return Err("size must be from 160 to 3840 and fps from 1 to 60".into());
            }
            if width % 2 + height % 2 != 0 {
                return Err("width and height must be even".into());
            }
            (p.width, p.height, p.fps) = (width, height, fps);
            format!("{width}×{height} at {fps} fps")
        }
        WriteScript { script } => {
            p.script = script;
            direct::direct(p)
        }
        AddCharacter { name, description, design } => {
            if name.trim().is_empty() {
                return Err("the character needs a name".into());
            }
            let id = free_id(|i| p.character(i).is_some(), &slug(&name));
            let mut d = design::propose(&name, &description);
            if let Some(v) = design {
                d = patch(&d, v)?;
            }
            d.check()?;
            p.characters.push(Character { id: id.clone(), name, notes: description, approved: false, design: d, voice: None });
            format!("Character added: {id}")
        }
        UpdateCharacter { character, name, approved, design, voice } => {
            let c = p.characters.iter_mut().find(|c| c.id == character).ok_or_else(|| format!("there is no character «{character}»"))?;
            if let Some(v) = design {
                c.design = patch(&c.design, v)?;
                c.design.check()?;
            }
            if let Some(v) = voice {
                let v = patch(&c.voice.clone().unwrap_or_default(), v)?;
                v.check()?;
                c.voice = Some(v);
            }
            if let Some(n) = name {
                c.name = n;
            }
            if let Some(a) = approved {
                c.approved = a;
            }
            format!("Character updated: {character}")
        }
        RemoveCharacter { character } => {
            known(p, &character)?;
            p.characters.retain(|c| c.id != character);
            for s in &mut p.scenes {
                s.actors.retain(|a| a.character != character);
                for t in &mut s.shots {
                    t.moves.retain(|m| m.character != character);
                    if t.character.as_ref() == Some(&character) {
                        t.character = None;
                    }
                    for k in &mut t.takes {
                        if k.subject.as_ref() == Some(&character) {
                            k.subject = None;
                        }
                    }
                }
            }
            format!("Character removed: {character}")
        }
        ImportCharacter { data, replace } => {
            data.design.check()?;
            if let Some(id) = replace {
                let c = p.characters.iter_mut().find(|c| c.id == id).ok_or_else(|| format!("there is no character «{id}»"))?;
                c.design = data.design;
                c.voice = data.voice.or(c.voice.take());
                c.approved = true;
                format!("{id} now looks like {}", data.name)
            } else {
                let id = free_id(|i| p.character(i).is_some(), &slug(&data.name));
                p.characters.push(Character { id: id.clone(), ..data });
                format!("Character added: {id}")
            }
        }
        SetScene { scene, place, time } => {
            let s = find_scene(p, &scene)?;
            s.place = place.unwrap_or(s.place);
            s.time = time.unwrap_or(s.time);
            format!("{scene}: {}, {}", s.place.key(), s.time.key())
        }
        PlaceActor { scene, character, x, z, facing } => {
            known(p, &character)?;
            within("x", x, -12.0, 12.0)?;
            within("z", z, -8.0, 8.0)?;
            let s = find_scene(p, &scene)?;
            let m = Mark { character: character.clone(), x, z, facing };
            match s.actors.iter_mut().find(|a| a.character == character) {
                Some(a) => *a = m,
                None => s.actors.push(m),
            }
            format!("{character} placed at ({x}, {z})")
        }
        RemoveActor { scene, character } => {
            find_scene(p, &scene)?.actors.retain(|a| a.character != character);
            format!("{character} is no longer in {scene}")
        }
        UpdateShot { shot, duration, emotion } => {
            if let Some(d) = duration {
                within("duration", d, 0.2, 120.0)?;
            }
            let s = find_shot(p, &shot)?;
            s.duration = duration.unwrap_or(s.duration);
            s.emotion = emotion.unwrap_or(s.emotion);
            format!("{shot}: {:.1} s, {}", s.duration, s.emotion.key())
        }
        SetAction { shot, character, clip, to } => {
            known(p, &character)?;
            if let Some([x, z]) = to {
                within("x", x, -12.0, 12.0)?;
                within("z", z, -8.0, 8.0)?;
            }
            let s = find_shot(p, &shot)?;
            s.moves.retain(|m| m.character != character);
            s.moves.push(ActorMove { character: character.clone(), clip, to });
            format!("{character}: {} in {shot}", clip.key())
        }
        AddTake { shot, mut take, choose } => {
            if let Some(c) = &take.subject {
                known(p, c)?;
            }
            let s = find_shot(p, &shot)?;
            take.id = free_id(|i| s.takes.iter().any(|t| t.id == i), &format!("take-{}", s.takes.len() + 1));
            let id = take.id.clone();
            if choose {
                s.chosen = id.clone();
            }
            s.takes.push(take);
            format!("{id} added to {shot}")
        }
        UpdateTake { shot, take_id, changes } => {
            let s = find_shot(p, &shot)?;
            let t = s.takes.iter_mut().find(|t| t.id == take_id).ok_or_else(|| format!("there is no «{take_id}» in {shot}"))?;
            let new: Take = patch(t, changes)?;
            *t = Take { id: take_id.clone(), ..new };
            let subject = t.subject.clone();
            if let Some(c) = subject {
                known(p, &c)?;
            }
            format!("{take_id} of {shot} updated")
        }
        ChooseTake { shot, take_id } => {
            let s = find_shot(p, &shot)?;
            if !s.takes.iter().any(|t| t.id == take_id) {
                return Err(format!("there is no «{take_id}» in {shot}"));
            }
            s.chosen = take_id.clone();
            format!("{shot} uses {take_id}")
        }
        RemoveTake { shot, take_id } => {
            let s = find_shot(p, &shot)?;
            if s.takes.len() < 2 {
                return Err("a shot needs at least one take".into());
            }
            s.takes.retain(|t| t.id != take_id);
            if s.chosen == take_id {
                s.chosen = s.takes[0].id.clone();
            }
            format!("{take_id} removed from {shot}")
        }
        AddAudio { path, shot, start, gain, voice, mouth } => {
            within("start", start, 0.0, 36000.0)?;
            if let Some(s) = &shot {
                find_shot(p, s)?;
            }
            let gain = gain.unwrap_or(1.0);
            within("gain", gain, 0.0, 4.0)?;
            let id = free_id(|i| p.audio.iter().any(|a| a.id == i), &format!("audio-{}", p.audio.len() + 1));
            p.audio.push(AudioClip { id: id.clone(), path, voice: voice && shot.is_some(), shot, start, gain, speech: None, mouth });
            format!("Audio added: {id}")
        }
        UpdateAudio { audio, start, gain } => {
            let a = p.audio.iter_mut().find(|a| a.id == audio).ok_or_else(|| format!("there is no audio «{audio}»"))?;
            a.start = start.unwrap_or(a.start).max(0.0);
            a.gain = gain.unwrap_or(a.gain).clamp(0.0, 4.0);
            format!("Audio updated: {audio}")
        }
        RemoveAudio { audio } => {
            if p.audio.iter().any(|a| a.id == audio && a.speech.is_some()) {
                return Err("this line is generated and would come back: set its gain to 0 to silence it, or turn the voices off".into());
            }
            let n = p.audio.len();
            p.audio.retain(|a| a.id != audio);
            if p.audio.len() == n {
                return Err(format!("there is no audio «{audio}»"));
            }
            format!("Audio removed: {audio}")
        }
        SetVoices { on } => {
            p.voices = on;
            format!("Generated voices {}", if on { "on" } else { "off" })
        }
    })
}

/// A project with its undo history.
#[derive(Default)]
pub struct Editor {
    project: Project,
    undo: Vec<Project>,
    redo: Vec<Project>,
    /// Continuous gesture in progress (dragging a slider), undone as a whole.
    group: Option<String>,
    /// Grows with every change.
    pub revision: u64,
    pub saved_revision: u64,
}

const HISTORY: usize = 200;

impl Editor {
    pub fn new(mut project: Project) -> Self {
        voice::assign(&mut project);
        Self { project, ..Default::default() }
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn dirty(&self) -> bool {
        self.revision != self.saved_revision
    }

    /// Runs a command; if it fails, the project stays as it was.
    pub fn run(&mut self, c: Command) -> Result<String, String> {
        self.group = None;
        self.apply(c, false)
    }

    /// Like [`run`](Self::run), but consecutive calls with the same key are undone together.
    pub fn run_grouped(&mut self, c: Command, key: &str) -> Result<String, String> {
        let same = self.group.as_deref() == Some(key);
        let r = self.apply(c, same);
        self.group = Some(key.to_owned());
        r
    }

    /// Ends the current gesture.
    pub fn end_group(&mut self) {
        self.group = None;
    }

    fn apply(&mut self, c: Command, merge: bool) -> Result<String, String> {
        let mut next = self.project.clone();
        let msg = apply(&mut next, c)?;
        voice::assign(&mut next);
        if next != self.project {
            let old = std::mem::replace(&mut self.project, next);
            if !merge {
                self.undo.push(old);
            }
            if self.undo.len() > HISTORY {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.revision += 1;
        }
        Ok(msg)
    }

    /// Changes what is worked out from the project, such as its generated voices. It is not a
    /// step of its own in the history.
    pub fn amend(&mut self, f: impl FnOnce(&mut Project)) -> bool {
        let mut next = self.project.clone();
        f(&mut next);
        let changed = next != self.project;
        if changed {
            self.project = next;
            self.revision += 1;
        }
        changed
    }

    /// Every version that undo and redo can bring back.
    pub fn history(&self) -> impl Iterator<Item = &Project> {
        self.undo.iter().chain(&self.redo)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        self.group = None;
        let Some(p) = self.undo.pop() else { return false };
        self.redo.push(std::mem::replace(&mut self.project, p));
        self.revision += 1;
        true
    }

    pub fn redo(&mut self) -> bool {
        self.group = None;
        let Some(p) = self.redo.pop() else { return false };
        self.undo.push(std::mem::replace(&mut self.project, p));
        self.revision += 1;
        true
    }
}
