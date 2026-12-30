//! Renders frames without a window, one by one and at any speed.

use crate::{ApplyScenario, EnginePlugin, FilmCamera, Scenario, camera_bundle, lens};
use bevy::{
    app::ScheduleRunnerPlugin,
    camera::RenderTarget,
    log::LogPlugin,
    prelude::*,
    render::{
        RenderPlugin,
        render_resource::{TextureFormat, TextureUsages},
        view::screenshot::{Screenshot, ScreenshotCaptured},
    },
    window::ExitCondition,
    winit::WinitPlugin,
};
use animatra_core::{Project, eval::evaluate_take};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Duration,
};

/// A moment of the film, optionally seen by a take that is not the chosen one.
#[derive(Clone, Debug)]
pub struct Request {
    pub time: f32,
    pub take: Option<String>,
}

type Sink = Box<dyn FnMut(usize, &[u8]) -> Result<(), String> + Send>;

#[derive(Resource)]
struct Job {
    project: Project,
    requests: Vec<Request>,
    next: usize,
    /// Updates of the engine with the current request on stage.
    wait: u32,
    target: Handle<Image>,
    output: Arc<Mutex<Output>>,
}

struct Output {
    sink: Sink,
    pending: BTreeMap<usize, Vec<u8>>,
    written: usize,
    error: Option<String>,
}

/// Captures in flight at the same time.
const AHEAD: usize = 4;

/// Draws every request in order and hands the RGBA pixels to `sink`.
/// Must run in a process of its own, or at least without another Bevy application.
pub fn render(project: Project, width: u32, height: u32, requests: Vec<Request>, sink: Sink) -> Result<(), String> {
    if requests.is_empty() || project.shots().next().is_none() {
        return Err("the project has no shots yet".into());
    }
    let output = Arc::new(Mutex::new(Output { sink, pending: BTreeMap::new(), written: 0, error: None }));
    let total = requests.len();
    let out = output.clone();
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
            // Shaders are compiled before drawing: no frame can come out incomplete.
            .set(RenderPlugin { synchronous_pipeline_compilation: true, ..default() })
            .set(LogPlugin { filter: "error".into(), ..default() })
            .disable::<WinitPlugin>(),
    )
    .add_plugins((EnginePlugin, ScheduleRunnerPlugin::run_loop(Duration::ZERO)))
    .add_systems(Startup, move |mut commands: Commands, mut images: ResMut<Assets<Image>>| {
        let mut image = Image::new_target_texture(width, height, TextureFormat::Rgba8UnormSrgb, None);
        image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
        let target = images.add(image);
        commands.spawn((camera_bundle(), RenderTarget::Image(target.clone().into())));
        commands.insert_resource(Job { project: project.clone(), requests: requests.clone(), next: 0, wait: 0, target, output: out.clone() });
    })
    .add_systems(PostUpdate, step.before(ApplyScenario))
    .add_systems(PostUpdate, capture.after(ApplyScenario));
    if std::env::var_os("ANIMATRA_DEBUG").is_some() {
        app.add_systems(Update, |a: Res<bevy::render::renderer::RenderAdapterInfo>, mut done: Local<bool>| {
            if !std::mem::replace(&mut *done, true) {
                eprintln!("GPU: {} ({:?}, {:?}, {})", a.name, a.device_type, a.backend, a.driver_info);
            }
        });
    }
    app.run();
    let mut o = output.lock().unwrap();
    match o.error.take() {
        Some(e) => Err(e),
        None if o.written == total => Ok(()),
        None => Err(format!("only {} of {total} frames were drawn", o.written)),
    }
}

/// Puts the current request on stage.
fn step(job: Option<ResMut<Job>>, mut scenario: ResMut<Scenario>, mut cam: Query<(&mut Transform, &mut Projection), With<FilmCamera>>, mut exit: MessageWriter<AppExit>) {
    let Some(job) = job else { return };
    let o = job.output.lock().unwrap();
    if o.error.is_some() || o.written == job.requests.len() {
        exit.write(AppExit::Success);
        return;
    }
    let Some(r) = job.requests.get(job.next) else { return };
    let Some(frame) = evaluate_take(&job.project, r.time, r.take.as_deref()) else { return };
    if let Ok((mut t, mut p)) = cam.single_mut() {
        (*t, *p) = lens(&frame.camera);
    }
    if scenario.characters.is_empty() {
        scenario.characters = job.project.characters.clone();
    }
    scenario.frame = Some(frame);
}

fn capture(job: Option<ResMut<Job>>, scenario: Res<Scenario>, mut commands: Commands) {
    let Some(mut job) = job else { return };
    let in_flight = job.next - job.output.lock().unwrap().written;
    if job.next >= job.requests.len() || in_flight >= AHEAD {
        return;
    }
    job.wait += 1;
    // At the start and after building a set, meshes and shadows take a few updates to arrive.
    if scenario.settled < 6 || (job.next == 0 && job.wait < 12) {
        return;
    }
    let (index, output) = (job.next, job.output.clone());
    job.next += 1;
    commands.spawn(Screenshot::image(job.target.clone())).observe(move |shot: On<ScreenshotCaptured>| {
        let mut o = output.lock().unwrap();
        o.pending.insert(index, shot.image.data.clone().unwrap_or_default());
        while let Some(data) = { let n = o.written; o.pending.remove(&n) } {
            let n = o.written;
            if let Err(e) = (o.sink)(n, &data) {
                o.error = Some(e);
                return;
            }
            o.written += 1;
        }
    });
}
