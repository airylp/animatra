//! Turns a script into characters, scenes and shots.

use crate::model::*;
use crate::script::{Element, parse, sentences};
use crate::text::{fold, has, slug, title_case, words};
use crate::{design, shots};

pub fn place_of(s: &str) -> Place {
    let w = words(s);
    if has(&w, "street calle city ciudad road avenida rue ville alley callejon") {
        Place::Street
    } else if has(&w, "stage escenario theater teatro escena scene concert* plató") {
        Place::Stage
    } else if has(&w, "park parque garden jardin forest bosque field campo beach playa parc foret plaza") {
        Place::Park
    } else if has(&w, "int interior room cuarto sala casa house kitchen cocina office oficina bedroom recamara habitacion chambre") {
        Place::Room
    } else {
        Place::Park
    }
}

pub fn time_of(s: &str) -> DayTime {
    let w = words(s);
    if has(&w, "night noche nuit midnight medianoche") {
        DayTime::Night
    } else if has(&w, "sunset dusk dawn atardecer amanecer ocaso crepuscul* aube coucher") {
        DayTime::Sunset
    } else {
        DayTime::Day
    }
}

pub fn emotion_of(hint: &str, text: &str) -> Emotion {
    let w = words(&format!("{hint} {text}"));
    if has(&w, "angry furious enojad* furios* molest* enfadad* rabia colere shout* grit*") {
        Emotion::Angry
    } else if has(&w, "sad triste tristes crying llor* cry melancol* pleur*") {
        Emotion::Sad
    } else if has(&w, "scared afraid asustad* miedo fear terror* peur temeros*") {
        Emotion::Scared
    } else if has(&w, "surprised sorprendid* sorpresa surprise astonish* asombrad* wow surpris*") {
        Emotion::Surprised
    } else if has(&w, "happy feliz content* alegre* smil* sonri* laugh* rie rien joy* joyeux heureu* excited emocionad*") || text.contains('!') {
        Emotion::Happy
    } else {
        Emotion::Neutral
    }
}

pub fn clip_of(s: &str) -> Clip {
    let w = words(s);
    const RULES: [(&str, Clip); 11] = [
        ("runs run running corre corren corriendo court", Clip::Run),
        ("walks walk walking camina caminan caminando enters enter entra entran leaves sale salen approaches acerca acercan llega llegan arrives goes va marche entre", Clip::Walk),
        ("waves wave waving saluda saludan saludando salue", Clip::Wave),
        ("jumps jump jumping salta saltan brinca saute", Clip::Jump),
        ("points point pointing senala senalan apunta montre", Clip::Point),
        ("dances dance dancing baila bailan danse", Clip::Dance),
        ("cheers celebrates celebra* festeja* fete", Clip::Cheer),
        ("sits sit sitting sienta sientan sentad* assis assoit", Clip::Sit),
        ("nods nod asiente asienten acquiesce", Clip::Nod),
        ("refuses niega niegan refuse", Clip::Shake),
        ("thinks think thinking piensa piensan pensativ* reflechit", Clip::Think),
    ];
    RULES.iter().find(|(k, _)| has(&w, k)).map_or(Clip::Idle, |(_, c)| *c)
}

/// Position of a character's name in a text, by whole words.
fn mention(text: &[String], name: &str) -> Option<usize> {
    let n = words(name);
    (!n.is_empty()).then(|| text.windows(n.len()).position(|w| w == n))?
}

fn without_parentheses(s: &str) -> String {
    let mut depth = 0;
    s.chars()
        .filter(|c| {
            depth += (*c == '(') as i32;
            let keep = depth == 0;
            depth -= (*c == ')') as i32;
            keep
        })
        .collect()
}

/// Rebuilds scenes and shots from `project.script`.
///
/// Characters already in the project are never changed, and a shot whose line is still in the
/// same scene keeps its takes, timing and movements. Returns a summary of what is new.
pub fn direct(p: &mut Project) -> String {
    let elements = parse(&p.script);
    let actions: Vec<String> = elements
        .iter()
        .filter_map(|e| if let Element::Action(a) = e { Some(sentences(a)) } else { None })
        .flatten()
        .collect();

    // Characters: everyone who speaks, plus anyone presented as «Name (description)».
    let mut names: Vec<String> = Vec::new();
    let mut add = |n: String| {
        if !n.is_empty() && !names.iter().any(|m| fold(m) == fold(&n)) {
            names.push(n);
        }
    };
    for e in &elements {
        match e {
            Element::Dialogue { name, .. } => add(title_case(name)),
            Element::Action(a) => {
                for (i, _) in a.match_indices(" (") {
                    // The capitalized words right before it: «Doña Luz (…)».
                    let start = a[..i].rfind(['.', ',', ';', ':', '!', '?', ')']).map_or(0, |k| k + 1);
                    let name: Vec<&str> = a[start..i].split_whitespace().rev().take_while(|w| w.chars().next().is_some_and(char::is_uppercase)).collect();
                    add(title_case(&name.into_iter().rev().collect::<Vec<_>>().join(" ")));
                }
            }
            _ => {}
        }
    }
    let mut proposed = Vec::new();
    for n in names {
        let id = slug(&n);
        if p.character(&id).is_some() {
            continue;
        }
        // Its own parenthesis if there is one; if not, the sentences that name it, without the
        // descriptions of other characters.
        let own = actions.iter().filter_map(|s| {
            let i = s.find(&format!("{n} ("))?;
            Some(s[i..].split_once('(')?.1.split_once(')')?.0.to_owned())
        });
        let mut notes: Vec<String> = own.collect();
        if notes.is_empty() {
            notes = actions.iter().filter(|s| mention(&words(s), &n).is_some()).map(|s| without_parentheses(s)).collect();
        }
        let notes = notes.join(" ");
        p.characters.push(Character { design: design::propose(&n, &notes), id, name: n.clone(), notes, approved: false });
        proposed.push(n);
    }

    let old = std::mem::take(&mut p.scenes);
    let mut kept_scenes: Vec<Option<Scene>> = old.into_iter().map(Some).collect();
    let mut next_shot = 1 + kept_scenes.iter().flatten().flat_map(|s| &s.shots).filter_map(|s| s.id.strip_prefix("shot-")?.parse::<usize>().ok()).max().unwrap_or(0);
    let mut next_scene = 1 + kept_scenes.iter().flatten().filter_map(|s| s.id.strip_prefix("scene-")?.parse::<usize>().ok()).max().unwrap_or(0);

    // Groups the elements by scene.
    let mut groups: Vec<(String, Vec<&Element>)> = Vec::new();
    for e in &elements {
        match e {
            Element::Heading(h) => groups.push((h.clone(), vec![])),
            e => {
                if groups.is_empty() {
                    groups.push((p.title.clone(), vec![]));
                }
                groups.last_mut().unwrap().1.push(e);
            }
        }
    }

    let (mut kept, mut created) = (0, 0);
    for (heading, elements) in groups {
        let mut before = kept_scenes.iter_mut().find(|s| s.as_ref().is_some_and(|s| s.heading == heading)).and_then(Option::take);
        let mut scene = Scene {
            id: before.as_ref().map_or_else(
                || {
                    next_scene += 1;
                    format!("scene-{}", next_scene - 1)
                },
                |b| b.id.clone(),
            ),
            place: before.as_ref().map_or_else(|| place_of(&heading), |b| b.place),
            time: before.as_ref().map_or_else(|| time_of(&heading), |b| b.time),
            heading,
            actors: vec![],
            shots: vec![],
        };

        // (kind, who, hint, text) for each line that becomes a shot.
        let mut lines: Vec<(LineKind, Option<String>, String, String)> = Vec::new();
        for e in elements {
            match e {
                Element::Dialogue { name, hint, text } => lines.push((LineKind::Dialogue, Some(slug(name)), hint.clone(), text.clone())),
                Element::Action(a) => {
                    for s in sentences(a) {
                        let ws = words(&s);
                        let who = p.characters.iter().filter_map(|c| Some((mention(&ws, &c.name)?, c.id.clone()))).min().map(|(_, c)| c);
                        lines.push((LineKind::Action, who, String::new(), s));
                    }
                }
                Element::Heading(_) => {}
            }
        }

        // Cast of the scene, in order of appearance, spread along the frame.
        let mut cast: Vec<String> = Vec::new();
        for (_, who, _, text) in &lines {
            let ws = words(text);
            let mut m: Vec<_> = p.characters.iter().filter_map(|c| Some((mention(&ws, &c.name)?, c.id.clone()))).collect();
            m.sort();
            // Someone named in a dialogue is not necessarily there.
            let named = m.into_iter().map(|(_, c)| c).filter(|_| who.is_none() || !text.is_empty());
            for c in who.iter().cloned().chain(named) {
                let speaks = lines.iter().any(|l| l.1.as_ref() == Some(&c) || (l.0 == LineKind::Action && words(&l.3).windows(1).any(|w| c.split('-').next() == Some(&w[0]))));
                if speaks && !cast.contains(&c) {
                    cast.push(c);
                }
            }
        }
        let n = cast.len() as f32;
        for (i, c) in cast.iter().enumerate() {
            let x = (i as f32 - (n - 1.0) / 2.0) * 1.7;
            let mark = before.as_ref().and_then(|b| b.actors.iter().find(|m| &m.character == c)).cloned();
            scene.actors.push(mark.unwrap_or(Mark { character: c.clone(), x, z: 0.0, facing: if n > 1.0 { -x.signum() * 35.0 } else { 0.0 } }));
        }

        let total = lines.len();
        for (i, (kind, who, hint, text)) in lines.into_iter().enumerate() {
            let same = |s: &Shot| s.kind == kind && s.character == who && s.text == text;
            if let Some(pos) = before.as_ref().and_then(|b| b.shots.iter().position(same)) {
                scene.shots.push(before.as_mut().unwrap().shots.remove(pos));
                kept += 1;
                continue;
            }
            let count = words(&text).len() as f32;
            let clip = if kind == LineKind::Action { clip_of(&text) } else { Clip::Idle };
            let mut moves = Vec::new();
            if let Some(w) = who.clone().filter(|_| kind == LineKind::Action) {
                let to = matches!(clip, Clip::Walk | Clip::Run).then(|| destination(&scene, &w, &text, p)).flatten();
                moves.push(ActorMove { character: w, clip, to });
            }
            let mut shot = Shot {
                id: format!("shot-{next_shot}"),
                duration: match kind {
                    LineKind::Dialogue => (count * 0.38 + 0.8).clamp(1.6, 12.0),
                    LineKind::Action => (count * 0.3 + 0.8).clamp(2.4, 6.0),
                },
                kind,
                character: who,
                emotion: emotion_of(&hint, &text),
                text,
                moves,
                takes: vec![],
                chosen: "take-1".into(),
            };
            shot.duration = (shot.duration * 10.0).round() / 10.0;
            next_shot += 1;
            created += 1;
            shot.takes = shots::recommend(&shot, i, i + 1 == total && total > 1, cast.len().saturating_sub(1));
            scene.shots.push(shot);
        }
        if !scene.shots.is_empty() {
            p.scenes.push(scene);
        }
    }
    // Sounds of shots that no longer exist would have no place in the film.
    let alive: Vec<String> = p.shots().map(|(_, s)| s.id.clone()).collect();
    p.audio.retain(|a| a.shot.as_ref().is_none_or(|s| alive.contains(s)));

    format!(
        "{} scenes, {} shots ({created} new, {kept} kept). Characters proposed: {}.",
        p.scenes.len(),
        kept + created,
        if proposed.is_empty() { "none".into() } else { proposed.join(", ") }
    )
}

/// Where a walk ends: next to the character named in the sentence, or out of the way.
fn destination(scene: &Scene, who: &str, text: &str, p: &Project) -> Option<[f32; 2]> {
    let ws = words(text);
    let me = scene.actors.iter().find(|m| m.character == who)?;
    // Where people are now, after the previous shots.
    let now = |id: &str| {
        let m = scene.actors.iter().find(|m| m.character == id)?;
        let moved = scene.shots.iter().flat_map(|s| &s.moves).filter(|v| v.character == id).filter_map(|v| v.to).next_back();
        Some(moved.unwrap_or([m.x, m.z]))
    };
    let here = now(who)?;
    let other = p.characters.iter().find(|c| c.id != who && mention(&ws, &c.name).is_some()).and_then(|c| now(&c.id));
    Some(match other {
        Some(o) => {
            let side = if here[0] == o[0] { -1.0 } else { (here[0] - o[0]).signum() };
            [o[0] + side * 1.05, o[1]]
        }
        None if has(&ws, "leaves sale salen away aleja* sort") => [here[0] + if here[0] < 0.0 { -4.5 } else { 4.5 }, here[1]],
        None => [if me.x <= 0.0 { here[0] + 1.6 } else { here[0] - 1.6 }, here[1] + 0.6],
    })
}
