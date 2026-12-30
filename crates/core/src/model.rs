//! The project file. Plain data, saved as readable JSON.

use serde::{Deserialize, Serialize};

/// Declares an enum with its list of values and its name in the project file.
macro_rules! choices {
    ($(#[$m:meta])* $name:ident { $first:ident = $fs:literal $(, $v:ident = $s:literal)* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum $name { #[default] #[serde(rename = $fs)] $first, $(#[serde(rename = $s)] $v),* }
        impl $name {
            pub const ALL: &'static [$name] = &[$name::$first, $($name::$v),*];
            pub fn key(self) -> &'static str { match self { $name::$first => $fs, $($name::$v => $s),* } }
        }
    };
}

choices!(/// Visual style of the film.
    Style { Cartoon = "cartoon", Anime = "anime", StopMotion = "stop_motion" });
choices!(Species { Human = "human", Cat = "cat", Robot = "robot" });
choices!(Hair { Short = "short", Long = "long", Bun = "bun", Spiky = "spiky", Curly = "curly", Ponytail = "ponytail", Bald = "bald" });
choices!(Outfit { Shirt = "shirt", Dress = "dress", Coat = "coat" });
choices!(Accessory { None = "none", Glasses = "glasses", Hat = "hat", Cap = "cap", Bow = "bow", Scarf = "scarf", Beard = "beard" });
choices!(Place { Park = "park", Street = "street", Room = "room", Stage = "stage" });
choices!(DayTime { Day = "day", Sunset = "sunset", Night = "night" });
choices!(Emotion { Neutral = "neutral", Happy = "happy", Sad = "sad", Angry = "angry", Surprised = "surprised", Scared = "scared" });
choices!(/// What an actor does during a shot.
    Clip { Idle = "idle", Walk = "walk", Run = "run", Wave = "wave", Jump = "jump", Point = "point", Nod = "nod",
        Shake = "shake", Cheer = "cheer", Sit = "sit", Dance = "dance", Think = "think" });
choices!(/// Change made to a generated voice.
    VoiceEffect { None = "none", Robot = "robot", Radio = "radio", Giant = "giant" });
choices!(LineKind { Action = "action", Dialogue = "dialogue" });
choices!(Author { Rules = "rules", Ai = "ai", User = "user" });
choices!(Framing { Full = "full", ExtremeWide = "extreme_wide", Wide = "wide", American = "american", Medium = "medium",
    CloseUp = "close_up", ExtremeCloseUp = "extreme_close_up" });
choices!(Angle { Eye = "eye_level", High = "high", Low = "low", Overhead = "overhead", Worm = "worm_eye", Dutch = "dutch" });
choices!(Relation { Single = "single", OverShoulder = "over_shoulder", TwoShot = "two_shot", Pov = "pov" });
choices!(Movement { Fixed = "fixed", Pan = "pan", Tilt = "tilt", Tracking = "tracking", PushIn = "push_in", PullOut = "pull_out",
    Orbit = "orbit", Crane = "crane", Handheld = "handheld" });

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    /// Version of the file format.
    pub format: u32,
    pub title: String,
    pub style: Style,
    pub fps: u32,
    pub width: u32,
    pub height: u32,
    pub script: String,
    pub characters: Vec<Character>,
    pub scenes: Vec<Scene>,
    pub audio: Vec<AudioClip>,
    /// Whether the lines without a recorded voice are said by a generated one.
    pub voices: bool,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            format: 1,
            title: "Untitled".into(),
            style: Style::Cartoon,
            fps: 24,
            width: 1920,
            height: 1080,
            script: String::new(),
            characters: vec![],
            scenes: vec![],
            audio: vec![],
            voices: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Character {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub notes: String,
    /// False while it is only a proposal made from the script.
    #[serde(default)]
    pub approved: bool,
    #[serde(default)]
    pub design: Design,
    /// Generated voice; every character of a project has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<Voice>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Voice {
    /// From 1 to 10; the first five sound higher.
    pub speaker: u32,
    /// 1 is the natural one.
    pub pitch: f32,
    pub speed: f32,
    pub effect: VoiceEffect,
}

impl Default for Voice {
    fn default() -> Self {
        Self { speaker: 1, pitch: 1.0, speed: 1.0, effect: VoiceEffect::None }
    }
}

/// Parametric look of a character. Colors are `#rrggbb`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Design {
    pub species: Species,
    /// 1.0 is an adult; children are around 0.7.
    pub height: f32,
    pub build: f32,
    pub head: f32,
    pub skin: String,
    pub hair: Hair,
    pub hair_color: String,
    pub eye_color: String,
    pub outfit: Outfit,
    pub top_color: String,
    pub bottom_color: String,
    pub shoe_color: String,
    pub accessory: Accessory,
    pub accessory_color: String,
}

impl Default for Design {
    fn default() -> Self {
        Self {
            species: Species::Human,
            height: 1.0,
            build: 1.0,
            head: 1.0,
            skin: "#f2c6a0".into(),
            hair: Hair::Short,
            hair_color: "#4a2f22".into(),
            eye_color: "#2b2b35".into(),
            outfit: Outfit::Shirt,
            top_color: "#e4572e".into(),
            bottom_color: "#2e4a7d".into(),
            shoe_color: "#33302e".into(),
            accessory: Accessory::None,
            accessory_color: "#f2b705".into(),
        }
    }
}

impl Design {
    pub fn check(&self) -> Result<(), String> {
        for (name, v, lo, hi) in [
            ("height", self.height, 0.5, 1.4),
            ("build", self.build, 0.6, 1.6),
            ("head", self.head, 0.7, 1.6),
        ] {
            if !(lo..=hi).contains(&v) {
                return Err(format!("{name} must be between {lo} and {hi}"));
            }
        }
        for c in [&self.skin, &self.hair_color, &self.eye_color, &self.top_color, &self.bottom_color, &self.shoe_color, &self.accessory_color] {
            parse_color(c).ok_or_else(|| format!("«{c}» is not a #rrggbb color"))?;
        }
        Ok(())
    }
}

/// `#rrggbb` → sRGB components from 0 to 1.
pub fn parse_color(s: &str) -> Option<[f32; 3]> {
    let h = s.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii())?;
    let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok().map(|v| v as f32 / 255.0);
    Some([c(0)?, c(2)?, c(4)?])
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub id: String,
    pub heading: String,
    #[serde(default)]
    pub place: Place,
    #[serde(default)]
    pub time: DayTime,
    /// Where each actor stands when the scene starts.
    pub actors: Vec<Mark>,
    pub shots: Vec<Shot>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub character: String,
    pub x: f32,
    pub z: f32,
    /// Degrees; 0 looks at the audience (+Z), 90 to the right of the frame (+X).
    #[serde(default)]
    pub facing: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shot {
    pub id: String,
    /// Seconds.
    pub duration: f32,
    #[serde(default)]
    pub kind: LineKind,
    /// Who speaks or leads the action.
    #[serde(default)]
    pub character: Option<String>,
    pub text: String,
    #[serde(default)]
    pub emotion: Emotion,
    #[serde(default)]
    pub moves: Vec<ActorMove>,
    /// The same moment seen by several virtual cameras.
    pub takes: Vec<Take>,
    /// Id of the take used in the film.
    pub chosen: String,
}

impl Shot {
    pub fn take(&self) -> Option<&Take> {
        self.takes.iter().find(|t| t.id == self.chosen).or(self.takes.first())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ActorMove {
    pub character: String,
    #[serde(default)]
    pub clip: Clip,
    /// Destination on the floor (x, z).
    #[serde(default)]
    pub to: Option<[f32; 2]>,
}

/// A virtual camera for a shot.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Take {
    pub id: String,
    pub framing: Framing,
    pub angle: Angle,
    pub relation: Relation,
    pub movement: Movement,
    /// Main character; by default, the one of the shot.
    pub subject: Option<String>,
    pub reason: String,
    pub author: Author,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioClip {
    pub id: String,
    pub path: String,
    /// If set, `start` counts from the beginning of that shot and the clip follows it.
    #[serde(default)]
    pub shot: Option<String>,
    #[serde(default)]
    pub start: f32,
    #[serde(default = "one")]
    pub gain: f32,
    /// It is the line of the shot, said by its character.
    #[serde(default, skip_serializing_if = "is_false")]
    pub voice: bool,
    /// Key of a generated line; `None` if the sound was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speech: Option<String>,
    /// Opening of the mouth, a digit from 0 to 9 for every 1/20 of a second.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mouth: String,
}

fn is_false(v: &bool) -> bool {
    !v
}

fn one() -> f32 {
    1.0
}

impl Project {
    pub fn duration(&self) -> f32 {
        self.shots().map(|(_, s)| s.duration).sum::<f32>() + 0.0
    }

    /// Every shot in film order, with the index of its scene.
    pub fn shots(&self) -> impl Iterator<Item = (usize, &Shot)> {
        self.scenes.iter().enumerate().flat_map(|(i, s)| s.shots.iter().map(move |t| (i, t)))
    }

    pub fn shot(&self, id: &str) -> Option<&Shot> {
        self.shots().find(|(_, s)| s.id == id).map(|(_, s)| s)
    }

    pub fn shot_start(&self, id: &str) -> Option<f32> {
        let mut t = 0.0;
        for (_, s) in self.shots() {
            if s.id == id {
                return Some(t);
            }
            t += s.duration;
        }
        None
    }

    pub fn character(&self, id: &str) -> Option<&Character> {
        self.characters.iter().find(|c| c.id == id)
    }

    /// Position of an audio clip in the film, in seconds.
    pub fn audio_start(&self, clip: &AudioClip) -> Option<f32> {
        match &clip.shot {
            Some(s) => self.shot_start(s).map(|t| t + clip.start),
            None => Some(clip.start),
        }
    }

    pub fn from_json(s: &str) -> Result<Self, String> {
        let mut p: Self = serde_json::from_str(s).map_err(|e| format!("invalid project: {e}"))?;
        if p.format > 1 {
            return Err("this project was made with a newer version of Animatra".into());
        }
        for c in &p.characters {
            c.design.check().and_then(|()| c.voice.as_ref().map_or(Ok(()), Voice::check)).map_err(|e| format!("{}: {e}", c.name))?;
        }
        crate::voice::assign(&mut p);
        Ok(p)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("a project is always valid JSON")
    }
}
