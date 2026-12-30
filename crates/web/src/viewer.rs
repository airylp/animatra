use animatra_core::{
    Project,
    eval::{evaluate, evaluate_take},
};
use animatra_engine::{ApplyScenario, EnginePlugin, FilmCamera, Scenario, camera_bundle, lens};
use bevy::{
    camera::Viewport,
    log::LogPlugin,
    prelude::*,
    window::PrimaryWindow,
    winit::{UpdateMode, WinitSettings},
};
use std::{cell::RefCell, time::Duration};
use wasm_bindgen::prelude::*;

/// Cameras that can be seen at the same time.
const VIEWS: usize = 4;
/// Updates drawn at full speed after a change; new characters need a few to be ready.
const BUSY: u32 = 30;

#[derive(Default)]
struct Wanted {
    project: Project,
    time: f32,
    /// Fractions of the canvas (x, y, width, height), and the take (`None`: the chosen one).
    views: Vec<([f32; 4], Option<String>)>,
    busy: u32,
    settled: bool,
}

thread_local! {
    static WANTED: RefCell<Wanted> = RefCell::default();
}

/// Starts drawing on the canvas with this CSS selector.
#[wasm_bindgen]
pub fn start(canvas: String) {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window { canvas: Some(canvas), fit_canvas_to_parent: true, prevent_default_event_handling: false, ..default() }),
                    ..default()
                })
                .set(LogPlugin { filter: "error".into(), ..default() }),
        )
        .add_plugins(EnginePlugin)
        .insert_resource(bevy::light::DirectionalLightShadowMap { size: 2048 })
        .add_systems(Startup, |mut commands: Commands| {
            for i in 0..VIEWS {
                commands.spawn((camera_bundle(), Camera { order: i as isize, is_active: false, ..default() }, View(i)));
            }
        })
        .add_systems(PostUpdate, draw.before(ApplyScenario))
        .run();
}

#[wasm_bindgen]
pub fn set_project(json: &str) -> Result<(), JsError> {
    let project = Project::from_json(json).map_err(|e| JsError::new(&e))?;
    WANTED.with_borrow_mut(|w| (w.project, w.busy, w.settled) = (project, BUSY, false));
    Ok(())
}

/// Second of the film and where to draw it: `[[[x, y, width, height], take or null], …]`,
/// in fractions of the canvas, so the density of the screen does not matter.
#[wasm_bindgen]
pub fn show(time: f32, views: &str) -> Result<(), JsError> {
    let views = serde_json::from_str(views)?;
    WANTED.with_borrow_mut(|w| {
        if w.time != time || w.views != views {
            (w.time, w.views, w.busy) = (time, views, BUSY);
        }
    });
    Ok(())
}

/// Whether the current project is already on screen.
#[wasm_bindgen]
pub fn ready() -> bool {
    WANTED.with_borrow(|w| w.settled)
}

#[derive(Component)]
struct View(usize);

fn draw(
    window: Single<&Window, With<PrimaryWindow>>,
    mut winit: ResMut<WinitSettings>,
    mut scenario: ResMut<Scenario>,
    mut cams: Query<(&View, &mut Camera, &mut Transform, &mut Projection), With<FilmCamera>>,
) {
    WANTED.with_borrow_mut(|w| {
        w.busy = w.busy.saturating_sub(1);
        // Rests when nothing changes, to save battery.
        let mode = if w.busy > 0 { UpdateMode::Continuous } else { UpdateMode::reactive_low_power(Duration::from_millis(80)) };
        (winit.focused_mode, winit.unfocused_mode) = (mode, mode);
        let p = &w.project;
        // The end of the film shows its last frame.
        let t = w.time.min(p.duration() - 0.001).max(0.0);
        scenario.frame = evaluate(p, t);
        if scenario.characters != p.characters {
            scenario.characters = p.characters.clone();
        }
        w.settled = scenario.settled > 3;
        let size = UVec2::new(window.physical_width(), window.physical_height());
        for (view, mut cam, mut tr, mut projection) in &mut cams {
            let shown = w.views.get(view.0).and_then(|([x, y, width, height], take)| {
                let px = |x: &f32, y: &f32| (Vec2::new(*x, *y).max(Vec2::ZERO) * size.as_vec2()).round().as_uvec2();
                let min = px(x, y).min(size);
                let area = px(width, height).min(size - min);
                let f = evaluate_take(p, t, take.as_deref())?;
                (area.x > 8 && area.y > 8).then_some((min, area, f))
            });
            cam.is_active = shown.is_some();
            if let Some((min, area, f)) = shown {
                cam.viewport = Some(Viewport { physical_position: min, physical_size: area, ..default() });
                (*tr, *projection) = lens(&f.camera);
            }
        }
    });
}
