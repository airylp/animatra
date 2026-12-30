//! The interface. It only shows the project and asks for commands, like any assistant does.

use crate::{
    chat::{Chat, Who},
    host::{self, Export},
    lang::Lang,
    window::{Studio, VIEWS},
};
use bevy_egui::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, vec2};
use animatra_ai::connect;
use animatra_core::{shots, *};
use std::time::Instant;

const ACCENT: Color32 = Color32::from_rgb(228, 87, 46);
const DARK: Color32 = Color32::from_rgb(24, 24, 30);

#[derive(Default, PartialEq, Clone, Copy)]
enum Left {
    #[default]
    Script,
    Characters,
    Library,
}

#[derive(Default, PartialEq, Clone, Copy)]
enum Right {
    #[default]
    Shot,
    Assistant,
}

#[derive(Clone, Copy, PartialEq)]
enum After {
    New,
    Open,
}

#[derive(Default)]
pub struct State {
    left: Left,
    right: Right,
    /// Script being written, and the version of the project it started from.
    script: String,
    script_base: String,
    character: Option<String>,
    /// Shows every take of the shot at the same time.
    multi: bool,
    pub wizard: bool,
    wizard_log: Vec<String>,
    found: Option<Vec<(connect::Assistant, bool)>>,
    confirm: Option<After>,
    message: Option<(String, bool, Instant)>,
    styled: bool,
    library: Option<Vec<Character>>,
}

impl State {
    pub fn say(&mut self, s: impl Into<String>) {
        self.message = Some((s.into(), false, Instant::now()));
    }

    pub fn warn(&mut self, s: impl Into<String>) {
        self.message = Some((s.into(), true, Instant::now()));
    }
}

/// Names of the options in the language of the user; the shots take theirs from the catalog.
fn label(l: Lang, key: &str) -> &str {
    let e = |en, es, fr| l.t(en, es, fr);
    match key {
        "cartoon" => e("Cartoon", "Caricatura", "Dessin animé"),
        "anime" => e("Anime", "Anime", "Anime"),
        "stop_motion" => e("Stop motion", "Stop motion", "Stop motion"),
        "human" => e("Human", "Humano", "Humain"),
        "cat" => e("Cat", "Gato", "Chat"),
        "robot" => e("Robot", "Robot", "Robot"),
        "short" => e("Short", "Corto", "Courts"),
        "long" => e("Long", "Largo", "Longs"),
        "bun" => e("Bun", "Chongo", "Chignon"),
        "spiky" => e("Spiky", "En puntas", "En pointes"),
        "curly" => e("Curly", "Rizado", "Bouclés"),
        "ponytail" => e("Ponytail", "Coleta", "Queue de cheval"),
        "bald" => e("None", "Sin pelo", "Chauve"),
        "shirt" => e("Shirt", "Camisa", "Chemise"),
        "dress" => e("Dress", "Vestido", "Robe"),
        "coat" => e("Coat", "Abrigo", "Manteau"),
        "none" => e("None", "Ninguno", "Aucun"),
        "glasses" => e("Glasses", "Lentes", "Lunettes"),
        "hat" => e("Hat", "Sombrero", "Chapeau"),
        "cap" => e("Cap", "Gorra", "Casquette"),
        "bow" => e("Bow", "Moño", "Nœud"),
        "scarf" => e("Scarf", "Bufanda", "Écharpe"),
        "beard" => e("Beard", "Barba", "Barbe"),
        "park" => e("Park", "Parque", "Parc"),
        "street" => e("Street", "Calle", "Rue"),
        "room" => e("Room", "Sala", "Salon"),
        "stage" => e("Theater", "Teatro", "Théâtre"),
        "day" => e("Day", "Día", "Jour"),
        "sunset" => e("Sunset", "Atardecer", "Coucher de soleil"),
        "night" => e("Night", "Noche", "Nuit"),
        "neutral" => e("Neutral", "Neutral", "Neutre"),
        "happy" => e("Happy", "Feliz", "Heureux"),
        "sad" => e("Sad", "Triste", "Triste"),
        "angry" => e("Angry", "Enojo", "Colère"),
        "surprised" => e("Surprised", "Sorpresa", "Surprise"),
        "scared" => e("Scared", "Miedo", "Peur"),
        "idle" => e("Still", "Quieto", "Immobile"),
        "walk" => e("Walk", "Caminar", "Marcher"),
        "run" => e("Run", "Correr", "Courir"),
        "wave" => e("Wave", "Saludar", "Saluer"),
        "jump" => e("Jump", "Saltar", "Sauter"),
        "point" => e("Point", "Señalar", "Montrer"),
        "nod" => e("Nod", "Asentir", "Acquiescer"),
        "shake" => e("Shake head", "Negar", "Refuser"),
        "cheer" => e("Cheer", "Celebrar", "Fêter"),
        "sit" => e("Sit", "Sentarse", "S'asseoir"),
        "dance" => e("Dance", "Bailar", "Danser"),
        "think" => e("Think", "Pensar", "Réfléchir"),
        k => match shots::name(k, l as usize) {
            "?" => key,
            n => n,
        },
    }
}

/// Drop-down list; returns the new value if it changes.
fn pick<T: Copy + PartialEq>(ui: &mut Ui, l: Lang, id: impl std::hash::Hash + std::fmt::Debug, now: T, all: &[T], key: fn(T) -> &'static str) -> Option<T> {
    let mut v = now;
    egui::ComboBox::from_id_salt(id).selected_text(label(l, key(now))).width(118.0).show_ui(ui, |ui| {
        for &o in all {
            let r = ui.selectable_value(&mut v, o, label(l, key(o)));
            if let Some(c) = shots::CATALOG.iter().find(|r| r.key == key(o)) {
                r.on_hover_text(format!("{}\n{}", c.shows, c.use_for));
            }
        }
    });
    (v != now).then_some(v)
}

fn style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = vec2(8.0, 7.0);
        s.spacing.button_padding = vec2(9.0, 4.0);
        s.visuals.selection.bg_fill = ACCENT.gamma_multiply(0.75);
        s.visuals.panel_fill = Color32::from_rgb(34, 34, 42);
        s.visuals.window_fill = Color32::from_rgb(40, 40, 50);
        s.visuals.extreme_bg_color = DARK;
        s.visuals.hyperlink_color = Color32::from_rgb(255, 150, 110);
        s.visuals.override_text_color = Some(Color32::from_rgb(232, 230, 236));
    });
}

pub fn draw(ctx: &egui::Context, s: &mut Studio) {
    if !std::mem::replace(&mut s.ui.styled, true) {
        style(ctx);
    }
    s.chat.poll();
    // The project can change from outside: follow it unless there is unsaved typing.
    if s.ui.script_base != s.host.project().script {
        if s.ui.script == s.ui.script_base {
            s.ui.script = s.host.project().script.clone();
        }
        s.ui.script_base = s.host.project().script.clone();
    }
    if !ctx.input(|i| i.pointer.any_down()) {
        s.host.editor.end_group();
    }
    shortcuts(ctx, s);

    let screen = ctx.viewport_rect();
    let mut root = Ui::new(ctx.clone(), "root".into(), UiBuilder::new().layer_id(egui::LayerId::background()).max_rect(screen));
    egui::Panel::top("top").show(&mut root, |ui| top(ui, s));
    egui::Panel::bottom("timeline").exact_size(132.0).show(&mut root, |ui| timeline(ui, s));
    egui::Panel::left("left").default_size(330.0).size_range(250.0..=560.0).show(&mut root, |ui| left(ui, s));
    egui::Panel::right("right").default_size(330.0).size_range(270.0..=560.0).show(&mut root, |ui| right(ui, s));
    let area = root.available_rect_before_wrap();
    stage(&mut root, area, s);
    dialogs(ctx, s);
}

fn shortcuts(ctx: &egui::Context, s: &mut Studio) {
    use egui::{Key, Modifiers};
    let hit = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
    if hit(Modifiers::COMMAND, Key::S) {
        save(s, false);
    }
    if ctx.egui_wants_keyboard_input() {
        return;
    }
    if hit(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || hit(Modifiers::COMMAND, Key::Y) {
        s.host.editor.redo();
    }
    if hit(Modifiers::COMMAND, Key::Z) {
        s.host.editor.undo();
    }
    if hit(Modifiers::NONE, Key::Space) {
        s.play(!s.playing);
    }
    for (k, d) in [(Key::ArrowRight, 1.0), (Key::ArrowLeft, -1.0)] {
        if hit(Modifiers::NONE, k) {
            s.go(s.time + d / s.host.project().fps as f32);
        }
    }
}

fn run(s: &mut Studio, c: Command) {
    if let Err(e) = s.host.editor.run(c) {
        s.ui.warn(e);
    }
}

fn run_grouped(s: &mut Studio, c: Command, key: &str) {
    if let Err(e) = s.host.editor.run_grouped(c, key) {
        s.ui.warn(e);
    }
}

fn dialog(l: Lang) -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter(l.t("Animatra project", "Proyecto de Animatra", "Projet Animatra"), &[host::EXT])
}

fn save(s: &mut Studio, ask: bool) {
    let l = s.settings.lang;
    let path = if ask || s.host.path.is_none() {
        match dialog(l).set_file_name(format!("{}.{}", s.host.project().title, host::EXT)).save_file() {
            Some(p) => Some(p),
            None => return,
        }
    } else {
        None
    };
    match s.host.save(path) {
        Ok(p) => s.ui.say(format!("{} {}", l.t("Saved in", "Guardado en", "Enregistré dans"), p.display())),
        Err(e) => s.ui.warn(e),
    }
}

fn leave(s: &mut Studio, what: After) {
    if s.host.editor.dirty() {
        s.ui.confirm = Some(what);
    } else {
        go_to(s, what);
    }
}

fn go_to(s: &mut Studio, what: After) {
    let l = s.settings.lang;
    match what {
        After::New => s.host.new_project(l.t("Untitled", "Sin título", "Sans titre")),
        After::Open => {
            let Some(p) = dialog(l).pick_file() else { return };
            if let Err(e) = s.host.open(&p) {
                s.ui.warn(e);
                return;
            }
        }
    }
    host::clear_autosave();
    s.play(false);
    s.time = 0.0;
    s.ui.script = s.host.project().script.clone();
    s.ui.script_base = s.ui.script.clone();
    s.ui.character = None;
}

fn top(ui: &mut Ui, s: &mut Studio) {
    let l = s.settings.lang;
    ui.add_space(3.0);
    ui.horizontal(|ui| {
        ui.menu_button(l.t("File", "Archivo", "Fichier"), |ui| {
            if ui.button(l.t("New", "Nuevo", "Nouveau")).clicked() {
                leave(s, After::New);
                ui.close();
            }
            if ui.button(l.t("Open…", "Abrir…", "Ouvrir…")).clicked() {
                ui.close();
                leave(s, After::Open);
            }
            if ui.button(l.t("Save", "Guardar", "Enregistrer")).clicked() {
                ui.close();
                save(s, false);
            }
            if ui.button(l.t("Save as…", "Guardar como…", "Enregistrer sous…")).clicked() {
                ui.close();
                save(s, true);
            }
            ui.separator();
            ui.menu_button(l.t("Language", "Idioma", "Langue"), |ui| {
                for (v, name) in Lang::ALL {
                    if ui.selectable_label(l == v, name).clicked() {
                        s.settings.lang = v;
                        s.settings.save();
                        ui.close();
                    }
                }
            });
        });
        if ui.add_enabled(s.host.editor.can_undo(), egui::Button::new("⟲")).on_hover_text(l.t("Undo", "Deshacer", "Annuler")).clicked() {
            s.host.editor.undo();
        }
        if ui.add_enabled(s.host.editor.can_redo(), egui::Button::new("⟳")).on_hover_text(l.t("Redo", "Rehacer", "Rétablir")).clicked() {
            s.host.editor.redo();
        }
        ui.separator();
        let mut title = s.host.project().title.clone();
        if ui.add(egui::TextEdit::singleline(&mut title).desired_width(190.0)).changed() {
            run_grouped(s, Command::SetTitle { title }, "title");
        }
        if let Some(style) = pick(ui, l, "style", s.host.project().style, Style::ALL, Style::key) {
            run(s, Command::SetStyle { style });
        }
        let formats = [("YouTube 1080p", 1920, 1080), ("YouTube 4K", 3840, 2160), ("Shorts", 1080, 1920), ("720p", 1280, 720)];
        let (w, h, fps) = (s.host.project().width, s.host.project().height, s.host.project().fps);
        let now = formats.iter().find(|f| (f.1, f.2) == (w, h)).map_or(format!("{w}×{h}"), |f| f.0.to_owned());
        egui::ComboBox::from_id_salt("format").selected_text(now).show_ui(ui, |ui| {
            for (name, a, b) in formats {
                if ui.selectable_label((a, b) == (w, h), name).clicked() {
                    run(s, Command::SetFormat { width: a, height: b, fps });
                }
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let state = s.host.export.clone();
            let progress = crate::progress(&state.lock().unwrap());
            if let Some(k) = progress {
                if ui.button("✖").clicked() {
                    s.host.cancel_export();
                }
                ui.add(egui::ProgressBar::new(k).desired_width(150.0).show_percentage());
                return;
            }
            let mut st = state.lock().unwrap();
            match &*st {
                Export::Done(p) => s.ui.say(format!("{} {}", l.t("Video ready:", "Video listo:", "Vidéo prête :"), p.display())),
                Export::Failed(e) => s.ui.warn(e.clone()),
                _ => {}
            }
            *st = Export::None;
            drop(st);
            let b = egui::Button::new(RichText::new(l.t("Export video", "Exportar video", "Exporter la vidéo")).color(Color32::WHITE).strong()).fill(ACCENT);
            if ui.add_enabled(s.host.project().duration() > 0.0, b).clicked()
                && let Some(p) = rfd::FileDialog::new().add_filter("MP4", &["mp4"]).set_file_name(format!("{}.mp4", s.host.project().title)).save_file()
                && let Err(e) = s.host.start_export(&p)
            {
                s.ui.warn(e);
            }
            if ui.button(l.t("Connect AI", "Conectar IA", "Connecter une IA")).clicked() {
                s.ui.wizard = true;
                s.ui.found = None;
            }
        });
    });
    ui.add_space(2.0);
}

fn tabs<T: PartialEq + Copy>(ui: &mut Ui, now: &mut T, all: &[(T, &str)]) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        for (v, name) in all {
            ui.selectable_value(now, *v, RichText::new(*name).strong());
        }
    });
    ui.separator();
}

fn left(ui: &mut Ui, s: &mut Studio) {
    let l = s.settings.lang;
    tabs(ui, &mut s.ui.left, &[(Left::Script, l.t("Script", "Guion", "Scénario")), (Left::Characters, l.t("Characters", "Personajes", "Personnages")), (Left::Library, l.t("Library", "Biblioteca", "Bibliothèque"))]);
    match s.ui.left {
        Left::Script => script(ui, s),
        Left::Characters => characters(ui, s),
        Left::Library => library(ui, s),
    }
}

fn script(ui: &mut Ui, s: &mut Studio) {
    let l = s.settings.lang;
    let changed = s.ui.script != s.host.project().script;
    ui.horizontal(|ui| {
        let b = egui::Button::new(l.t("Update scenes", "Actualizar escenas", "Mettre à jour les scènes")).fill(if changed { ACCENT } else { Color32::from_gray(60) });
        if ui.add_enabled(changed, b).on_hover_text("Ctrl+Enter").clicked() || changed && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter)) {
            match s.host.editor.run(Command::WriteScript { script: s.ui.script.clone() }) {
                Ok(_) => {
                    let p = s.host.project();
                    let (a, b) = (p.scenes.len(), p.shots().count());
                    s.ui.say(format!("{a} {}, {b} {}", l.t("scenes", "escenas", "scènes"), l.t("shots", "tomas", "plans")));
                }
                Err(e) => s.ui.warn(e),
            }
            s.ui.script_base = s.ui.script.clone();
        }
        if s.ui.script.is_empty() && ui.button(l.t("Example", "Ejemplo", "Exemple")).clicked() {
            s.ui.script = match l {
                Lang::Es => include_str!("../../../examples/el-gato-y-el-robot.txt"),
                _ => include_str!("../../../examples/the-kite.txt"),
            }
            .into();
        }
        if changed && !s.host.project().script.is_empty() && ui.button(l.t("Discard", "Descartar", "Abandonner")).clicked() {
            s.ui.script = s.host.project().script.clone();
        }
    });
    let hint = l.t(
        "INT. KITCHEN - NIGHT\n\nAna (a girl with red hair) walks to Leo.\n\nANA\n(happy)\nI found it!",
        "INT. COCINA - NOCHE\n\nAna (una niña de pelo rojo) camina hacia Leo.\n\nANA\n(feliz)\n¡Lo encontré!",
        "INT. CUISINE - NUIT\n\nAna (une fille aux cheveux rouges) marche vers Leo.\n\nANA\n(heureuse)\nJe l'ai trouvé !",
    );
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.add_sized(ui.available_size(), egui::TextEdit::multiline(&mut s.ui.script).hint_text(hint).font(FontId::monospace(13.0)));
    });
}

fn color(ui: &mut Ui, name: &str, hex: &mut String) -> bool {
    let [r, g, b] = model::parse_color(hex).unwrap_or_default().map(|v| (v * 255.0).round() as u8);
    let mut c = [r, g, b];
    let changed = ui.color_edit_button_srgb(&mut c).changed();
    ui.label(name);
    if changed {
        *hex = format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
    }
    changed
}

fn characters(ui: &mut Ui, s: &mut Studio) {
    let l = s.settings.lang;
    let list: Vec<(String, String, bool, String)> = s.host.project().characters.iter().map(|c| (c.id.clone(), c.name.clone(), c.approved, c.design.top_color.clone())).collect();
    if list.is_empty() {
        ui.label(l.t("Characters are proposed from the script.", "Los personajes se proponen a partir del guion.", "Les personnages sont proposés à partir du scénario."));
        return;
    }
    ui.horizontal_wrapped(|ui| {
        for (id, name, approved, _) in &list {
            let text = if *approved { format!("✔ {name}") } else { name.clone() };
            if ui.selectable_label(s.ui.character.as_ref() == Some(id), text).clicked() {
                s.ui.character = Some(id.clone());
            }
        }
    });
    let current = s.ui.character.clone().filter(|c| s.host.project().character(c).is_some()).unwrap_or_else(|| list[0].0.clone());
    let Some(c) = s.host.project().character(&current).cloned() else { return };
    s.ui.character = Some(current.clone());
    ui.separator();
    if !c.approved {
        ui.horizontal(|ui| {
            ui.colored_label(Color32::from_rgb(255, 196, 90), l.t("Proposal", "Propuesta", "Proposition"));
            if ui.button(l.t("Approve", "Aprobar", "Approuver")).clicked() {
                run(s, Command::UpdateCharacter { character: current.clone(), name: None, approved: Some(true), design: None });
            }
        });
    }
    let mut d = c.design.clone();
    let mut changed = false;
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        if !c.notes.is_empty() {
            ui.label(RichText::new(&c.notes).italics().weak());
        }
        egui::Grid::new("design").num_columns(2).show(ui, |ui| {
            macro_rules! choice {
                ($name:expr, $f:ident, $t:ty) => {
                    ui.label($name);
                    if let Some(v) = pick(ui, l, stringify!($f), d.$f, <$t>::ALL, <$t>::key) {
                        d.$f = v;
                        changed = true;
                    }
                    ui.end_row();
                };
            }
            macro_rules! size {
                ($name:expr, $f:ident, $r:expr) => {
                    ui.label($name);
                    changed |= ui.add(egui::Slider::new(&mut d.$f, $r).max_decimals(2)).changed();
                    ui.end_row();
                };
            }
            choice!(l.t("Species", "Especie", "Espèce"), species, Species);
            size!(l.t("Height", "Estatura", "Taille"), height, 0.5..=1.4);
            size!(l.t("Build", "Complexión", "Carrure"), build, 0.6..=1.6);
            size!(l.t("Head", "Cabeza", "Tête"), head, 0.7..=1.6);
            choice!(l.t("Hair", "Pelo", "Cheveux"), hair, Hair);
            choice!(l.t("Outfit", "Ropa", "Tenue"), outfit, Outfit);
            choice!(l.t("Accessory", "Accesorio", "Accessoire"), accessory, Accessory);
        });
        ui.add_space(4.0);
        egui::Grid::new("colors").num_columns(4).show(ui, |ui| {
            for (i, (name, hex)) in [
                (l.t("Skin", "Piel", "Peau"), &mut d.skin),
                (l.t("Hair", "Pelo", "Cheveux"), &mut d.hair_color),
                (l.t("Eyes", "Ojos", "Yeux"), &mut d.eye_color),
                (l.t("Top", "Arriba", "Haut"), &mut d.top_color),
                (l.t("Bottom", "Abajo", "Bas"), &mut d.bottom_color),
                (l.t("Shoes", "Zapatos", "Chaussures"), &mut d.shoe_color),
                (l.t("Accessory", "Accesorio", "Accessoire"), &mut d.accessory_color),
            ]
            .into_iter()
            .enumerate()
            {
                changed |= color(ui, name, hex);
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
        ui.add_space(6.0);
        if ui.button(l.t("Save to my library", "Guardar en mi biblioteca", "Enregistrer dans ma bibliothèque")).clicked() {
            match host::library().save(&c) {
                Ok(_) => s.ui.say(format!("{} ✔", c.name)),
                Err(e) => s.ui.warn(e),
            }
            s.ui.library = None;
        }
    });
    if changed {
        let design = serde_json::to_value(&d).ok();
        run_grouped(s, Command::UpdateCharacter { character: current.clone(), name: None, approved: None, design }, &format!("design:{current}"));
    }
}

fn library(ui: &mut Ui, s: &mut Studio) {
    let l = s.settings.lang;
    let list = s.ui.library.get_or_insert_with(|| host::library().list()).clone();
    if ui.button("⟳").clicked() {
        s.ui.library = None;
    }
    if list.is_empty() {
        ui.label(l.t("Save here the characters you want to use in other films.", "Guarda aquí los personajes que quieras usar en otros cortos.", "Enregistrez ici les personnages à réutiliser dans d'autres films."));
    }
    let target = s.ui.character.clone().and_then(|c| s.host.project().character(&c).map(|c| (c.id.clone(), c.name.clone())));
    for c in list {
        ui.horizontal(|ui| {
            for hex in [&c.design.hair_color, &c.design.skin, &c.design.top_color] {
                let (r, _) = ui.allocate_exact_size(vec2(12.0, 16.0), Sense::hover());
                let [a, b, d] = model::parse_color(hex).unwrap_or_default().map(|v| (v * 255.0) as u8);
                ui.painter().rect_filled(r, 2.0, Color32::from_rgb(a, b, d));
            }
            ui.label(RichText::new(&c.name).strong());
            if ui.button(l.t("Add", "Agregar", "Ajouter")).clicked() {
                run(s, Command::ImportCharacter { data: c.clone(), replace: None });
            }
            if let Some((id, name)) = &target
                && ui.button(format!("→ {name}")).on_hover_text(l.t("Give this look to the character", "Dar este aspecto al personaje", "Donner cette apparence au personnage")).clicked()
            {
                run(s, Command::ImportCharacter { data: c.clone(), replace: Some(id.clone()) });
            }
        });
    }
}

/// Shot under the playhead.
fn current(s: &Studio) -> Option<(usize, Shot)> {
    let p = s.host.project();
    let mut t = 0.0;
    let mut last = None;
    for (i, shot) in p.shots() {
        last = Some((i, shot));
        t += shot.duration;
        if s.time < t {
            break;
        }
    }
    last.map(|(i, s)| (i, s.clone()))
}

fn right(ui: &mut Ui, s: &mut Studio) {
    let l = s.settings.lang;
    tabs(ui, &mut s.ui.right, &[(Right::Shot, l.t("Shot", "Toma", "Plan")), (Right::Assistant, l.t("Assistant", "Asistente", "Assistant"))]);
    match s.ui.right {
        Right::Shot => {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| shot(ui, s));
        }
        Right::Assistant => assistant(ui, s),
    }
}

fn shot(ui: &mut Ui, s: &mut Studio) {
    let l = s.settings.lang;
    let Some((scene_i, shot)) = current(s) else {
        ui.label(l.t("Write a script to get the first shots.", "Escribe un guion para obtener las primeras tomas.", "Écrivez un scénario pour obtenir les premiers plans."));
        return;
    };
    let scene = s.host.project().scenes[scene_i].clone();
    let names: Vec<(String, String)> = s.host.project().characters.iter().map(|c| (c.id.clone(), c.name.clone())).collect();
    let name = |id: &str| names.iter().find(|n| n.0 == id).map_or(id, |n| &n.1).to_owned();
    let id = shot.id.clone();

    ui.label(RichText::new(&scene.heading).weak());
    ui.horizontal(|ui| {
        if let Some(v) = pick(ui, l, "place", scene.place, Place::ALL, Place::key) {
            run(s, Command::SetScene { scene: scene.id.clone(), place: Some(v), time: None });
        }
        if let Some(v) = pick(ui, l, "time", scene.time, DayTime::ALL, DayTime::key) {
            run(s, Command::SetScene { scene: scene.id.clone(), place: None, time: Some(v) });
        }
    });
    ui.separator();
    if let Some(c) = shot.character.as_ref().filter(|_| shot.kind == LineKind::Dialogue) {
        ui.label(RichText::new(name(c)).strong().color(ACCENT));
    }
    ui.label(RichText::new(&shot.text).size(15.0));
    ui.horizontal(|ui| {
        let mut d = shot.duration;
        if ui.add(egui::DragValue::new(&mut d).range(0.2..=120.0).speed(0.05).suffix(" s").max_decimals(1)).changed() {
            run_grouped(s, Command::UpdateShot { shot: id.clone(), duration: Some(d), emotion: None }, &format!("duration:{id}"));
        }
        if let Some(e) = pick(ui, l, "emotion", shot.emotion, Emotion::ALL, Emotion::key) {
            run(s, Command::UpdateShot { shot: id.clone(), duration: None, emotion: Some(e) });
        }
    });

    ui.add_space(4.0);
    ui.label(RichText::new(l.t("Action", "Acción", "Action")).strong());
    for a in &scene.actors {
        ui.horizontal(|ui| {
            let mv = shot.moves.iter().find(|m| m.character == a.character);
            let (clip, to) = (mv.map_or(Clip::Idle, |m| m.clip), mv.and_then(|m| m.to));
            ui.label(name(&a.character));
            if let Some(clip) = pick(ui, l, ("clip", &a.character), clip, Clip::ALL, Clip::key) {
                let to = to.filter(|_| matches!(clip, Clip::Walk | Clip::Run));
                run(s, Command::SetAction { shot: id.clone(), character: a.character.clone(), clip, to });
            }
            if let Some(mut v) = to {
                let mut c = false;
                for x in &mut v {
                    c |= ui.add(egui::DragValue::new(x).speed(0.05).range(-8.0..=8.0).max_decimals(1)).on_hover_text("x, z (m)").changed();
                }
                if c {
                    run_grouped(s, Command::SetAction { shot: id.clone(), character: a.character.clone(), clip, to: Some(v) }, &format!("to:{id}:{}", a.character));
                }
            } else if matches!(clip, Clip::Walk | Clip::Run) && ui.button("→").on_hover_text(l.t("Choose where", "Elegir a dónde", "Choisir où")).clicked() {
                run(s, Command::SetAction { shot: id.clone(), character: a.character.clone(), clip, to: Some([a.x + 1.0, a.z]) });
            }
        });
    }

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(l.t("Takes", "Cámaras", "Prises")).strong());
        ui.checkbox(&mut s.ui.multi, l.t("See all", "Ver todas", "Tout voir"));
        if ui.button("+").on_hover_text(l.t("Add a camera", "Agregar una cámara", "Ajouter une caméra")).clicked() {
            let take = Take { author: Author::User, ..shot.take().cloned().unwrap_or_default() };
            run(s, Command::AddTake { shot: id.clone(), take, choose: true });
        }
    });
    for t in &shot.takes {
        let chosen = t.id == shot.take().map_or("", |c| c.id.as_str());
        egui::Frame::group(ui.style()).stroke(Stroke::new(if chosen { 2.0 } else { 1.0 }, if chosen { ACCENT } else { Color32::from_gray(70) })).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if ui.radio(chosen, format!("{} · {}", label(l, t.framing.key()), label(l, t.movement.key()))).clicked() {
                    run(s, Command::ChooseTake { shot: id.clone(), take_id: t.id.clone() });
                }
                let by = match t.author {
                    Author::Ai => "AI",
                    Author::User => l.t("you", "tú", "vous"),
                    Author::Rules => "auto",
                };
                ui.weak(by);
            });
            if !t.reason.is_empty() {
                ui.label(RichText::new(shots::reason(&t.reason, l as usize)).small().weak());
            }
            if chosen {
                let mut n = t.clone();
                let mut changed = false;
                egui::Grid::new(("take", &t.id)).num_columns(2).show(ui, |ui| {
                    macro_rules! row {
                        ($f:ident, $t:ty) => {
                            if let Some(v) = pick(ui, l, (stringify!($f), &t.id), n.$f, <$t>::ALL, <$t>::key) {
                                n.$f = v;
                                changed = true;
                            }
                        };
                    }
                    row!(framing, Framing);
                    row!(angle, Angle);
                    ui.end_row();
                    row!(relation, Relation);
                    row!(movement, Movement);
                    ui.end_row();
                });
                ui.horizontal(|ui| {
                    for a in &scene.actors {
                        let on = n.subject.as_ref().or(shot.character.as_ref()) == Some(&a.character);
                        if ui.selectable_label(on, name(&a.character)).clicked() && !on {
                            n.subject = Some(a.character.clone());
                            changed = true;
                        }
                    }
                    if shot.takes.len() > 1 && ui.button("✖").clicked() {
                        run(s, Command::RemoveTake { shot: id.clone(), take_id: t.id.clone() });
                    }
                });
                if changed {
                    // The old reason no longer explains this camera.
                    n.reason = String::new();
                    n.author = Author::User;
                    if let Ok(changes) = serde_json::to_value(&n) {
                        run(s, Command::UpdateTake { shot: id.clone(), take_id: t.id.clone(), changes });
                    }
                }
            }
        });
    }

    ui.add_space(4.0);
    ui.label(RichText::new(l.t("Sound", "Sonido", "Son")).strong());
    ui.horizontal(|ui| {
        for (text, own) in [(l.t("+ Voice for this shot", "+ Voz para esta toma", "+ Voix pour ce plan"), true), (l.t("+ Music", "+ Música", "+ Musique"), false)] {
            if ui.button(text).clicked()
                && let Some(f) = rfd::FileDialog::new().add_filter("Audio", &["wav", "mp3", "ogg", "m4a", "flac", "aac", "opus"]).pick_file()
            {
                match s.host.bring_audio(&f.to_string_lossy()) {
                    Ok(path) => run(s, Command::AddAudio { path, shot: own.then(|| id.clone()), start: 0.0, gain: Some(if own { 1.0 } else { 0.25 }) }),
                    Err(e) => s.ui.warn(e),
                }
            }
        }
    });
    for a in s.host.project().audio.clone().iter().filter(|a| a.shot.as_ref().is_none_or(|x| *x == id)) {
        ui.horizontal(|ui| {
            ui.label(a.path.rsplit(['/', '\\']).next().unwrap_or(&a.path));
            let mut g = a.gain;
            if ui.add(egui::DragValue::new(&mut g).range(0.0..=4.0).speed(0.01).max_decimals(2)).on_hover_text(l.t("Volume", "Volumen", "Volume")).changed() {
                run_grouped(s, Command::UpdateAudio { audio: a.id.clone(), start: None, gain: Some(g) }, &format!("gain:{}", a.id));
            }
            if ui.button("✖").clicked() {
                run(s, Command::RemoveAudio { audio: a.id.clone() });
            }
        });
    }
}

fn assistant(ui: &mut Ui, s: &mut Studio) {
    let l = s.settings.lang;
    if !Chat::available() {
        ui.label(l.t(
            "This chat uses Claude Code, which is not installed. You can also connect another assistant and talk to it in its own window.",
            "Este chat usa Claude Code, que no está instalado. También puedes conectar otro asistente y hablar con él en su propia ventana.",
            "Cette discussion utilise Claude Code, qui n'est pas installé. Vous pouvez aussi connecter un autre assistant et lui parler dans sa fenêtre.",
        ));
        if ui.button(l.t("Connect AI", "Conectar IA", "Connecter une IA")).clicked() {
            s.ui.wizard = true;
        }
        return;
    }
    let bottom = 92.0;
    egui::ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true).max_height((ui.available_height() - bottom).max(60.0)).show(ui, |ui| {
        if s.chat.messages.is_empty() {
            ui.weak(l.t(
                "Ask for a story, a change of camera or a new look. It uses your own Claude Code account.",
                "Pide una historia, un cambio de cámara o un nuevo aspecto. Usa tu propia cuenta de Claude Code.",
                "Demandez une histoire, un changement de caméra ou une nouvelle apparence. Votre compte Claude Code est utilisé.",
            ));
        }
        for (who, text) in &s.chat.messages {
            let fill = match who {
                Who::User => ACCENT.gamma_multiply(0.35),
                Who::Assistant => DARK,
                Who::Error => Color32::from_rgb(92, 30, 34),
            };
            egui::Frame::new().fill(fill).corner_radius(8.0).inner_margin(8.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(egui::Label::new(text).wrap().selectable(true));
            });
        }
        if s.chat.busy() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.weak(l.t("Working on the film…", "Trabajando en el corto…", "Au travail sur le film…"));
            });
        }
    });
    let edit = ui.add(egui::TextEdit::multiline(&mut s.chat.draft).desired_rows(2).desired_width(f32::INFINITY).return_key(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, egui::Key::Enter)));
    let enter = edit.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
    if ui.add_enabled(!s.chat.busy(), egui::Button::new(l.t("Send", "Enviar", "Envoyer")).fill(ACCENT)).clicked() || enter {
        s.chat.send();
    }
}

/// Calculates where each camera is drawn and paints everything around it.
fn stage(ui: &mut Ui, area: Rect, s: &mut Studio) {
    let l = s.settings.lang;
    let p = s.host.project();
    let aspect = p.width as f32 / p.height as f32;
    let shot = current(s).map(|c| c.1);
    s.views.clear();
    let Some(shot) = shot else {
        ui.painter().rect_filled(area, 0.0, DARK);
        ui.painter().text(area.center(), Align2::CENTER_CENTER, l.t("Write a script on the left,\nor ask your AI assistant for a story", "Escribe un guion a la izquierda\no pide una historia a tu asistente de IA", "Écrivez un scénario à gauche\nou demandez une histoire à votre assistant IA"), FontId::proportional(20.0), Color32::from_gray(150));
        return;
    };
    let fit = |cell: Rect| {
        let size = if cell.width() / cell.height() > aspect { vec2(cell.height() * aspect, cell.height()) } else { vec2(cell.width(), cell.width() / aspect) };
        Rect::from_center_size(cell.center(), size)
    };
    let modal = s.ui.wizard || s.ui.confirm.is_some();
    let takes: Vec<Option<String>> = if s.ui.multi { shot.takes.iter().rev().take(VIEWS).rev().map(|t| Some(t.id.clone())).collect() } else { vec![None] };
    let (cols, rows) = match takes.len() {
        1 => (1, 1),
        2 => (1, 2),
        _ => (2, 2),
    };
    let cell = vec2(area.width() / cols as f32, area.height() / rows as f32);
    let mut choose = None;
    let mut holes = vec![];
    for (i, take) in takes.into_iter().enumerate() {
        let at = area.min + vec2((i % cols) as f32 * cell.x, (i / cols) as f32 * cell.y);
        let r = fit(Rect::from_min_size(at, cell).shrink(if s.ui.multi { 6.0 } else { 0.0 }));
        holes.push(r);
        if let Some(id) = &take {
            let t = shot.takes.iter().find(|t| &t.id == id).unwrap();
            let chosen = shot.take().is_some_and(|c| c.id == *id);
            let resp = ui.interact(r, ui.id().with(id), Sense::click());
            let stroke = if chosen { Stroke::new(3.0, ACCENT) } else if resp.hovered() { Stroke::new(2.0, Color32::WHITE) } else { Stroke::NONE };
            ui.painter().rect_stroke(r, 0.0, stroke, StrokeKind::Inside);
            let text = format!("{} · {}", label(l, t.framing.key()), label(l, t.angle.key()));
            let pos = r.left_bottom() + vec2(8.0, -8.0);
            ui.painter().text(pos + vec2(1.0, 1.0), Align2::LEFT_BOTTOM, &text, FontId::proportional(14.0), Color32::BLACK);
            ui.painter().text(pos, Align2::LEFT_BOTTOM, &text, FontId::proportional(14.0), Color32::WHITE);
            if resp.clicked() && !modal {
                choose = Some(id.clone());
            }
        }
        s.views.push((r, take));
    }
    // Everything that is not film: horizontal bands cut by the images of each row.
    let mut ys: Vec<f32> = holes.iter().flat_map(|r| [r.min.y, r.max.y]).chain([area.min.y, area.max.y]).collect();
    ys.sort_by(f32::total_cmp);
    for y in ys.windows(2).filter(|y| y[1] - y[0] > 0.1) {
        let mut x = area.min.x;
        let mut row: Vec<&Rect> = holes.iter().filter(|r| r.min.y < y[1] - 0.05 && r.max.y > y[0] + 0.05).collect();
        row.sort_by(|a, b| a.min.x.total_cmp(&b.min.x));
        for r in row {
            ui.painter().rect_filled(Rect::from_min_max(egui::pos2(x, y[0]), egui::pos2(r.min.x, y[1])), 0.0, DARK);
            x = r.max.x;
        }
        ui.painter().rect_filled(Rect::from_min_max(egui::pos2(x, y[0]), egui::pos2(area.max.x, y[1])), 0.0, DARK);
    }
    if let Some(take_id) = choose {
        run(s, Command::ChooseTake { shot: shot.id, take_id });
    }
}

fn timeline(ui: &mut Ui, s: &mut Studio) {
    let l = s.settings.lang;
    let total = s.host.project().duration();
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui.button("⏮").clicked() {
            s.go(0.0);
        }
        if ui.add_sized([42.0, 26.0], egui::Button::new(if s.playing { "⏸" } else { "▶" }).fill(ACCENT)).clicked() {
            s.play(!s.playing);
        }
        let clock = |t: f32| format!("{}:{:04.1}", t as u32 / 60, t % 60.0);
        ui.monospace(format!("{} / {}", clock(s.time), clock(total)));
        if let Some((text, bad, at)) = &s.ui.message {
            let age = at.elapsed().as_secs_f32();
            if age < if *bad { 15.0 } else { 7.0 } {
                ui.colored_label(if *bad { Color32::from_rgb(255, 120, 110) } else { Color32::from_rgb(150, 210, 160) }, text);
            }
        }
    });
    let (area, resp) = ui.allocate_exact_size(ui.available_size() - vec2(0.0, 6.0), Sense::click_and_drag());
    let paint = ui.painter_at(area);
    paint.rect_filled(area, 4.0, DARK);
    if total <= 0.0 {
        paint.text(area.center(), Align2::CENTER_CENTER, l.t("The shots will appear here", "Aquí aparecerán las tomas", "Les plans apparaîtront ici"), FontId::proportional(14.0), Color32::from_gray(110));
        return;
    }
    let x = |t: f32| area.min.x + t / total * area.width();
    let now = current(s).map(|c| c.1.id);
    let p = s.host.project();
    let mut t = 0.0;
    let mut last = usize::MAX;
    for (i, shot) in p.shots() {
        let r = Rect::from_min_max(egui::pos2(x(t) + 1.0, area.min.y + 18.0), egui::pos2(x(t + shot.duration) - 1.0, area.min.y + 56.0));
        if last != i {
            last = i;
            let end: f32 = t + p.scenes[i].shots.iter().map(|s| s.duration).sum::<f32>();
            let clip = Rect::from_min_max(egui::pos2(x(t), area.min.y), egui::pos2(x(end) - 4.0, area.min.y + 18.0));
            paint.with_clip_rect(clip).text(clip.min + vec2(4.0, 2.0), Align2::LEFT_TOP, &p.scenes[i].heading, FontId::proportional(11.5), Color32::from_gray(170));
        }
        let fill = if shot.kind == LineKind::Dialogue { Color32::from_rgb(58, 92, 128) } else { Color32::from_rgb(92, 74, 118) };
        paint.rect_filled(r, 4.0, fill);
        if now.as_ref() == Some(&shot.id) {
            paint.rect_stroke(r, 4.0, Stroke::new(2.0, ACCENT), StrokeKind::Inside);
        }
        let inner = paint.with_clip_rect(r.shrink(4.0).intersect(area));
        inner.text(r.min + vec2(6.0, 4.0), Align2::LEFT_TOP, &shot.text, FontId::proportional(12.0), Color32::WHITE);
        if let Some(k) = shot.take() {
            inner.text(r.min + vec2(6.0, 20.0), Align2::LEFT_TOP, label(l, k.framing.key()), FontId::proportional(11.0), Color32::from_white_alpha(150));
        }
        t += shot.duration;
    }
    for a in &p.audio {
        if let Some(t) = p.audio_start(a) {
            let r = Rect::from_min_max(egui::pos2(x(t), area.min.y + 60.0), egui::pos2(area.max.x, area.max.y - 3.0));
            paint.rect_filled(Rect::from_min_size(r.min, vec2(3.0, r.height())), 0.0, Color32::from_rgb(110, 190, 130));
            paint.text(r.min + vec2(6.0, 0.0), Align2::LEFT_TOP, a.path.rsplit(['/', '\\']).next().unwrap_or(""), FontId::proportional(11.0), Color32::from_rgb(150, 220, 165));
        }
    }
    let h = x(s.time);
    paint.line_segment([egui::pos2(h, area.min.y), egui::pos2(h, area.max.y)], Stroke::new(2.0, Color32::WHITE));
    if let Some(q) = resp.interact_pointer_pos().filter(|_| resp.is_pointer_button_down_on() || resp.clicked()) {
        s.go((q.x - area.min.x) / area.width() * total);
    }
}

fn dialogs(ctx: &egui::Context, s: &mut Studio) {
    let l = s.settings.lang;
    if let Some(what) = s.ui.confirm {
        egui::Modal::new("confirm".into()).show(ctx, |ui| {
            ui.heading(l.t("There are unsaved changes", "Hay cambios sin guardar", "Des modifications ne sont pas enregistrées"));
            ui.horizontal(|ui| {
                if ui.button(l.t("Save", "Guardar", "Enregistrer")).clicked() {
                    save(s, false);
                    if !s.host.editor.dirty() {
                        s.ui.confirm = None;
                        go_to(s, what);
                    }
                }
                if ui.button(l.t("Discard them", "Descartarlos", "Les abandonner")).clicked() {
                    s.ui.confirm = None;
                    go_to(s, what);
                }
                if ui.button(l.t("Cancel", "Cancelar", "Annuler")).clicked() {
                    s.ui.confirm = None;
                }
            });
        });
    }
    if s.ui.wizard {
        wizard(ctx, s);
    }
}

fn wizard(ctx: &egui::Context, s: &mut Studio) {
    let l = s.settings.lang;
    let mut found = s.ui.found.take().unwrap_or_else(|| connect::assistants().into_iter().map(|a| { let i = a.installed(); (a, i) }).collect());
    // The ones on this computer go first.
    found.sort_by_key(|f| !f.1);
    let mut close = false;
    egui::Modal::new("wizard".into()).show(ctx, |ui| {
        ui.set_width(500.0);
        ui.heading(l.t("Connect an AI assistant", "Conecta un asistente de IA", "Connectez un assistant IA"));
        ui.label(l.t(
            "The assistant writes the script, designs characters and proposes cameras in this same project. You see every change and can undo it. Animatra also works without AI.",
            "El asistente escribe el guion, diseña personajes y propone cámaras en este mismo proyecto. Ves cada cambio y puedes deshacerlo. Animatra también funciona sin IA.",
            "L'assistant écrit le scénario, dessine les personnages et propose des caméras dans ce même projet. Vous voyez chaque changement et pouvez l'annuler. Animatra fonctionne aussi sans IA.",
        ));
        ui.horizontal(|ui| {
            for (v, name) in Lang::ALL {
                if ui.selectable_label(l == v, name).clicked() {
                    s.settings.lang = v;
                }
            }
        });
        ui.separator();
        egui::Grid::new("assistants").num_columns(3).striped(true).min_col_width(130.0).show(ui, |ui| {
            for (a, installed) in &found {
                ui.label(RichText::new(a.name).strong());
                if *installed {
                    ui.colored_label(Color32::from_rgb(130, 210, 150), l.t("found", "encontrado", "trouvé"));
                } else {
                    ui.weak(l.t("not found", "no encontrado", "introuvable"));
                }
                if ui.add_enabled(*installed, egui::Button::new(l.t("Connect", "Conectar", "Connecter"))).clicked() {
                    let r = std::env::current_exe().map_err(|e| e.to_string()).and_then(|exe| a.connect(&exe));
                    s.ui.wizard_log.push(match r {
                        Ok(m) => format!("✔ {m}"),
                        Err(e) => format!("✖ {e}"),
                    });
                }
                ui.end_row();
            }
        });
        ui.horizontal(|ui| {
            ui.label(l.t("Any other assistant with MCP:", "Cualquier otro asistente con MCP:", "Tout autre assistant avec MCP :"));
            if ui.button(l.t("Copy configuration", "Copiar configuración", "Copier la configuration")).clicked()
                && let Ok(exe) = std::env::current_exe()
            {
                ui.ctx().copy_text(serde_json::to_string_pretty(&connect::generic(&exe)).unwrap());
                s.ui.wizard_log.push(l.t("✔ Copied", "✔ Copiada", "✔ Copiée").into());
            }
        });
        for m in s.ui.wizard_log.iter().rev().take(3).rev() {
            ui.label(m);
        }
        ui.separator();
        if ui.add(egui::Button::new(l.t("Start", "Empezar", "Commencer")).fill(ACCENT)).clicked() {
            close = true;
        }
    });
    s.ui.found = Some(found);
    if close {
        s.ui.wizard = false;
        s.ui.wizard_log.clear();
        s.settings.welcomed = true;
        s.settings.save();
    }
}
