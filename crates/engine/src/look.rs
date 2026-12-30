//! Materials: cel shading and outlines, with the settings of each visual style.

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    light::NotShadowCaster,
    material::OpaqueRendererMethod,
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{ExtendedMaterial, MaterialExtension, MaterialPipeline, MaterialPipelineKey},
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::{AsBindGroup, Face, RenderPipelineDescriptor, SpecializedMeshPipelineError},
    shader::ShaderRef,
};
use animatra_core::Style;
use std::f32::consts::TAU;

pub type ToonMaterial = ExtendedMaterial<StandardMaterial, Toon>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct Toon {
    #[uniform(100)]
    shadow: Vec4,
    #[uniform(100)]
    look: Vec4,
}

impl MaterialExtension for Toon {
    fn fragment_shader() -> ShaderRef {
        "embedded://animatra_engine/toon.wesl".into()
    }
}

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct Outline {
    #[uniform(0)]
    color: Vec4,
    #[uniform(0)]
    size: Vec4,
}

impl Material for Outline {
    fn vertex_shader() -> ShaderRef {
        "embedded://animatra_engine/outline.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://animatra_engine/outline.wesl".into()
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(_: &MaterialPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = Some(Face::Front);
        Ok(())
    }
}

pub struct LookPlugin;

impl Plugin for LookPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "toon.wesl");
        embedded_asset!(app, "outline.wesl");
        app.add_plugins((MaterialPlugin::<ToonMaterial>::default(), MaterialPlugin::<Outline>::default())).init_resource::<Shapes>();
    }
}

struct Settings {
    shadow: [f32; 3],
    look: [f32; 4],
    outline: f32,
    outline_color: [f32; 3],
}

fn settings(style: Style) -> Settings {
    match style {
        Style::Cartoon => Settings { shadow: [0.56, 0.52, 0.70], look: [2.0, 0.02, 0.0, 0.0], outline: 0.0030, outline_color: [0.02, 0.015, 0.03] },
        Style::Anime => Settings { shadow: [0.62, 0.55, 0.80], look: [3.0, 0.012, 0.35, 0.0], outline: 0.0017, outline_color: [0.05, 0.02, 0.05] },
        Style::StopMotion => Settings { shadow: [0.30, 0.25, 0.28], look: [0.0, 0.0, 0.05, 0.16], outline: 0.0, outline_color: [0.0; 3] },
    }
}

/// Reusable meshes, all of them with radius or half size 1 so they are sized by their transform.
#[derive(Resource)]
pub struct Shapes {
    pub sphere: Handle<Mesh>,
    /// The same sphere for small things.
    pub bead: Handle<Mesh>,
    pub cube: Handle<Mesh>,
    pub cylinder: Handle<Mesh>,
    pub cone: Handle<Mesh>,
    /// Smile: an arc in the XY plane.
    pub arc: Handle<Mesh>,
}

impl FromWorld for Shapes {
    fn from_world(world: &mut World) -> Self {
        let mut m = world.resource_mut::<Assets<Mesh>>();
        let arc: Vec<Vec3> = (0..=14)
            .map(|i| {
                let x = i as f32 / 7.0 - 1.0;
                Vec3::new(x, x * x * 0.55 - 0.3, 0.0)
            })
            .collect();
        Self {
            sphere: m.add(Sphere::new(1.0).mesh().uv(40, 24)),
            bead: m.add(Sphere::new(1.0).mesh().uv(14, 9)),
            cube: m.add(rounded_cube(0.03)),
            cylinder: m.add(lathe(&[(1.0, -1.0), (1.0, 1.0)], true)),
            cone: m.add(lathe(&[(1.0, -1.0), (0.5, 0.0), (0.02, 1.0)], true)),
            arc: m.add(tube(&arc, 0.13)),
        }
    }
}

/// Cube of half size 1 with rounded edges: outlines need smooth normals.
fn rounded_cube(r: f32) -> Mesh {
    const N: usize = 6;
    let (mut pos, mut nor, mut idx) = (vec![], vec![], vec![]);
    // Samples concentrated at the edges.
    let s = [-1.0, -1.0 + r * 0.5, -1.0 + r, 1.0 - r, 1.0 - r * 0.5, 1.0f32];
    for axis in 0..3 {
        for sign in [-1.0, 1.0f32] {
            let base = pos.len() as u32;
            for &a in &s {
                for &b in &s {
                    let mut p = [0.0; 3];
                    p[axis] = sign;
                    p[(axis + 1) % 3] = a * sign;
                    p[(axis + 2) % 3] = b;
                    let p = Vec3::from(p);
                    let core = p.clamp(Vec3::splat(-1.0 + r), Vec3::splat(1.0 - r));
                    let n = (p - core).normalize();
                    pos.push((core + n * r).to_array());
                    nor.push(n.to_array());
                }
            }
            for i in 0..N as u32 - 1 {
                for j in 0..N as u32 - 1 {
                    let q = base + i * N as u32 + j;
                    let n = N as u32;
                    idx.extend([q, q + n, q + n + 1, q, q + n + 1, q + 1]);
                }
            }
        }
    }
    build(pos, nor, idx)
}

fn build(pos: Vec<[f32; 3]>, nor: Vec<[f32; 3]>, idx: Vec<u32>) -> Mesh {
    let uv = vec![[0.0f32, 0.0]; pos.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}

/// Surface of revolution from (radius, height) points, bottom to top.
pub fn lathe(profile: &[(f32, f32)], caps: bool) -> Mesh {
    const SEG: usize = 32;
    let (mut pos, mut nor, mut idx) = (vec![], vec![], vec![]);
    let n = profile.len();
    for (i, &(r, y)) in profile.iter().enumerate() {
        let (a, b) = (profile[i.saturating_sub(1)], profile[(i + 1).min(n - 1)]);
        let slope = Vec2::new(b.1 - a.1, a.0 - b.0).normalize_or(Vec2::X);
        for s in 0..=SEG {
            let (sin, cos) = (s as f32 / SEG as f32 * TAU).sin_cos();
            pos.push([r * cos, y, r * sin]);
            nor.push([slope.x * cos, slope.y, slope.x * sin]);
        }
    }
    let row = SEG as u32 + 1;
    for i in 0..n as u32 - 1 {
        for s in 0..SEG as u32 {
            let q = i * row + s;
            idx.extend([q, q + row, q + row + 1, q, q + row + 1, q + 1]);
        }
    }
    if caps {
        for (k, up) in [(0, -1.0f32), (n - 1, 1.0)] {
            let (r, y) = profile[k];
            let c = pos.len() as u32;
            pos.push([0.0, y, 0.0]);
            nor.push([0.0, up, 0.0]);
            for s in 0..=SEG {
                let (sin, cos) = (s as f32 / SEG as f32 * TAU).sin_cos();
                pos.push([r * cos, y, r * sin]);
                nor.push([0.0, up, 0.0]);
            }
            for s in 1..=SEG as u32 {
                idx.extend(if up > 0.0 { [c, c + s + 1, c + s] } else { [c, c + s, c + s + 1] });
            }
        }
    }
    build(pos, nor, idx)
}

/// Round tube along a line that lies in the XY plane.
pub fn tube(points: &[Vec3], radius: f32) -> Mesh {
    const SEG: usize = 8;
    let (mut pos, mut nor, mut idx) = (vec![], vec![], vec![]);
    let n = points.len();
    for (i, p) in points.iter().enumerate() {
        let dir = (points[(i + 1).min(n - 1)] - points[i.saturating_sub(1)]).normalize();
        let side = dir.cross(Vec3::Z).normalize();
        // Rounded ends.
        let r = if i == 0 || i == n - 1 { radius * 0.4 } else { radius };
        for s in 0..=SEG {
            let (sin, cos) = (s as f32 / SEG as f32 * TAU).sin_cos();
            let o = side * cos + Vec3::Z * sin;
            pos.push((*p + o * r).to_array());
            nor.push(o.to_array());
        }
    }
    let row = SEG as u32 + 1;
    for i in 0..n as u32 - 1 {
        for s in 0..SEG as u32 {
            let q = i * row + s;
            idx.extend([q, q + 1, q + row + 1, q, q + row + 1, q + row]);
        }
    }
    build(pos, nor, idx)
}

/// sRGB color from a `#rrggbb` text.
pub fn hex(s: &str) -> Color {
    let [r, g, b] = animatra_core::model::parse_color(s).unwrap_or([1.0, 0.0, 1.0]);
    Color::srgb(r, g, b)
}

/// Spawns parts sharing one material per color.
pub struct Painter<'a, 'w, 's> {
    pub commands: &'a mut Commands<'w, 's>,
    pub meshes: &'a mut Assets<Mesh>,
    pub toons: &'a mut Assets<ToonMaterial>,
    pub outlines: &'a mut Assets<Outline>,
    pub shapes: &'a Shapes,
    style: Style,
    cache: HashMap<([u8; 4], bool), Handle<ToonMaterial>>,
    line: Option<Handle<Outline>>,
}

impl<'a, 'w, 's> Painter<'a, 'w, 's> {
    pub fn new(commands: &'a mut Commands<'w, 's>, meshes: &'a mut Assets<Mesh>, toons: &'a mut Assets<ToonMaterial>, outlines: &'a mut Assets<Outline>, shapes: &'a Shapes, style: Style) -> Self {
        let s = settings(style);
        let [r, g, b] = s.outline_color;
        let line = (s.outline > 0.0).then(|| outlines.add(Outline { color: Vec4::new(r, g, b, 1.0), size: Vec4::new(s.outline, 0.0, 0.0, 0.0) }));
        Self { commands, meshes, toons, outlines, shapes, style, cache: HashMap::default(), line }
    }

    fn paint(&mut self, color: Color, glow: bool) -> Handle<ToonMaterial> {
        let key = (color.to_srgba().to_u8_array(), glow);
        let s = settings(self.style);
        let toons = &mut self.toons;
        self.cache
            .entry(key)
            .or_insert_with(|| {
                toons.add(ExtendedMaterial {
                    base: StandardMaterial {
                        base_color: color,
                        perceptual_roughness: 1.0,
                        reflectance: 0.0,
                        opaque_render_method: OpaqueRendererMethod::Forward,
                        ..default()
                    },
                    extension: Toon {
                        // Things that glow keep their color in the shadows.
                        shadow: if glow { Vec4::ONE } else { Vec4::new(s.shadow[0], s.shadow[1], s.shadow[2], 1.0) },
                        look: s.look.into(),
                    },
                })
            })
            .clone()
    }

    /// Small spheres do not need so many triangles.
    fn detail(&self, mesh: &Handle<Mesh>, t: &Transform) -> Handle<Mesh> {
        if *mesh == self.shapes.sphere && t.scale.max_element() < 0.075 { self.shapes.bead.clone() } else { mesh.clone() }
    }

    /// A part with outline.
    pub fn part(&mut self, parent: Entity, mesh: &Handle<Mesh>, color: Color, t: Transform) -> Entity {
        let mesh = &self.detail(mesh, &t);
        let e = self.plain(parent, mesh, color, t, false);
        if let Some(line) = &self.line {
            self.commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(line.clone()), Transform::IDENTITY, NotShadowCaster, ChildOf(e)));
        }
        e
    }

    /// A part without outline, optionally glowing.
    pub fn plain(&mut self, parent: Entity, mesh: &Handle<Mesh>, color: Color, t: Transform, glow: bool) -> Entity {
        let mesh = &self.detail(mesh, &t);
        let m = self.paint(color, glow);
        self.commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(m), t, ChildOf(parent))).id()
    }

    pub fn ball(&mut self, parent: Entity, color: Color, at: impl Into<Vec3>, size: impl Into<Vec3>) -> Entity {
        let m = self.shapes.sphere.clone();
        self.part(parent, &m, color, Transform::from_translation(at.into()).with_scale(size.into()))
    }

    /// Box from its center and its half sizes.
    pub fn block(&mut self, parent: Entity, color: Color, at: impl Into<Vec3>, half: impl Into<Vec3>) -> Entity {
        let m = self.shapes.cube.clone();
        self.part(parent, &m, color, Transform::from_translation(at.into()).with_scale(half.into()))
    }

    pub fn turned(&mut self, parent: Entity, color: Color, at: impl Into<Vec3>, profile: &[(f32, f32)]) -> Entity {
        let m = self.meshes.add(lathe(profile, true));
        self.part(parent, &m, color, Transform::from_translation(at.into()))
    }

    pub fn node(&mut self, parent: Entity, at: impl Into<Vec3>) -> Entity {
        self.commands.spawn((Transform::from_translation(at.into()), Visibility::default(), ChildOf(parent))).id()
    }
}
