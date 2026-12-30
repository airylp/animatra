//! What the film looks like at a given time. Pure and deterministic: the preview, the exported
//! video and any future engine draw exactly the same frame.

use crate::model::*;
use crate::text::hash;
use std::f32::consts::{PI, TAU};

pub type V3 = [f32; 3];

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scale(a: V3, k: f32) -> V3 {
    a.map(|v| v * k)
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn mix3(a: V3, b: V3, t: f32) -> V3 {
    [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)]
}
fn len(a: V3) -> f32 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Share of the turn that the body makes towards whoever it is talking to.
const TURN: f32 = 0.45;

/// Height in meters of a character with `height: 1.0`.
pub const BODY: f32 = 1.7;

/// Joint angles in radians. The rest pose stands with the arms down, looking at +Z.
/// Negative X rotations swing a limb forward.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    /// Vertical offset of the hips, in body heights.
    pub lift: f32,
    /// Above 1 stretches, below 1 squashes.
    pub stretch: f32,
    pub torso: V3,
    pub head: V3,
    /// Shoulder (forward, outward) and elbow, for the left (+X) and right arms.
    pub arms: [[f32; 3]; 2],
    /// Hip and knee.
    pub legs: [[f32; 2]; 2],
    pub mouth_open: f32,
    /// -1 sad, 1 happy.
    pub smile: f32,
    /// -1 angry, 1 worried or surprised.
    pub brow: f32,
    /// 0 closed, 1 normal, above 1 wide open.
    pub eyes: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActorState {
    pub character: String,
    pub position: V3,
    /// Radians around Y; 0 looks at +Z.
    pub yaw: f32,
    pub pose: Pose,
    /// The camera is inside this character.
    pub hidden: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraState {
    pub eye: V3,
    pub target: V3,
    pub roll: f32,
    /// Vertical, in radians.
    pub fov: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub scene: usize,
    pub shot: String,
    /// Seconds since the shot started.
    pub shot_time: f32,
    pub place: Place,
    pub time: DayTime,
    pub style: Style,
    pub actors: Vec<ActorState>,
    pub camera: CameraState,
    /// Speaker and line.
    pub subtitle: Option<(String, String)>,
}

/// Frame at `t` seconds, seen by the chosen take. `None` if there are no shots.
pub fn evaluate(p: &Project, t: f32) -> Option<Frame> {
    evaluate_take(p, t, None)
}

/// Same, but seen by another take of the current shot.
pub fn evaluate_take(p: &Project, t: f32, take: Option<&str>) -> Option<Frame> {
    let mut start = 0.0;
    let count = p.shots().count();
    for (i, (scene, shot)) in p.shots().enumerate() {
        if t < start + shot.duration || i + 1 == count {
            let local = (t - start).clamp(0.0, shot.duration);
            let index = p.scenes[scene].shots.iter().position(|s| s.id == shot.id)?;
            return Some(frame(p, scene, index, local, t.max(0.0), take));
        }
        start += shot.duration;
    }
    None
}

/// Feet of an actor at the start of a shot, after the previous ones.
fn mark_at(scene: &Scene, shot: usize, who: &str) -> Option<([f32; 2], f32)> {
    let m = scene.actors.iter().find(|m| m.character == who)?;
    let mut pos = [m.x, m.z];
    for s in &scene.shots[..shot] {
        for v in s.moves.iter().filter(|v| v.character == who) {
            pos = v.to.unwrap_or(pos);
        }
    }
    Some((pos, m.facing.to_radians()))
}

/// Whoever sits through several shots, or is not the one acting when the scene opens, is already
/// seated when the shot starts.
fn seated_before(scene: &Scene, shot: usize, who: &str) -> bool {
    let sits = |s: &Shot| s.moves.iter().any(|m| m.character == who && m.clip == Clip::Sit);
    sits(&scene.shots[shot]) && if shot == 0 { scene.shots[0].character.as_deref() != Some(who) } else { sits(&scene.shots[shot - 1]) }
}

fn frame(p: &Project, scene_i: usize, shot_i: usize, local: f32, global: f32, take: Option<&str>) -> Frame {
    let scene = &p.scenes[scene_i];
    let shot = &scene.shots[shot_i];
    let k = local / shot.duration.max(0.01);
    // Drawn animation holds each pose for two frames (12 poses per second).
    let hold = |t: f32| if p.style == Style::Cartoon { t } else { (t * 12.0 + 1e-3).floor() / 12.0 };
    let (at, ag) = (hold(local), hold(global));
    let ak = (at / shot.duration.max(0.01)).clamp(0.0, 1.0);

    let place = |who: &str, k: f32| -> Option<[f32; 2]> {
        let (from, _) = mark_at(scene, shot_i, who)?;
        let to = shot.moves.iter().find(|m| m.character == who).and_then(|m| m.to).unwrap_or(from);
        let e = mix(k, smooth(k), 0.5);
        Some([mix(from[0], to[0], e), mix(from[1], to[1], e)])
    };
    // During a line people look at the speaker, and the speaker at the nearest person.
    let nearest = |who: &str, from: [f32; 2]| {
        scene.actors.iter().filter(|a| a.character != who).filter_map(|a| place(&a.character, ak)).min_by(|a, b| {
            let d = |p: &[f32; 2]| (p[0] - from[0]).hypot(p[1] - from[1]);
            d(a).total_cmp(&d(b))
        })
    };

    let mut actors = Vec::new();
    for mark in &scene.actors {
        let who = &mark.character;
        let (Some((from, facing)), Some(pos)) = (mark_at(scene, shot_i, who), place(who, ak)) else { continue };
        let mv = shot.moves.iter().find(|m| &m.character == who);
        let goal = mv.and_then(|m| m.to).filter(|g| (g[0] - from[0]).hypot(g[1] - from[1]) > 0.05);
        let speaker = shot.kind == LineKind::Dialogue && shot.character.as_ref() == Some(who);
        let looks_at = if shot.kind == LineKind::Dialogue && !speaker {
            shot.character.as_deref().and_then(|c| place(c, ak))
        } else if speaker {
            nearest(who, pos)
        } else {
            None
        };
        let yaw = match (goal, looks_at) {
            (Some(g), _) => (g[0] - from[0]).atan2(g[1] - from[1]),
            // Bodies stay open to the camera: only part of the turn.
            (None, Some(o)) => (o[0] - pos[0]).atan2(o[1] - pos[1]).clamp(-PI * 0.6, PI * 0.6) * TURN,
            _ => facing,
        };
        let clip = mv.map_or(Clip::Idle, |m| if goal.is_some() && m.clip == Clip::Idle { Clip::Walk } else { m.clip });
        let clip = if goal.is_none() && matches!(clip, Clip::Walk | Clip::Run) && mv.is_some_and(|m| m.to.is_some()) { Clip::Idle } else { clip };
        let distance = goal.map(|g| (g[0] - from[0]).hypot(g[1] - from[1]));
        let seed = hash(who);
        let mut pose = animate(clip, if seated_before(scene, shot_i, who) { at + 1.0 } else { at }, shot.duration, distance);
        breathe(&mut pose, ag, seed);
        let mine = shot.character.as_ref() == Some(who) || shot.kind == LineKind::Action && mv.is_some();
        express(&mut pose, if mine { shot.emotion } else { Emotion::Neutral });
        if speaker {
            talk(&mut pose, at, shot.duration, clip, shot.emotion, seed, crate::voice::mouth(p, &shot.id, at));
        }
        if looks_at.is_some() {
            // The head finishes the turn that the body leaves halfway.
            pose.head[1] += yaw / TURN * 0.16;
        }
        let mut position = [pos[0], 0.0, pos[1]];
        if p.style == Style::StopMotion {
            // The puppets are moved by hand: tiny errors between poses.
            let n = hash(&format!("{who}{}", (ag * 12.0).round() as i64));
            let j = |s: u32| ((n >> s & 255) as f32 / 255.0 - 0.5) * 2.0;
            position[0] += j(0) * 0.001;
            pose.torso[2] += j(8) * 0.003;
            pose.head[0] += j(16) * 0.005;
            pose.arms[0][0] += j(20) * 0.012;
            pose.arms[1][0] += j(4) * 0.012;
        }
        actors.push(ActorState { character: who.clone(), position, yaw, pose, hidden: false });
    }

    let default = Take::default();
    let take = take.and_then(|id| shot.takes.iter().find(|t| t.id == id)).or(shot.take()).unwrap_or(&default);
    // The camera follows the poses that are seen: if it moved on between two of them, people would
    // shake against the background. In stop motion it is moved by hand too, once per pose.
    let (ck, ct) = if p.style == Style::StopMotion { (ak, at) } else { (k, local) };
    let camera = camera(p, shot, take, &mut actors, &|w, q| place(w, if q == ck { ak } else { q }), ck, ct);
    let subtitle = (shot.kind == LineKind::Dialogue).then(|| {
        let name = shot.character.as_deref().and_then(|c| p.character(c)).map_or("", |c| &c.name);
        (name.to_owned(), shot.text.clone())
    });
    Frame { scene: scene_i, shot: shot.id.clone(), shot_time: local, place: scene.place, time: scene.time, style: p.style, actors, camera, subtitle }
}

// ------------------------------------------------------------------ animation

fn animate(clip: Clip, t: f32, duration: f32, distance: Option<f32>) -> Pose {
    let mut p = Pose { stretch: 1.0, eyes: 1.0, ..Default::default() };
    p.arms = [[0.0, 0.14, -0.18]; 2];
    // Fades gestures in and out at the ends of the shot.
    let env = smooth(t / 0.35) * smooth((duration - t) / 0.35);
    let wave = |hz: f32| (t * TAU * hz).sin();
    match clip {
        Clip::Idle => {}
        Clip::Walk | Clip::Run => {
            let run = clip == Clip::Run;
            // Steps match the distance, so that feet do not slide.
            let cycles = distance.map_or(duration * if run { 1.5 } else { 0.95 }, |d| (d / if run { 2.2 } else { 1.35 }).max(1.0).round());
            let a = t / duration * cycles * TAU;
            let amp = if run { 0.95 } else { 0.55 } * smooth(t / 0.2) * smooth((duration - t) / 0.2);
            let s = a.sin();
            p.legs = [[-s * amp, (-a.cos()).max(0.0) * amp * 1.3], [s * amp, a.cos().max(0.0) * amp * 1.3]];
            p.arms = [[s * amp * 0.9, 0.12, if run { -1.3 } else { -0.35 }], [-s * amp * 0.9, 0.12, if run { -1.3 } else { -0.35 }]];
            p.lift = (2.0 * a).cos().abs() * if run { 0.05 } else { 0.018 } * amp;
            p.torso = [if run { 0.22 } else { 0.05 }, s * 0.08 * amp, 0.0];
        }
        Clip::Wave => {
            p.arms[1] = [0.0, mix(0.14, 2.55, env), mix(-0.18, -0.35 + wave(2.2) * 0.45, env)];
            p.torso[2] = 0.06 * env;
            p.head[2] = 0.1 * env;
        }
        Clip::Jump => {
            let c = (t / 0.95).fract();
            let (crouch, air) = if c < 0.25 { ((c / 0.25 * PI).sin(), 0.0) } else if c < 0.8 { (0.0, ((c - 0.25) / 0.55 * PI).sin()) } else { (((c - 0.8) / 0.2 * PI).sin() * 0.7, 0.0) };
            p.lift = air * 0.24 - crouch * 0.07;
            p.stretch = 1.0 + air * 0.08 - crouch * 0.12;
            p.legs = [[-crouch * 0.6 - air * 0.25, crouch * 1.1 + air * 0.5], [-crouch * 0.6 + air * 0.15, crouch * 1.1 + air * 0.3]];
            p.arms = [[crouch * 0.7, 0.2 + air * 2.3, -0.3]; 2];
        }
        Clip::Point => p.arms[1] = [-1.45 * env, 0.14, mix(-0.18, -0.04, env)],
        Clip::Nod => p.head[0] = (wave(1.4) * 0.2 + 0.08) * env,
        Clip::Shake => p.head[1] = wave(1.3) * 0.42 * env,
        Clip::Cheer => {
            p.arms = [[0.0, mix(0.14, 2.6 + wave(3.0) * 0.18, env), -0.25]; 2];
            p.lift = wave(1.5).abs() * 0.06 * env;
            p.stretch = 1.0 + wave(3.0) * 0.03 * env;
        }
        Clip::Sit => {
            let e = smooth(t / 0.6);
            p.lift = -0.235 * e;
            p.legs = [[-1.5 * e, 1.5 * e]; 2];
            p.arms = [[-0.5 * e, 0.12, -0.6 * e]; 2];
        }
        Clip::Dance => {
            let (s, c) = (wave(1.0), (t * TAU).cos());
            p.lift = (t * TAU * 2.0).sin().abs() * 0.025;
            p.torso = [0.0, s * 0.35, c * 0.12];
            p.head[2] = -c * 0.16;
            p.arms = [[-0.7 - s * 0.7, 0.9 + c * 0.3, -1.2], [-0.7 + s * 0.7, 0.9 - c * 0.3, -1.2]];
            p.legs = [[-s.max(0.0) * 0.6, s.max(0.0) * 0.9], [s.min(0.0) * 0.6, -s.min(0.0) * 0.9]];
        }
        Clip::Think => {
            p.arms[1] = [mix(0.0, -0.75, env), -0.12 * env, mix(-0.18, -2.15, env)];
            p.arms[0] = [mix(0.0, -0.45, env), -0.1 * env, mix(-0.18, -1.45, env)];
            p.head = [0.06 * env, -0.18 * env, 0.14 * env];
        }
    }
    p
}

fn breathe(p: &mut Pose, t: f32, seed: u32) {
    let phase = (seed % 100) as f32 / 100.0;
    let b = ((t / 3.2 + phase) * TAU).sin();
    p.torso[0] += b * 0.012;
    p.arms[0][1] += b * 0.02;
    p.arms[1][1] += b * 0.02;
    p.head[1] += ((t / 5.3 + phase) * TAU).sin() * 0.04;
    let period = 2.7 + phase * 1.6;
    let c = (t + phase * 9.0) % period;
    if c < 0.16 {
        p.eyes *= 1.0 - (c / 0.16 * PI).sin();
    }
}

fn express(p: &mut Pose, e: Emotion) {
    let (smile, brow, eyes, head) = match e {
        Emotion::Neutral => (0.25, 0.0, 1.0, 0.0),
        Emotion::Happy => (1.0, 0.25, 1.0, -0.05),
        Emotion::Sad => (-0.9, 0.9, 0.75, 0.2),
        Emotion::Angry => (-0.7, -1.0, 0.8, 0.08),
        Emotion::Surprised => (0.0, 0.8, 1.3, -0.08),
        Emotion::Scared => (-0.5, 1.0, 1.3, 0.05),
    };
    p.smile = smile;
    p.brow = brow;
    p.eyes *= eyes;
    p.head[0] += head;
    match e {
        Emotion::Surprised => p.mouth_open = 0.55,
        Emotion::Sad => p.torso[0] += 0.1,
        _ => {}
    }
}

/// The mouth follows the sound of the line (`level`). Without sound, it makes syllables at a
/// natural pace, with short pauses.
fn talk(p: &mut Pose, t: f32, duration: f32, clip: Clip, e: Emotion, seed: u32, level: Option<f32>) {
    if t > duration - 0.35 && level.is_none_or(|l| l < 0.05) {
        p.mouth_open = 0.0;
        return;
    }
    let syllable = (t * 5.5 * PI).sin().abs();
    let phrase = 0.55 + 0.45 * (t * 2.3 + seed as f32 % 7.0).sin();
    p.mouth_open = level.unwrap_or_else(|| (syllable * phrase).clamp(0.05, 1.0));
    p.head[0] += (t * 2.1 * TAU / 2.0).sin() * 0.05;
    p.head[2] += (t * 0.7 * TAU).sin() * 0.05;
    if clip == Clip::Idle {
        let strong = if matches!(e, Emotion::Neutral | Emotion::Sad) { 0.55 } else { 1.0 };
        let g = |f: f32, o: f32| ((t * f + o).sin() * 0.5 + 0.5) * strong * smooth(t / 0.4);
        p.arms[1] = [-0.55 * g(2.1, 0.0), 0.16, -0.18 - 1.25 * g(2.1, 0.3)];
        p.arms[0] = [-0.4 * g(1.3, 2.0), 0.16, -0.18 - 1.0 * g(1.3, 2.2)];
    }
}

// ------------------------------------------------------------------ cameras

/// Height of the center of the head, where the eyes are.
fn eye_height(p: &Project, who: &str) -> f32 {
    let (height, head) = p.character(who).map_or((1.0, 1.0), |c| (c.design.height, c.design.head));
    height * BODY * (0.676 + 0.14 * head)
}

fn camera(p: &Project, shot: &Shot, take: &Take, actors: &mut [ActorState], place: &dyn Fn(&str, f32) -> Option<[f32; 2]>, k: f32, t: f32) -> CameraState {
    let present = |c: &String| actors.iter().any(|a| &a.character == c);
    let subject = take.subject.clone().filter(present).or(shot.character.clone().filter(present)).or(actors.first().map(|a| a.character.clone()));
    let Some(subject) = subject else {
        // Nobody on stage: a view of the place.
        let eye = [mix(-1.5, 1.5, if take.movement == Movement::Fixed { 0.5 } else { k }), 2.4, 9.0];
        return CameraState { eye, target: [0.0, 1.4, 0.0], roll: 0.0, fov: 0.7 };
    };
    // With a fixed camera the subject may cross the frame; the others follow it.
    let follow = |who: &str| place(who, if matches!(take.movement, Movement::Fixed | Movement::Pan | Movement::Tilt) { 0.5 } else { k }).unwrap_or_default();
    let s = follow(&subject);
    let h = p.character(&subject).map_or(1.0, |c| c.design.height) * BODY;
    let head = p.character(&subject).map_or(1.0, |c| c.design.head);
    let eyes = eye_height(p, &subject);
    let sitting = shot.moves.iter().any(|m| m.character == subject && m.clip == Clip::Sit);
    let drop = if sitting { actors.iter().find(|a| a.character == subject).map_or(0.0, |a| -a.pose.lift * h) } else { 0.0 };
    let other = actors
        .iter()
        .filter(|a| a.character != subject)
        .map(|a| (a.character.clone(), follow(&a.character)))
        .min_by(|a, b| (a.1[0] - s[0]).hypot(a.1[1] - s[1]).total_cmp(&(b.1[0] - s[0]).hypot(b.1[1] - s[1])));

    // Visible height and center of the frame for each framing.
    let (mut view, mut center) = match take.framing {
        Framing::ExtremeWide => (h * 3.4, h * 1.0),
        Framing::Wide => (h * 2.1, h * 0.72),
        Framing::Full => (h * 1.35, h * 0.54),
        Framing::American => (h * 0.95, h * 0.68),
        Framing::Medium => (h * 0.72, h * 0.8),
        Framing::CloseUp => (h * 0.49 * head, eyes - h * 0.015),
        Framing::ExtremeCloseUp => (h * 0.27 * head, eyes - h * 0.02),
    };
    center -= drop;
    if shot.moves.iter().any(|m| m.character == subject && matches!(m.clip, Clip::Jump | Clip::Cheer)) {
        // Room for the arms and the jump.
        view *= 1.3;
        center += h * 0.12;
    }
    let mut focus = [s[0], center, s[1]];
    let aspect = p.width as f32 / p.height as f32;
    let yaw = actors.iter().find(|a| a.character == subject).map_or(0.0, |a| a.yaw);
    // The camera stays on the audience side (+Z), so it never crosses the 180° line.
    let mut azimuth = (yaw * 0.7).clamp(-1.0, 1.0);
    if matches!(take.framing, Framing::Wide | Framing::ExtremeWide) || take.movement == Movement::Tracking {
        azimuth *= 0.25;
    }
    let mut fov: f32 = match take.framing {
        Framing::ExtremeWide | Framing::Wide => 0.75,
        Framing::Full | Framing::American => 0.6,
        _ => 0.45,
    };
    let mut roll = 0.0;

    match (take.relation, &other) {
        (Relation::TwoShot, Some((o, op))) => {
            let both = h.max(p.character(o).map_or(1.0, |c| c.design.height) * BODY);
            // Wide shots gather everybody, not only the two.
            let mut xs = vec![s[0], op[0]];
            if matches!(take.framing, Framing::Wide | Framing::ExtremeWide) {
                xs.extend(actors.iter().map(|a| follow(&a.character)[0]).filter(|x| (x - s[0]).abs() < 7.0));
            }
            let (lo, hi) = xs.iter().fold((f32::MAX, f32::MIN), |(l, h), x| (l.min(*x), h.max(*x)));
            view = view.max((hi - lo + 1.3) / aspect * 1.05).max(both * 0.8);
            focus = [(lo + hi) / 2.0, center.max(both * 0.5), (s[1] + op[1]) / 2.0];
            azimuth = 0.0;
        }
        (Relation::OverShoulder, Some((o, op))) => {
            let dir = [s[0] - op[0], s[1] - op[1]];
            let d = dir[0].hypot(dir[1]).max(0.3);
            let dir = [dir[0] / d, dir[1] / d];
            let oh = eye_height(p, o);
            // Behind the other's shoulder, shifted to the audience side.
            let mut eye = [op[0] - dir[0] * 0.95, oh * 1.06, op[1] - dir[1] * 0.95 + 1.25];
            eye = drift(eye, [s[0], eyes, s[1]], take.movement, k, t);
            let aim = [mix(s[0], op[0], 0.3), eyes * 0.92 - drop, s[1] + 0.1];
            return CameraState { eye, target: aim, roll: if take.angle == Angle::Dutch { 0.2 } else { 0.0 }, fov: 0.6 };
        }
        (Relation::Pov, Some((o, op))) => {
            let eye = [op[0], eye_height(p, o), op[1]];
            if let Some(a) = actors.iter_mut().find(|a| &a.character == o) {
                a.hidden = true;
            }
            let bob = (t * 2.0).sin() * 0.01;
            return CameraState { eye: add(eye, [0.0, bob, 0.0]), target: [s[0], eyes * 0.95 - drop, s[1]], roll: 0.0, fov: 0.8 };
        }
        _ => {}
    }

    let elevation: f32 = match take.angle {
        Angle::Eye => 0.05,
        Angle::High => 0.55,
        Angle::Low => -0.24,
        Angle::Overhead => 1.45,
        Angle::Worm => -0.55,
        Angle::Dutch => {
            roll = 0.22;
            0.05
        }
    };
    if aspect < 1.0 {
        // Vertical video: keep the shoulders inside the frame.
        view = view.max(h * 0.5 / aspect);
        fov = fov.max(0.6);
    }
    let dist = view / 2.0 / (fov / 2.0).tan();
    let (sa, ca) = azimuth.sin_cos();
    let (se, ce) = elevation.sin_cos();
    let mut eye = add(focus, scale([sa * ce, se, ca * ce], dist));
    // Low cameras stay above the floor.
    eye[1] = eye[1].max(0.12);
    let mut target = focus;
    match take.movement {
        Movement::Pan => target[0] += mix(-0.35, 0.0, smooth(k)) * view * aspect * 0.6,
        Movement::Tilt => target[1] = mix(h * 0.1, target[1], smooth(k * 1.2)),
        _ => eye = drift(eye, focus, take.movement, k, t),
    }
    CameraState { eye, target, roll, fov }
}

/// Moves the camera around its subject during the shot.
fn drift(eye: V3, focus: V3, m: Movement, k: f32, t: f32) -> V3 {
    let v = sub(eye, focus);
    match m {
        Movement::PushIn => mix3(eye, focus, 0.24 * smooth(k)),
        Movement::PullOut => add(eye, scale(v, 0.45 * smooth(k))),
        Movement::Orbit => {
            let (s, c) = ((k - 0.5) * 0.9).sin_cos();
            add(focus, [v[0] * c + v[2] * s, v[1], -v[0] * s + v[2] * c])
        }
        Movement::Crane => add(eye, [0.0, len(v) * 0.4 * smooth(k), 0.0]),
        Movement::Handheld => {
            let a = len(v) * 0.012;
            add(eye, [a * ((t * 2.3).sin() + (t * 4.1).sin() * 0.5), a * ((t * 2.9 + 1.0).sin() + (t * 5.3).sin() * 0.4), 0.0])
        }
        _ => eye,
    }
}

/// Cuts that jump over the 180° line between two characters, as (previous shot, shot).
pub fn axis_jumps(p: &Project) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut start = 0.0;
    let mut last: Option<(usize, String, f32)> = None;
    for (scene, shot) in p.shots() {
        let f = evaluate(p, start + shot.duration * 0.5);
        start += shot.duration;
        let Some(f) = f.filter(|f| f.actors.len() == 2) else { continue };
        if shot.take().is_some_and(|t| t.relation == Relation::Pov) {
            continue;
        }
        let mut a: Vec<_> = f.actors.iter().collect();
        a.sort_by(|x, y| x.character.cmp(&y.character));
        let (a, b, e) = (a[0].position, a[1].position, f.camera.eye);
        let side = ((b[0] - a[0]) * (e[2] - a[2]) - (b[2] - a[2]) * (e[0] - a[0])).signum();
        if let Some((s, id, before)) = &last
            && *s == scene
            && *before != side
        {
            out.push((id.clone(), shot.id.clone()));
        }
        last = Some((scene, shot.id.clone(), side));
    }
    out
}
