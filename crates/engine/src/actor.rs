//! Procedural characters: builds the body from a [`Design`] and moves it with a [`Pose`].

use crate::look::{Painter, hex};
use bevy::prelude::*;
use animatra_core::eval::{ActorState, BODY, Pose};
use animatra_core::{Accessory, Design, Hair, Outfit, Species, Style};
use std::f32::consts::{PI, TAU};

const HIP: f32 = 0.60;
const LEG: f32 = 0.27;
const SHOULDER: f32 = 0.47;
const ARM: f32 = 0.235;
const HEAD: f32 = 0.27;

/// Joints and face parts of a character on stage.
#[derive(Component)]
pub struct Rig {
    pub character: String,
    pub design: Design,
    pub style: Style,
    hips: Entity,
    torso: Entity,
    head: Entity,
    arms: [[Entity; 2]; 2],
    legs: [[Entity; 2]; 2],
    eyes: [Entity; 2],
    brows: [Entity; 2],
    mouth: Entity,
    smile: Entity,
    eye_size: Vec3,
}

const SIDES: [f32; 2] = [1.0, -1.0];

pub fn build(p: &mut Painter, id: &str, d: &Design, style: Style) -> Entity {
    let root = p.commands.spawn((Transform::default(), Visibility::default())).id();
    let robot = d.species == Species::Robot;
    let (skin, top, bottom, shoe) = (hex(&d.skin), hex(&d.top_color), hex(&d.bottom_color), hex(&d.shoe_color));
    let b = d.build;
    let sleeve = if robot { skin } else { top };

    let hips = p.node(root, [0.0, HIP, 0.0]);
    let torso = p.node(hips, [0.0, 0.0, 0.0]);
    match d.outfit {
        Outfit::Shirt => {
            p.turned(torso, bottom, [0.0; 3], &[(0.06, -0.10), (0.13 * b, -0.07), (0.158 * b, 0.0), (0.155 * b, 0.07)]);
            p.turned(torso, top, [0.0; 3], &[(0.15 * b, 0.035), (0.172 * b, 0.05), (0.168 * b, 0.16), (0.165 * b, 0.32), (0.145 * b, 0.43), (0.09, 0.50), (0.05, 0.52)]);
        }
        Outfit::Dress => {
            p.turned(torso, top, [0.0; 3], &[(0.27 * b, -0.27), (0.285 * b, -0.25), (0.21 * b, -0.05), (0.145 * b, 0.13), (0.158 * b, 0.32), (0.14 * b, 0.43), (0.09, 0.50), (0.05, 0.52)]);
            p.turned(torso, bottom, [0.0; 3], &[(0.155 * b, 0.10), (0.158 * b, 0.12), (0.155 * b, 0.155)]);
        }
        Outfit::Coat => {
            p.turned(torso, top, [0.0; 3], &[(0.21 * b, -0.31), (0.22 * b, -0.29), (0.185 * b, 0.05), (0.18 * b, 0.32), (0.16 * b, 0.43), (0.10, 0.50), (0.06, 0.53)]);
            for y in [0.02, 0.15, 0.28] {
                p.ball(torso, bottom, [0.0, y, 0.182 * b], [0.017, 0.017, 0.01]);
            }
        }
    }
    p.turned(torso, skin, [0.0, 0.50, 0.0], &[(0.055, -0.03), (0.05, 0.08)]);

    let mut arms = [[root; 2]; 2];
    let mut legs = [[root; 2]; 2];
    for (i, s) in SIDES.into_iter().enumerate() {
        let sh = p.node(torso, [s * 0.158 * b, SHOULDER - 0.04, 0.0]);
        p.turned(sh, sleeve, [0.0; 3], &[(0.03, -ARM - 0.02), (0.048, -ARM), (0.056, -ARM * 0.5), (0.062, 0.0), (0.035, 0.05)]);
        let el = p.node(sh, [0.0, -ARM, 0.0]);
        let long = d.outfit == Outfit::Coat;
        p.turned(el, if long { sleeve } else { skin }, [0.0; 3], &[(0.03, -ARM * 0.86), (0.038, -ARM * 0.8), (0.046, 0.0), (0.028, 0.035)]);
        p.ball(el, skin, [0.0, -ARM * 1.02, 0.0], [0.05, 0.062, 0.045]);
        p.ball(el, skin, [-s * 0.035, -ARM * 0.96, 0.028], [0.018, 0.032, 0.018]);
        arms[i] = [sh, el];

        let hip = p.node(hips, [s * 0.082 * b, -0.02, 0.0]);
        let leg_color = if d.outfit == Outfit::Dress { skin } else { bottom };
        let w = 0.4 + 0.6 * b;
        p.turned(hip, leg_color, [0.0; 3], &[(0.04 * w, -LEG - 0.03), (0.058 * w, -LEG), (0.072 * w, -LEG * 0.4), (0.075 * w, 0.0), (0.04 * w, 0.05)]);
        let knee = p.node(hip, [0.0, -LEG, 0.0]);
        p.turned(knee, leg_color, [0.0; 3], &[(0.045 * w, -LEG + 0.02), (0.05 * w, -LEG * 0.6), (0.058 * w, 0.0), (0.035 * w, 0.04)]);
        p.ball(knee, shoe, [0.0, -LEG - 0.005, 0.035], [0.062, 0.045, 0.105]);
        legs[i] = [hip, knee];
    }

    let head = p.node(torso, [0.0, 0.55, 0.0]);
    let r = HEAD * d.head;
    // Everything in the head hangs from its center.
    let c = p.node(head, [0.0, r * 0.88, 0.0]);
    let skull = Vec3::new(r * 0.96, r, r * 0.94);
    p.ball(c, skin, [0.0; 3], skull);
    let face = |yaw: f32, pitch: f32, out: f32| {
        let dir = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
        (dir * skull * out, Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch))
    };

    let ink = Color::srgb(0.07, 0.05, 0.08);
    let anime = style == Style::Anime;
    let eye_size = if anime { Vec3::new(0.20, 0.29, 0.05) * r } else { Vec3::new(0.12, 0.19, 0.05) * r };
    let sphere = p.shapes.sphere.clone();
    let mut eyes = [root; 2];
    let mut brows = [root; 2];
    for (i, s) in SIDES.into_iter().enumerate() {
        let (at, rot) = face(s * 0.40, -0.04, 0.985);
        let e = p.commands.spawn((Transform::from_translation(at).with_rotation(rot).with_scale(eye_size), Visibility::default(), ChildOf(c))).id();
        // Layers in the space of the eye: white, iris, pupil and highlight.
        let layer = |z: f32, x: f32, y: f32, w: f32, h: f32| Transform::from_xyz(x, y, z).with_scale(Vec3::new(w, h, 1.0));
        if robot {
            p.plain(e, &sphere, hex(&d.eye_color), layer(0.3, 0.0, 0.0, 1.0, 0.8), true);
        } else {
            if anime {
                p.part(e, &sphere, Color::WHITE, layer(0.0, 0.0, 0.0, 1.0, 1.0));
                p.plain(e, &sphere, hex(&d.eye_color), layer(0.3, 0.0, -0.04, 0.80, 0.86), true);
                p.plain(e, &sphere, ink, layer(0.6, 0.0, 0.02, 0.48, 0.56), true);
            } else {
                p.plain(e, &sphere, hex(&d.eye_color), layer(0.3, 0.0, 0.0, 1.0, 1.0), true);
            }
            p.plain(e, &sphere, Color::WHITE, layer(0.95, 0.30, 0.40, 0.30, 0.26), true);
        }
        eyes[i] = e;
        let (at, rot) = face(s * 0.40, 0.36, 1.01);
        let brow = if d.species == Species::Human { hex(&d.hair_color).darker(0.08) } else { ink };
        brows[i] = p.plain(c, &sphere, brow, Transform::from_translation(at).with_rotation(rot).with_scale(Vec3::new(0.17, 0.035, 0.035) * r), false);
    }
    let muzzle = d.species == Species::Cat;
    let (at, rot) = face(0.0, -0.44, if muzzle { 1.13 } else { 1.015 });
    let mouth = p.plain(c, &sphere, Color::srgb(0.35, 0.06, 0.10), Transform::from_translation(at).with_rotation(rot), true);
    let arc = p.shapes.arc.clone();
    let smile = p.plain(c, &arc, ink, Transform::from_translation(at).with_rotation(rot), true);

    match d.species {
        Species::Human => {
            let (at, _) = face(0.0, -0.17, 1.02);
            p.ball(c, skin.darker(0.04), at, Vec3::new(0.07, 0.06, 0.07) * r);
            for s in SIDES {
                p.ball(c, skin, [s * r * 0.95, -r * 0.08, -r * 0.02], Vec3::new(0.10, 0.17, 0.12) * r);
            }
            hair(p, c, d, r);
        }
        Species::Cat => {
            let light = skin.lighter(0.18);
            for s in SIDES {
                p.ball(c, light, Vec3::new(s * 0.14, -0.36, 0.86) * r, Vec3::new(0.21, 0.16, 0.18) * r);
                let ear = p.shapes.cone.clone();
                let t = Transform::from_translation(Vec3::new(s * 0.60, 0.86, 0.0) * r).with_rotation(Quat::from_rotation_z(-s * 0.42)).with_scale(Vec3::new(0.30, 0.34, 0.16) * r);
                let e = p.part(c, &ear, skin, t);
                p.plain(e, &ear, Color::srgb(0.95, 0.62, 0.62), Transform::from_xyz(0.0, -0.12, 0.35).with_scale(Vec3::splat(0.72)), false);
                for k in [-1.0f32, 0.0, 1.0] {
                    let t = Transform::from_translation(Vec3::new(s * 0.62, -0.33 + k * 0.07, 0.86) * r).with_rotation(Quat::from_rotation_y(s * 0.5) * Quat::from_rotation_z(s * k * 0.2)).with_scale(Vec3::new(0.30, 0.012, 0.012) * r);
                    p.plain(c, &sphere, ink, t, true);
                }
            }
            p.ball(c, Color::srgb(0.85, 0.40, 0.45), Vec3::new(0.0, -0.22, 1.0) * r, Vec3::new(0.08, 0.055, 0.05) * r);
            let mut at = Vec3::new(0.0, -0.02, -0.13 * b);
            for i in 0..9 {
                let k = i as f32 / 8.0;
                p.plain(hips, &sphere, skin, Transform::from_translation(at).with_scale(Vec3::splat(0.042 - k * 0.012)), false);
                at += Vec3::new((k * 5.0).sin() * 0.03, 0.01 + k * 0.045, -0.045 * (1.0 - k));
            }
        }
        Species::Robot => {
            p.turned(c, Color::srgb(0.35, 0.38, 0.45), [0.0, r * 0.95, 0.0], &[(r * 0.05, 0.0), (r * 0.05, r * 0.4)]);
            p.ball(c, hex(&d.accessory_color), [0.0, r * 1.42, 0.0], Vec3::splat(r * 0.13));
            for s in SIDES {
                let m = p.shapes.cylinder.clone();
                p.part(c, &m, Color::srgb(0.35, 0.38, 0.45), Transform::from_xyz(s * r * 0.98, 0.0, 0.0).with_rotation(Quat::from_rotation_z(PI / 2.0)).with_scale(Vec3::new(0.24, 0.09, 0.24) * r));
            }
        }
    }
    accessory(p, c, torso, d, r, &face);

    p.commands.entity(root).insert(Rig { character: id.into(), design: d.clone(), style, hips, torso, head, arms, legs, eyes, brows, mouth, smile, eye_size });
    root
}

fn hair(p: &mut Painter, c: Entity, d: &Design, r: f32) {
    let col = hex(&d.hair_color);
    let v = |x: f32, y: f32, z: f32| Vec3::new(x, y, z) * r;
    if d.hair == Hair::Bald {
        return;
    }
    // Cap that leaves the face free.
    p.ball(c, col, v(0.0, 0.17, -0.17), v(1.02, 0.98, 0.98));
    if d.hair != Hair::Spiky && d.hair != Hair::Curly {
        for (x, w, t) in [(-0.46, 0.44, 0.42), (0.10, 0.52, -0.22), (0.62, 0.32, -0.62f32)] {
            let e = p.ball(c, col, v(x, 0.66, 0.60), v(w, 0.22, 0.32));
            p.commands.entity(e).insert(Transform::from_translation(v(x, 0.66, 0.60)).with_rotation(Quat::from_rotation_z(t) * Quat::from_rotation_x(0.5)).with_scale(v(w, 0.22, 0.32)));
        }
    }
    match d.hair {
        Hair::Long => {
            p.ball(c, col, v(0.0, -0.48, -0.52), v(0.92, 1.15, 0.46));
            for s in SIDES {
                p.ball(c, col, v(s * 0.86, -0.42, -0.10), v(0.20, 0.82, 0.32));
            }
        }
        Hair::Bun => {
            p.ball(c, col, v(0.0, 1.18, -0.38), v(0.42, 0.38, 0.42));
        }
        Hair::Ponytail => {
            p.ball(c, hex(&d.accessory_color), v(0.0, 0.52, -1.12), v(0.17, 0.17, 0.12));
            p.ball(c, col, v(0.0, 0.18, -1.36), v(0.30, 0.52, 0.28));
            p.ball(c, col, v(0.0, -0.34, -1.40), v(0.20, 0.44, 0.20));
        }
        Hair::Spiky => {
            let cone = p.shapes.cone.clone();
            for i in 0..15 {
                let k = i as f32 / 14.0;
                let (a, up) = (i as f32 * 2.4, 1.25 - k * 1.15);
                let dir = Vec3::new(a.cos() * up.cos(), up.sin() + 0.12, a.sin() * up.cos() - 0.22).normalize();
                if dir.z > 0.55 && dir.y < 0.6 {
                    continue;
                }
                let t = Transform::from_translation(dir * r * 1.12 + v(0.0, 0.12, -0.1)).with_rotation(Quat::from_rotation_arc(Vec3::Y, dir)).with_scale(v(0.27, 0.34, 0.27));
                p.part(c, &cone, col, t);
            }
        }
        Hair::Curly => {
            for i in 0..34 {
                let k = (i as f32 + 0.5) / 34.0;
                let (y, a) = (1.0 - k * 1.45, i as f32 * 2.39996);
                let q = (1.0 - y * y).max(0.0).sqrt();
                let dir = Vec3::new(a.cos() * q, y, a.sin() * q);
                if dir.z > 0.42 && y < 0.62 {
                    continue;
                }
                p.ball(c, col, dir * r * 0.98 + v(0.0, 0.13, -0.08), Vec3::splat(r * 0.32));
            }
        }
        _ => {}
    }
}

fn accessory(p: &mut Painter, c: Entity, torso: Entity, d: &Design, r: f32, face: &dyn Fn(f32, f32, f32) -> (Vec3, Quat)) {
    let col = hex(&d.accessory_color);
    let v = |x: f32, y: f32, z: f32| Vec3::new(x, y, z) * r;
    match d.accessory {
        Accessory::None => {}
        Accessory::Glasses => {
            let ink = Color::srgb(0.12, 0.10, 0.14);
            let ring: Vec<Vec3> = (0..=24).map(|i| Vec3::from((Vec2::from_angle(i as f32 / 24.0 * TAU), 0.0))).collect();
            let m = p.meshes.add(crate::look::tube(&ring, 0.13));
            for s in SIDES {
                let (at, rot) = face(s * 0.40, -0.04, 1.10);
                p.plain(c, &m, ink, Transform::from_translation(at).with_rotation(rot).with_scale(Vec3::splat(r * 0.27)), true);
                p.block(c, ink, v(s * 0.86, 0.02, 0.36), v(0.02, 0.025, 0.42));
            }
            p.block(c, ink, v(0.0, 0.0, 1.07), v(0.11, 0.025, 0.025));
        }
        Accessory::Hat => {
            p.turned(c, col, v(0.0, 0.62, -0.10), &[(r * 1.5, 0.0), (r * 1.52, r * 0.05), (r * 0.98, r * 0.12), (r * 0.92, r * 0.62), (r * 0.78, r * 0.78), (r * 0.2, r * 0.80)]);
        }
        Accessory::Cap => {
            p.ball(c, col, v(0.0, 0.40, -0.10), v(1.07, 0.80, 1.05));
            p.ball(c, col, v(0.0, 0.50, 1.02), v(0.62, 0.07, 0.52));
        }
        Accessory::Bow => {
            for s in SIDES {
                p.ball(c, col, v(0.42 + s * 0.24, 1.02, 0.12), v(0.24, 0.18, 0.12));
            }
            p.ball(c, col, v(0.42, 1.02, 0.18), v(0.09, 0.09, 0.09));
        }
        Accessory::Scarf => {
            p.turned(torso, col, [0.0, 0.50, 0.0], &[(0.08, -0.06), (0.135, -0.03), (0.135, 0.03), (0.08, 0.06)]);
            p.block(torso, col, [0.07, 0.34, 0.165 * d.build], [0.038, 0.14, 0.014]);
        }
        Accessory::Beard => {
            let col = hex(&d.hair_color);
            p.ball(c, col, v(0.0, -0.74, 0.34), v(0.66, 0.46, 0.56));
            for s in SIDES {
                p.ball(c, col, v(s * 0.70, -0.42, 0.34), v(0.22, 0.42, 0.34));
            }
        }
    }
}

/// Moves a character to its state in the current frame.
pub fn pose(rig: &Rig, root: Entity, a: &ActorState, ts: &mut Query<&mut Transform>, vis: &mut Query<&mut Visibility>) {
    let p: &Pose = &a.pose;
    let size = rig.design.height * BODY / 1.7;
    let mut set = |e: Entity, f: &dyn Fn(&mut Transform)| {
        if let Ok(mut t) = ts.get_mut(e) {
            f(&mut t);
        }
    };
    let rot = |r: [f32; 3]| Quat::from_euler(EulerRot::YXZ, r[1], r[0], r[2]);
    let s = p.stretch.max(0.5);
    set(root, &|t| {
        t.translation = a.position.into();
        t.rotation = Quat::from_rotation_y(a.yaw);
        // Keeps the volume when it stretches or squashes.
        t.scale = Vec3::new(1.0 / s.sqrt(), s, 1.0 / s.sqrt()) * size;
    });
    set(rig.hips, &|t| t.translation.y = HIP + p.lift * BODY);
    set(rig.torso, &|t| t.rotation = rot(p.torso));
    set(rig.head, &|t| t.rotation = rot(p.head));
    for (i, side) in SIDES.into_iter().enumerate() {
        let [forward, out, elbow] = p.arms[i];
        set(rig.arms[i][0], &|t| t.rotation = Quat::from_rotation_x(forward) * Quat::from_rotation_z(side * out));
        // With the arm raised, the elbow bends sideways so that the gesture faces the camera.
        let w = ((out - 0.9) / 0.6).clamp(0.0, 1.0);
        set(rig.arms[i][1], &|t| t.rotation = Quat::from_rotation_z(-side * elbow * w) * Quat::from_rotation_x(elbow * (1.0 - w)));
        let [hip, knee] = p.legs[i];
        set(rig.legs[i][0], &|t| t.rotation = Quat::from_rotation_x(hip));
        set(rig.legs[i][1], &|t| t.rotation = Quat::from_rotation_x(knee));
        set(rig.eyes[i], &|t| t.scale = rig.eye_size * Vec3::new(1.0, p.eyes.max(0.08), 1.0));
        let r = HEAD * rig.design.head;
        set(rig.brows[i], &|t| {
            let pitch = 0.36 + p.brow.max(0.0) * 0.10 + p.brow.min(0.0) * 0.07;
            let yaw = side * 0.40;
            t.translation = Vec3::new(yaw.sin() * pitch.cos() * 0.96, pitch.sin(), yaw.cos() * pitch.cos() * 0.94) * r * 1.01;
            t.rotation = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch) * Quat::from_rotation_z(-side * p.brow * 0.38);
        });
    }
    let r = HEAD * rig.design.head;
    let open = p.mouth_open;
    set(rig.mouth, &|t| t.scale = Vec3::new(0.17 - open * 0.03 + p.smile.max(0.0) * 0.05, 0.02 + open * 0.17, 0.04) * r);
    // An unhappy mouth is the same arc turned upside down.
    set(rig.smile, &|t| {
        let base = Quat::from_rotation_x(0.44);
        t.rotation = if p.smile < 0.0 { base * Quat::from_rotation_z(PI) } else { base };
        t.scale = Vec3::new(0.21, 0.05 + p.smile.abs() * 0.19, 0.12) * r;
    });
    let mut show = |e: Entity, on: bool| {
        if let Ok(mut v) = vis.get_mut(e) {
            v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
        }
    };
    show(rig.mouth, open > 0.12);
    show(rig.smile, open <= 0.12);
    show(root, !a.hidden);
}
