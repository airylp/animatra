//! Who says what, and with which voice. The sound itself is made elsewhere: here only what is
//! needed is decided, and the result placed in the film.

use crate::model::*;
use crate::text::{fold, has, hash, language, words};
use std::collections::HashMap;

/// Voices to choose from, numbered from 1. The first half sounds higher.
pub const SPEAKERS: u32 = 10;
/// Levels of the mouth per second of sound.
pub const MOUTH_RATE: f32 = 20.0;
/// Silence before a generated line.
const LEAD: f32 = 0.15;

/// A line that needs a generated voice.
#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    pub shot: String,
    /// The same text said in the same way has the same key.
    pub key: String,
    pub text: String,
    pub lang: &'static str,
    pub voice: Voice,
}

pub fn wanted(text: &str, lang: &'static str, voice: &Voice, shot: &str, engine: &str) -> Wanted {
    let id = format!("{engine}|{lang}|{}|{:.2}|{:.2}|{}|{text}", voice.speaker, voice.pitch, voice.speed, voice.effect.key());
    Wanted { shot: shot.into(), key: format!("{:08x}{:08x}", hash(&id), hash(&format!("{text}|{id}"))), text: text.into(), lang, voice: voice.clone() }
}

impl Voice {
    pub fn check(&self) -> Result<(), String> {
        if !(1..=SPEAKERS).contains(&self.speaker) {
            return Err(format!("the speaker goes from 1 to {SPEAKERS}"));
        }
        if !(0.6..=1.6).contains(&self.pitch) || !(0.6..=1.6).contains(&self.speed) {
            return Err("pitch and speed go from 0.6 to 1.6".into());
        }
        Ok(())
    }
}

/// Proposes a voice for the characters that have none, different from each other if possible.
pub fn assign(p: &mut Project) {
    for i in 0..p.characters.len() {
        if p.characters[i].voice.is_none() {
            let taken: Vec<u32> = p.characters.iter().filter_map(|c| c.voice.as_ref()).map(|v| v.speaker).collect();
            p.characters[i].voice = Some(propose(&p.characters[i], &taken));
        }
    }
}

fn propose(c: &Character, taken: &[u32]) -> Voice {
    let ws = words(&c.notes);
    let half = SPEAKERS / 2;
    let small = c.design.height < 0.85;
    let robot = c.design.species == Species::Robot;
    let female = has(&ws, "girl woman lady mother grandmother queen princess witch nina mujer senora madre mama abuela dona reina princesa bruja fille femme dame mere reine princesse sorciere");
    let male = has(&ws, "boy man father grandfather king prince wizard nino hombre senor padre papa abuelo rey principe mago garcon homme pere roi sorcier");
    let start = hash(&fold(&c.name));
    let pool: Vec<u32> = if female || small && !robot {
        (1..=half).collect()
    } else if male || robot {
        (half + 1..=SPEAKERS).collect()
    } else {
        (1..=SPEAKERS).collect()
    };
    let nth = |i: usize| pool[(start as usize + i) % pool.len()];
    let speaker = (0..pool.len()).map(nth).find(|s| !taken.contains(s)).unwrap_or(nth(0));
    Voice { speaker, pitch: if small && !robot { 1.2 } else { 1.0 }, speed: 1.0, effect: if robot { VoiceEffect::Robot } else { VoiceEffect::None } }
}

/// Lines of the film to be said by a generated voice: those without a recorded one.
pub fn lines(p: &Project, engine: &str) -> Vec<Wanted> {
    if !p.voices {
        return vec![];
    }
    let lang = language(&p.script);
    let recorded = |id: &str| p.audio.iter().any(|a| a.voice && a.speech.is_none() && a.shot.as_deref() == Some(id));
    p.shots()
        .filter(|(_, s)| s.kind == LineKind::Dialogue && s.text.chars().any(char::is_alphanumeric) && !recorded(&s.id))
        .filter_map(|(_, s)| Some(wanted(&s.text, lang, p.character(s.character.as_deref()?)?.voice.as_ref()?, &s.id, engine)))
        .collect()
}

/// Seconds that a shot needs for a line that lasts `sound`.
fn room(sound: f32) -> f32 {
    ((LEAD + sound + 0.3) * 10.0).ceil() / 10.0
}

/// Places the generated lines: `ready` has the path and the mouth of each key. Old versions
/// stay until the new one is ready, unless nobody is going to make it (`last`).
pub fn settle(p: &mut Project, lines: &[Wanted], ready: &HashMap<String, (String, String)>, last: bool) {
    p.audio.retain(|a| match &a.speech {
        Some(k) => lines.iter().any(|w| Some(&w.shot) == a.shot.as_ref() && (&w.key == k || !last)),
        None => true,
    });
    for w in lines {
        let Some((path, mouth)) = ready.get(&w.key) else { continue };
        let old = p.audio.iter().position(|a| a.speech.is_some() && a.shot.as_ref() == Some(&w.shot));
        let clip = AudioClip { id: format!("voice-{}", w.shot), path: path.clone(), shot: Some(w.shot.clone()), start: LEAD, gain: 1.0, voice: true, speech: Some(w.key.clone()), mouth: mouth.clone() };
        let before = old.map(|i| p.audio[i].clone());
        match old {
            Some(i) => p.audio[i] = AudioClip { gain: p.audio[i].gain, start: p.audio[i].start, ..clip },
            None => p.audio.push(clip),
        }
        if before.as_ref().is_some_and(|b| b.speech.as_ref() == Some(&w.key)) {
            continue;
        }
        // A duration that nobody chose follows the voice; a chosen one only grows if it is short.
        let length = |m: &str| room(m.len() as f32 / MOUTH_RATE);
        let Some(s) = p.scenes.iter_mut().flat_map(|s| &mut s.shots).find(|s| s.id == w.shot) else { continue };
        let own = [Some(estimate(s.kind, &s.text)), before.map(|b| length(&b.mouth))].into_iter().flatten().any(|d| (d - s.duration).abs() < 0.01);
        s.duration = if own { length(mouth) } else { s.duration.max(length(mouth)) };
    }
}

/// First duration of a shot, by the length of its text.
pub fn estimate(kind: LineKind, text: &str) -> f32 {
    let count = words(text).len() as f32;
    let d = match kind {
        LineKind::Dialogue => (count * 0.38 + 0.8).clamp(1.6, 12.0),
        LineKind::Action => (count * 0.3 + 0.8).clamp(2.4, 6.0),
    };
    (d * 10.0).round() / 10.0
}

/// Opening of the mouth in a shot, from 0 to 1, if its line has a sound.
pub fn mouth(p: &Project, shot: &str, t: f32) -> Option<f32> {
    let a = p.audio.iter().find(|a| a.voice && !a.mouth.is_empty() && a.shot.as_deref() == Some(shot))?;
    let at = (t - a.start) * MOUTH_RATE;
    let level = |i: f32| if i < 0.0 { 0.0 } else { a.mouth.as_bytes().get(i as usize).map_or(0.0, |b| b.saturating_sub(b'0').min(9) as f32 / 9.0) };
    let i = at.floor();
    Some(level(i) + (level(i + 1.0) - level(i)) * (at - i))
}
