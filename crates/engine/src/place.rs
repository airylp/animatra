//! Procedural sets and their light.

use crate::look::Painter;
use bevy::{asset::RenderAssetUsages, light::{CascadeShadowConfigBuilder, NotShadowCaster}, prelude::*};
use animatra_core::{DayTime, Place, Style, text::hash};
use std::f32::consts::PI;

fn c(r: u8, g: u8, b: u8) -> Color {
    Color::srgb_u8(r, g, b)
}

pub fn build(p: &mut Painter, skies: &mut Assets<StandardMaterial>, place: Place, time: DayTime, style: Style) -> Entity {
    let root = p.commands.spawn((Transform::default(), Visibility::default())).id();
    light(p, root, place, time, style);
    sky(p, skies, root, time);
    match place {
        Place::Park => park(p, root, time),
        Place::Street => street(p, root, time),
        Place::Room => room(p, root, time),
        Place::Stage => stage(p, root),
    }
    root
}

fn light(p: &mut Painter, root: Entity, place: Place, time: DayTime, style: Style) {
    let inside = matches!(place, Place::Room | Place::Stage);
    let (color, power, dir) = match (inside, time) {
        (true, _) => (c(255, 240, 220), 4600.0, Vec3::new(-0.38, -0.85, -1.0)),
        (_, DayTime::Day) => (c(255, 250, 238), 5200.0, Vec3::new(-0.45, -0.85, -0.95)),
        (_, DayTime::Sunset) => (c(255, 176, 112), 5200.0, Vec3::new(-0.85, -0.55, -0.85)),
        (_, DayTime::Night) => (c(140, 165, 255), 2600.0, Vec3::new(0.45, -0.9, -0.85)),
    };
    p.commands.spawn((
        DirectionalLight { color, illuminance: power, shadow_maps_enabled: true, ..default() },
        CascadeShadowConfigBuilder { num_cascades: 3, first_cascade_far_bound: 5.0, maximum_distance: 32.0, ..default() }.build(),
        Transform::default().looking_to(dir, Vec3::Y),
        ChildOf(root),
    ));
    let (color, brightness) = match (inside, time) {
        (_, DayTime::Night) => (c(130, 150, 235), 60.0),
        (_, DayTime::Sunset) => (c(255, 200, 190), 90.0),
        _ => (c(235, 240, 255), 110.0),
    };
    let soft = if style == Style::StopMotion { 1.6 } else { 1.0 };
    p.commands.insert_resource(GlobalAmbientLight { color, brightness: brightness * soft, ..default() });
}

/// Dome with a vertical gradient.
fn sky(p: &mut Painter, skies: &mut Assets<StandardMaterial>, root: Entity, time: DayTime) {
    let (low, high) = match time {
        DayTime::Day => (c(214, 240, 250), c(88, 170, 232)),
        DayTime::Sunset => (c(255, 196, 130), c(150, 96, 168)),
        DayTime::Night => (c(52, 66, 122), c(14, 18, 48)),
    };
    let mut mesh = Sphere::new(1.0).mesh().uv(32, 24).with_removed_attribute(Mesh::ATTRIBUTE_UV_0);
    let colors: Vec<[f32; 4]> = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .and_then(|a| a.as_float3())
        .unwrap_or_default()
        .iter()
        .map(|q| {
            let k = (q[1] * 1.7 + 0.05).clamp(0.0, 1.0);
            low.to_linear().mix(&high.to_linear(), k).to_f32_array()
        })
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.asset_usage = RenderAssetUsages::RENDER_WORLD;
    let m = p.meshes.add(mesh);
    let mat = skies.add(StandardMaterial { unlit: true, cull_mode: None, fog_enabled: false, ..default() });
    p.commands.spawn((Mesh3d(m), MeshMaterial3d(mat), Transform::from_scale(Vec3::splat(70.0)), NotShadowCaster, ChildOf(root)));
    let sphere = p.shapes.sphere.clone();
    if time == DayTime::Night {
        for i in 0..70 {
            let h = hash(&format!("star{i}"));
            let (a, e) = ((h & 1023) as f32 / 1023.0 * PI * 1.4 - PI * 0.7, 0.15 + (h >> 10 & 1023) as f32 / 1023.0);
            let at = Vec3::new(a.sin() * e.cos(), e.sin(), -a.cos() * e.cos()) * 60.0;
            p.plain(root, &sphere, Color::WHITE, Transform::from_translation(at).with_scale(Vec3::splat(0.09 + (h >> 20 & 7) as f32 * 0.02)), true);
        }
        p.plain(root, &sphere, c(255, 250, 220), Transform::from_xyz(-16.0, 21.0, -48.0).with_scale(Vec3::splat(3.0)), true);
    } else {
        let tint = if time == DayTime::Day { Color::WHITE } else { c(255, 214, 190) };
        for (x, y, s) in [(-20.0, 17.0, 1.0), (4.0, 21.0, 1.3), (25.0, 15.0, 0.9f32)] {
            for (dx, dy, r) in [(-2.4, 0.0, 1.3), (-0.8, 0.7, 1.9), (1.2, 0.4, 1.6), (2.8, 0.0, 1.1)] {
                p.plain(root, &sphere, tint, Transform::from_xyz(x + dx * s, y + dy * s, -46.0).with_scale(Vec3::new(r * 1.2, r * 0.8, r) * s), true);
            }
        }
    }
}

fn ground(p: &mut Painter, root: Entity, color: Color, at: Vec3, half: Vec3) {
    let cube = p.shapes.cube.clone();
    p.plain(root, &cube, color, Transform::from_translation(at).with_scale(half), false);
}

fn tree(p: &mut Painter, root: Entity, x: f32, z: f32, s: f32, green: Color) {
    let t = p.node(root, [x, 0.0, z]);
    p.turned(t, c(122, 82, 56), [0.0; 3], &[(0.28 * s, 0.0), (0.17 * s, 0.35 * s), (0.13 * s, 1.7 * s)]);
    for (dx, y, dz, r) in [(0.0, 2.7, 0.0, 1.05), (-0.75, 2.15, 0.15, 0.72), (0.75, 2.2, 0.1, 0.75), (0.1, 3.4, -0.1, 0.72)] {
        p.ball(t, green, Vec3::new(dx, y, dz) * s, Vec3::splat(r * s));
    }
}

fn park(p: &mut Painter, root: Entity, time: DayTime) {
    let (grass, path) = match time {
        DayTime::Night => (c(74, 128, 92), c(160, 148, 130)),
        DayTime::Sunset => (c(148, 172, 84), c(226, 190, 142)),
        DayTime::Day => (c(126, 200, 92), c(236, 212, 162)),
    };
    ground(p, root, grass, Vec3::new(0.0, -0.5, 0.0), Vec3::new(60.0, 0.5, 60.0));
    ground(p, root, path, Vec3::new(0.0, -0.49, 0.3), Vec3::new(60.0, 0.5, 1.5));
    for (x, z, w, h) in [(-19.0, -38.0, 18.0, 6.0), (10.0, -42.0, 22.0, 8.0), (34.0, -36.0, 15.0, 5.0)] {
        p.ball(root, grass.darker(0.05), [x, -1.0, z], [w, h, 8.0]);
    }
    let green = c(84, 166, 84);
    for (i, (x, z, s)) in [(-6.4, -5.5, 1.15), (-2.7, -9.0, 1.3), (3.6, -7.2, 1.1), (7.6, -5.2, 1.25), (12.0, -9.5, 1.5), (-12.0, -8.5, 1.45), (0.8, -14.0, 1.4), (-8.0, -15.0, 1.6), (7.5, -15.0, 1.5)].into_iter().enumerate() {
        tree(p, root, x, z, s, if i % 3 == 1 { c(122, 190, 92) } else { green });
    }
    for (x, z, s) in [(-4.3, -3.6, 0.55), (-3.6, -3.9, 0.42), (5.2, -3.8, 0.6), (9.2, -3.4, 0.5), (-9.4, -3.8, 0.6)] {
        p.ball(root, green.darker(0.04), [x, s * 0.45, z], [s * 1.3, s, s]);
    }
    // Bench.
    let wood = c(178, 112, 66);
    let b = p.node(root, [1.3, 0.0, -2.9]);
    for (y, z, h) in [(0.45, 0.0, [0.95, 0.035, 0.09]), (0.45, 0.2, [0.95, 0.035, 0.09]), (0.72, -0.17, [0.95, 0.075, 0.03]), (0.93, -0.2, [0.95, 0.075, 0.03])] {
        p.block(b, wood, [0.0, y, z], h);
    }
    for x in [-0.8, 0.8] {
        p.block(b, c(70, 74, 86), [x, 0.22, 0.1], [0.04, 0.22, 0.16]);
        p.block(b, c(70, 74, 86), [x, 0.68, -0.21], [0.035, 0.32, 0.03]);
    }
    let sphere = p.shapes.sphere.clone();
    for i in 0..60 {
        let h = hash(&format!("flower{i}"));
        let x = (h & 1023) as f32 / 1023.0 * 22.0 - 11.0;
        let z = -1.7 - (h >> 10 & 1023) as f32 / 1023.0 * 5.0;
        let col = [c(255, 255, 255), c(255, 214, 80), c(240, 130, 160)][(h >> 20) as usize % 3];
        p.plain(root, &sphere, col, Transform::from_xyz(x, 0.07, z).with_scale(Vec3::new(0.055, 0.045, 0.055)), false);
    }
}

fn street(p: &mut Painter, root: Entity, time: DayTime) {
    ground(p, root, c(98, 100, 112), Vec3::new(0.0, -0.62, 0.0), Vec3::new(60.0, 0.5, 60.0));
    ground(p, root, c(196, 190, 184), Vec3::new(0.0, -0.5, -0.9), Vec3::new(60.0, 0.5, 2.6));
    for i in -8..=8 {
        ground(p, root, c(240, 236, 220), Vec3::new(i as f32 * 3.0, -0.615, 4.4), Vec3::new(0.8, 0.5, 0.07));
    }
    let walls = [c(232, 128, 96), c(240, 196, 110), c(122, 176, 190), c(204, 142, 172), c(150, 188, 138)];
    let lit = time != DayTime::Day;
    for (i, x) in [-14.4, -9.0, -3.2, 2.6, 8.2, 13.8].into_iter().enumerate() {
        let h = hash(&format!("house{i}"));
        let (w, tall) = (2.65, 3.2 + (h % 4) as f32 * 0.85);
        let b = p.node(root, [x, 0.0, -5.6]);
        p.block(b, walls[(h >> 4) as usize % 5], [0.0, tall, 0.0], [w, tall, 2.0]);
        p.block(b, c(110, 78, 78), [0.0, tall * 2.0 + 0.1, 0.0], [w + 0.12, 0.13, 2.12]);
        p.block(b, c(104, 70, 60), [-1.35, 1.05, 2.0], [0.48, 1.05, 0.06]);
        let floors = (tall * 2.0 / 2.3) as i32;
        for f in 0..floors {
            for (k, wx) in [-1.35f32, 0.35, 1.65].into_iter().enumerate() {
                if f == 0 && k == 0 {
                    continue;
                }
                let at = Vec3::new(wx, 1.45 + f as f32 * 2.2, 2.0);
                p.block(b, c(250, 246, 236), at, [0.50, 0.62, 0.05]);
                let on = lit && (h >> (f * 3 + k as i32)) & 1 == 0;
                let cube = p.shapes.cube.clone();
                p.plain(b, &cube, if on { c(255, 222, 130) } else { c(96, 134, 164) }, Transform::from_translation(at + Vec3::Z * 0.03).with_scale(Vec3::new(0.41, 0.53, 0.04)), on);
            }
        }
    }
    for x in [-6.0, 5.2] {
        let l = p.node(root, [x, 0.0, -2.8]);
        p.turned(l, c(62, 66, 82), [0.0; 3], &[(0.16, 0.0), (0.09, 0.25), (0.055, 0.4), (0.05, 3.1)]);
        let sphere = p.shapes.sphere.clone();
        p.plain(l, &sphere, if lit { c(255, 236, 170) } else { c(240, 240, 236) }, Transform::from_xyz(0.0, 3.3, 0.0).with_scale(Vec3::splat(0.24)), lit);
        if time == DayTime::Night {
            p.commands.spawn((PointLight { color: c(255, 210, 140), intensity: 260_000.0, range: 12.0, shadow_maps_enabled: false, ..default() }, Transform::from_xyz(x, 3.2, -2.4), ChildOf(root)));
        }
    }
}

fn room(p: &mut Painter, root: Entity, time: DayTime) {
    ground(p, root, c(206, 154, 104), Vec3::new(0.0, -0.5, 0.0), Vec3::new(9.0, 0.5, 9.0));
    for i in -9..=9 {
        ground(p, root, c(188, 136, 90), Vec3::new(i as f32 * 0.9, -0.498, 0.0), Vec3::new(0.012, 0.5, 9.0));
    }
    let wall = c(244, 222, 190);
    p.block(root, wall, [0.0, 2.5, -4.0], [9.0, 2.6, 0.12]);
    for s in [-1.0, 1.0] {
        p.block(root, wall.darker(0.03), [s * 6.2, 2.5, 0.0], [0.12, 2.6, 4.2]);
    }
    p.block(root, c(255, 250, 240), [0.0, 0.12, -3.86], [6.1, 0.14, 0.05]);
    // Window with the sky behind it.
    let view = match time {
        DayTime::Day => c(150, 212, 244),
        DayTime::Sunset => c(255, 178, 122),
        DayTime::Night => c(38, 48, 98),
    };
    let cube = p.shapes.cube.clone();
    p.block(root, Color::WHITE, [-2.6, 2.2, -3.88], [1.0, 0.95, 0.06]);
    p.plain(root, &cube, view, Transform::from_xyz(-2.6, 2.2, -3.84).with_scale(Vec3::new(0.88, 0.83, 0.05)), true);
    p.block(root, Color::WHITE, [-2.6, 2.2, -3.80], [0.03, 0.83, 0.04]);
    p.block(root, Color::WHITE, [-2.6, 2.2, -3.80], [0.88, 0.03, 0.04]);
    for s in [-1.0, 1.0] {
        p.block(root, c(214, 92, 84), [-2.6 + s * 1.15, 2.05, -3.72], [0.26, 1.25, 0.07]);
    }
    // Sofa, table, lamp, shelf and rug.
    let sofa = c(92, 142, 160);
    let f = p.node(root, [2.2, 0.0, -2.9]);
    p.block(f, sofa, [0.0, 0.32, 0.0], [1.25, 0.24, 0.5]);
    p.block(f, sofa, [0.0, 0.78, -0.40], [1.25, 0.42, 0.18]);
    for s in [-1.0, 1.0] {
        p.block(f, sofa.darker(0.04), [s * 1.32, 0.48, 0.02], [0.18, 0.36, 0.52]);
    }
    let wood = c(150, 96, 62);
    let t = p.node(root, [-2.6, 0.0, -2.8]);
    p.turned(t, wood, [0.0; 3], &[(0.3, 0.0), (0.07, 0.08), (0.06, 0.68), (0.62, 0.70), (0.62, 0.77)]);
    p.turned(t, c(90, 158, 120), [0.15, 0.77, 0.0], &[(0.07, 0.0), (0.12, 0.1), (0.06, 0.22), (0.08, 0.27)]);
    for (x, y, z) in [(0.06, 1.18, 0.0), (0.24, 1.24, 0.05), (0.15, 1.32, -0.06)] {
        p.ball(t, c(240, 130, 150), [x, y, z], [0.085, 0.085, 0.085]);
    }
    let l = p.node(root, [4.4, 0.0, -2.9]);
    p.turned(l, c(70, 66, 78), [0.0; 3], &[(0.24, 0.0), (0.22, 0.04), (0.03, 0.07), (0.025, 1.6)]);
    p.turned(l, c(255, 226, 150), [0.0, 1.55, 0.0], &[(0.36, 0.0), (0.22, 0.42)]);
    p.block(root, wood, [2.2, 2.35, -3.72], [1.1, 0.04, 0.16]);
    for i in 0..9 {
        let h = hash(&format!("book{i}"));
        let tall = 0.17 + (h % 5) as f32 * 0.018;
        let col = [c(208, 86, 76), c(74, 118, 168), c(232, 184, 82), c(98, 150, 108)][(h >> 8) as usize % 4];
        p.block(root, col, [1.35 + i as f32 * 0.135, 2.39 + tall, -3.72], [0.05, tall, 0.12]);
    }
    let cyl = p.shapes.cylinder.clone();
    p.plain(root, &cyl, c(196, 88, 84), Transform::from_xyz(0.0, 0.008, 0.1).with_scale(Vec3::new(2.3, 0.008, 1.5)), false);
    p.plain(root, &cyl, c(244, 206, 150), Transform::from_xyz(0.0, 0.012, 0.1).with_scale(Vec3::new(1.95, 0.008, 1.22)), false);
}

fn stage(p: &mut Painter, root: Entity) {
    ground(p, root, c(60, 38, 48), Vec3::new(0.0, -0.9, 0.0), Vec3::new(30.0, 0.5, 30.0));
    ground(p, root, c(178, 116, 72), Vec3::new(0.0, -0.5, -0.6), Vec3::new(7.5, 0.5, 3.6));
    for i in -8..=8 {
        ground(p, root, c(156, 98, 60), Vec3::new(i as f32 * 0.88, -0.498, -0.6), Vec3::new(0.012, 0.5, 3.6));
    }
    let red = c(182, 40, 54);
    let cyl = p.shapes.cylinder.clone();
    for i in 0..34 {
        let x = i as f32 * 0.46 - 7.6;
        p.plain(root, &cyl, if i % 2 == 0 { red } else { red.darker(0.05) }, Transform::from_xyz(x, 3.0, -4.0).with_scale(Vec3::new(0.27, 3.1, 0.2)), false);
    }
    for s in [-1.0, 1.0] {
        for i in 0..5 {
            p.part(root, &cyl, red, Transform::from_xyz(s * (5.6 + i as f32 * 0.42), 3.0, 0.6).with_scale(Vec3::new(0.26, 3.1, 0.26)));
        }
    }
    p.block(root, c(226, 176, 74), [0.0, 5.7, 0.8], [8.0, 0.55, 0.2]);
    for i in -3..=3 {
        let sphere = p.shapes.sphere.clone();
        p.plain(root, &sphere, c(255, 236, 170), Transform::from_xyz(i as f32 * 1.7, 5.55, 1.04).with_scale(Vec3::splat(0.13)), true);
    }
}
