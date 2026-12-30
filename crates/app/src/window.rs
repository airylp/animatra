//! Main window: joins the interface, the preview of the film and the calls of the assistants.

use crate::{HANDOVER, attend, chat::Chat, host::Host, lang::Settings, ui};
use bevy::{
    camera::{CameraOutputMode, Viewport, visibility::RenderLayers},
    log::LogPlugin,
    prelude::*,
    render::render_resource::BlendState,
    window::{PrimaryWindow, WindowResolution},
    winit::{UpdateMode, WinitSettings},
};
use bevy_egui::{EguiContexts, EguiGlobalSettings, EguiPlugin, EguiPrimaryContextPass, PrimaryEguiContext, egui};
use animatra_ai::link;
use animatra_core::eval::{evaluate, evaluate_take};
use animatra_engine::{ApplyScenario, EnginePlugin, FilmCamera, Scenario, camera_bundle, lens};
use animatra_media as media;
use std::{
    path::PathBuf,
    process::Child,
    sync::mpsc::{Receiver, channel},
    time::{Duration, Instant},
};

/// Cameras that can be seen at the same time.
pub const VIEWS: usize = 4;

/// State of the window.
pub struct Studio {
    pub host: Host,
    pub settings: Settings,
    pub ui: ui::State,
    pub chat: Chat,
    pub time: f32,
    pub playing: bool,
    /// Rectangles where the film is drawn, each with a take (`None`: the chosen one).
    pub views: Vec<(egui::Rect, Option<String>)>,
    sound: Sound,
    calls: Receiver<link::Incoming>,
    autosaved: (u64, Instant),
}

impl Studio {
    pub fn play(&mut self, on: bool) {
        let p = self.host.project();
        if on && self.time >= p.duration() - 0.05 {
            self.time = 0.0;
        }
        self.playing = on && p.duration() > 0.0;
        self.sound.stop();
        if self.playing
            && let Err(e) = self.sound.play(&self.host, self.time)
        {
            self.ui.warn(e);
        }
    }

    pub fn go(&mut self, t: f32) {
        self.time = t.clamp(0.0, self.host.project().duration());
        if self.playing {
            self.play(true);
        }
    }
}

/// Sound of the preview. FFplay plays it, so the application needs no audio libraries.
#[derive(Default)]
struct Sound {
    child: Option<Child>,
    mixed: Option<(u64, PathBuf)>,
}

impl Sound {
    fn stop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    fn play(&mut self, host: &Host, from: f32) -> Result<(), String> {
        if host.project().audio.is_empty() {
            return Ok(());
        }
        let file = match &self.mixed {
            Some((r, f)) if *r == host.editor.revision && f.is_file() => f.clone(),
            _ => {
                let f = std::env::temp_dir().join(format!("animatra-preview-{}.wav", std::process::id()));
                if !media::write_mix(host.project(), &host.base(), &f)? {
                    return Ok(());
                }
                self.mixed = Some((host.editor.revision, f.clone()));
                f
            }
        };
        let mut c = media::quiet(media::ffplay());
        c.args(["-nodisp", "-autoexit", "-loglevel", "quiet", "-ss", &format!("{from:.3}")]).arg(file);
        self.child = Some(c.stdin(std::process::Stdio::null()).spawn().map_err(|e| format!("no sound: could not run ffplay ({e})"))?);
        Ok(())
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        self.stop();
        if let Some((_, f)) = &self.mixed {
            let _ = std::fs::remove_file(f);
        }
    }
}

pub fn run(file: Option<PathBuf>) -> Result<(), String> {
    let mut host = Host::default();
    let settings = Settings::load();
    let mut state = ui::State::default();
    // The application without a window, if it was running, leaves its project here.
    let _ = link::Client::connect().and_then(|mut c| c.call(HANDOVER, serde_json::json!({})));
    match &file {
        Some(f) => {
            if let Some(kept) = host.open_keeping(f)? {
                state.say(format!("{} {}", settings.lang.t("Earlier unsaved work kept in", "Trabajo anterior sin guardar en", "Travail précédent conservé dans"), kept.display()));
            }
        }
        None => {
            if host.recover() && host.editor.dirty() {
                state.say(settings.lang.t("Unsaved work recovered", "Trabajo sin guardar recuperado", "Travail non enregistré récupéré"));
            }
        }
    }
    state.wizard = !settings.welcomed;
    let (tx, calls) = channel();
    link::listen(tx).map_err(|e| format!("could not open the link for assistants: {e}"))?;
    let studio = Studio { host, settings, ui: state, chat: Chat::default(), time: 0.0, playing: false, views: vec![], sound: Sound::default(), calls, autosaved: (0, Instant::now()) };

    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window { title: "Animatra".into(), name: Some("animatra".into()), resolution: WindowResolution::new(1440, 860), ..default() }),
                    ..default()
                })
                .set(LogPlugin { filter: "error".into(), ..default() }),
        )
        .add_plugins((EguiPlugin::default(), EnginePlugin))
        .insert_non_send(studio)
        .add_systems(Startup, setup)
        .add_systems(Update, attend_calls)
        .add_systems(EguiPrimaryContextPass, interface)
        .add_systems(PostUpdate, preview.before(ApplyScenario))
        .add_systems(Last, (housekeeping, picture))
        .run();
    Ok(())
}

fn setup(mut commands: Commands, mut egui: ResMut<EguiGlobalSettings>) {
    egui.auto_create_primary_context = false;
    for i in 0..VIEWS {
        commands.spawn((camera_bundle(), Camera { order: i as isize, is_active: false, ..default() }, View(i)));
    }
    commands.spawn((
        PrimaryEguiContext,
        Camera2d,
        RenderLayers::none(),
        Camera {
            order: VIEWS as isize,
            output_mode: CameraOutputMode::Write { blend_state: Some(BlendState::ALPHA_BLENDING), clear_color: ClearColorConfig::None },
            clear_color: ClearColorConfig::Custom(Color::NONE),
            ..default()
        },
    ));
}

#[derive(Component)]
struct View(usize);

fn attend_calls(mut s: NonSendMut<Studio>) {
    let s = &mut *s;
    while let Ok(c) = s.calls.try_recv() {
        attend(&mut s.host, c);
    }
    s.host.attend_voices();
    for m in s.host.log.drain(..) {
        s.ui.say(format!("AI · {m}"));
    }
    if let Some((t, play)) = s.host.seek.take() {
        s.go(t);
        s.play(play);
    }
}

fn interface(mut contexts: EguiContexts, mut s: NonSendMut<Studio>) -> Result {
    let ctx = contexts.ctx_mut()?.clone();
    ui::draw(&ctx, &mut s);
    Ok(())
}

fn preview(
    mut s: NonSendMut<Studio>,
    time: Res<Time<Real>>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut scenario: ResMut<Scenario>,
    mut cams: Query<(&View, &mut Camera, &mut Transform, &mut Projection), With<FilmCamera>>,
) {
    let duration = s.host.project().duration();
    if s.playing {
        s.time += time.delta_secs().min(0.25);
        if s.time >= duration {
            s.time = duration;
            s.play(false);
        }
    }
    s.time = s.time.clamp(0.0, duration);
    let p = s.host.project();
    // The end of the film shows its last frame.
    let t = s.time.min(duration - 0.001).max(0.0);
    scenario.frame = evaluate(p, t);
    if scenario.characters != p.characters {
        scenario.characters = p.characters.clone();
    }
    let (k, size) = (window.scale_factor(), UVec2::new(window.physical_width(), window.physical_height()));
    for (view, mut cam, mut tr, mut lens_of) in &mut cams {
        let shown = s.views.get(view.0).and_then(|(r, take)| {
            let min = UVec2::new((r.min.x * k).max(0.0) as u32, (r.min.y * k).max(0.0) as u32).min(size);
            let area = UVec2::new((r.width() * k) as u32, (r.height() * k) as u32).min(size - min);
            let f = evaluate_take(p, t, take.as_deref())?;
            (area.x > 8 && area.y > 8).then_some((min, area, f))
        });
        cam.is_active = shown.is_some();
        if let Some((min, area, f)) = shown {
            cam.viewport = Some(Viewport { physical_position: min, physical_size: area, ..default() });
            (*tr, *lens_of) = lens(&f.camera);
        }
    }
}

/// Saves energy when nothing moves, keeps a copy of the unsaved work and updates the title.
fn housekeeping(mut s: NonSendMut<Studio>, mut winit: ResMut<WinitSettings>, mut window: Single<&mut Window, With<PrimaryWindow>>, mut exit: MessageReader<AppExit>) {
    // Without movement it still wakes up often enough to answer the assistants.
    let mode = if s.playing { UpdateMode::Continuous } else { UpdateMode::reactive(Duration::from_millis(100)) };
    winit.focused_mode = mode;
    winit.unfocused_mode = mode;
    let closing = exit.read().next().is_some();
    let revision = s.host.editor.revision;
    if s.host.editor.dirty() && s.autosaved.0 != revision && (closing || s.autosaved.1.elapsed() > Duration::from_secs(5)) {
        s.host.autosave();
        s.autosaved = (revision, Instant::now());
    }
    if closing {
        s.host.cancel_export();
        s.sound.stop();
    }
    let title = format!("{}{} — Animatra", s.host.project().title, if s.host.editor.dirty() { " •" } else { "" });
    if window.title != title {
        window.title = title;
    }
}

/// For development: writes an image of the window to `ANIMATRA_WINDOW_PNG` every two seconds.
fn picture(mut commands: Commands, time: Res<Time<Real>>, mut last: Local<f32>) {
    let Some(path) = std::env::var_os("ANIMATRA_WINDOW_PNG") else { return };
    if time.elapsed_secs() - *last > 2.0 {
        *last = time.elapsed_secs();
        use bevy::render::view::screenshot::{Screenshot, save_to_disk};
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(PathBuf::from(path)));
    }
}
