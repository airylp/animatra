//! Rendering of Animatra films, today on top of Bevy.
//!
//! Give it a [`Frame`](animatra_core::Frame) through [`Scenario`] and it draws it. Nothing here
//! decides what happens in the film, so parts can be replaced by our own renderer little by little.

mod actor;
pub mod look;
pub mod offline;
mod place;

use bevy::prelude::*;
use look::{LookPlugin, Outline, Painter, Shapes, ToonMaterial};
use animatra_core::eval::CameraState;
use animatra_core::{Character, DayTime, Frame, Place, Style};

/// What must be on screen now.
#[derive(Resource, Default)]
pub struct Scenario {
    pub frame: Option<Frame>,
    pub characters: Vec<Character>,
    /// Updates since something was built from scratch; the new meshes need a few to be ready.
    pub settled: u32,
}

/// A camera of the film. `apply` places it.
#[derive(Component, Default)]
pub struct FilmCamera;

#[derive(Resource, Default)]
struct Built(Option<(Entity, Place, DayTime, Style)>);

pub struct EnginePlugin;

/// Applies the scenario. Change it before this set runs.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ApplyScenario;

impl Plugin for EnginePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(LookPlugin)
            .insert_resource(ClearColor(Color::srgb(0.05, 0.05, 0.07)))
            .insert_resource(bevy::light::DirectionalLightShadowMap { size: 4096 })
            .init_resource::<Scenario>()
            .init_resource::<Built>()
            .add_systems(Startup, lighten)
            .add_systems(PostUpdate, (build, move_actors).chain().in_set(ApplyScenario).before(TransformSystems::Propagate));
    }
}

/// Without a graphics card everything is drawn by the processor: smaller shadows keep it usable.
fn lighten(gpu: Option<Res<bevy::render::renderer::RenderAdapterInfo>>, mut shadows: ResMut<bevy::light::DirectionalLightShadowMap>) {
    if gpu.is_some_and(|g| format!("{:?}", g.device_type) == "Cpu") {
        shadows.size = 1024;
    }
}

#[allow(clippy::too_many_arguments)]
fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut toons: ResMut<Assets<ToonMaterial>>,
    mut outlines: ResMut<Assets<Outline>>,
    mut plain: ResMut<Assets<StandardMaterial>>,
    shapes: Res<Shapes>,
    mut scenario: ResMut<Scenario>,
    mut built: ResMut<Built>,
    rigs: Query<(Entity, &actor::Rig)>,
) {
    let Some(frame) = scenario.frame.clone() else {
        if let Some((e, ..)) = built.0.take() {
            commands.entity(e).despawn();
        }
        rigs.iter().for_each(|(e, _)| commands.entity(e).despawn());
        return;
    };
    let mut fresh = false;
    let mut painter = Painter::new(&mut commands, &mut meshes, &mut toons, &mut outlines, &shapes, frame.style);
    let want = (frame.place, frame.time, frame.style);
    if built.0.is_none_or(|(_, p, t, s)| (p, t, s) != want) {
        if let Some((e, ..)) = built.0 {
            painter.commands.entity(e).despawn();
        }
        built.0 = Some((place::build(&mut painter, &mut plain, want.0, want.1, want.2), want.0, want.1, want.2));
        fresh = true;
    }
    let mut present: Vec<&str> = Vec::new();
    for (e, rig) in &rigs {
        let ok = rig.style == frame.style
            && frame.actors.iter().any(|a| a.character == rig.character)
            && scenario.characters.iter().any(|c| c.id == rig.character && c.design == rig.design);
        if ok {
            present.push(&rig.character);
        } else {
            painter.commands.entity(e).despawn();
        }
    }
    for a in &frame.actors {
        if !present.contains(&a.character.as_str())
            && let Some(c) = scenario.characters.iter().find(|c| c.id == a.character)
        {
            actor::build(&mut painter, &c.id, &c.design, frame.style);
            fresh = true;
        }
    }
    scenario.settled = if fresh { 0 } else { scenario.settled.saturating_add(1) };
}

fn move_actors(scenario: Res<Scenario>, rigs: Query<(Entity, &actor::Rig)>, mut ts: Query<&mut Transform>, mut vis: Query<&mut Visibility>) {
    let Some(frame) = &scenario.frame else { return };
    for (e, rig) in &rigs {
        if let Some(a) = frame.actors.iter().find(|a| a.character == rig.character) {
            actor::pose(rig, e, a, &mut ts, &mut vis);
        }
    }
}

/// Transform and lens for a film camera.
pub fn lens(c: &CameraState) -> (Transform, Projection) {
    let (eye, target) = (Vec3::from(c.eye), Vec3::from(c.target));
    let up = if (target - eye).normalize_or_zero().y.abs() > 0.98 { Vec3::NEG_Z } else { Vec3::Y };
    let mut t = Transform::from_translation(eye).looking_at(target, up);
    t.rotate_local_z(c.roll);
    (t, Projection::Perspective(PerspectiveProjection { fov: c.fov, near: 0.05, far: 200.0, ..default() }))
}

/// Settings every film camera needs so that colors come out as they were chosen.
pub fn camera_bundle() -> impl Bundle {
    (Camera3d::default(), bevy::core_pipeline::tonemapping::Tonemapping::None, Msaa::Sample4, FilmCamera)
}
