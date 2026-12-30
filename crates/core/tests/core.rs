use animatra_core::*;
use animatra_core::{eval, script, shots};

const KITE: &str = include_str!("../../../examples/the-kite.txt");

fn film() -> Editor {
    let mut e = Editor::default();
    e.run(Command::WriteScript { script: KITE.into() }).unwrap();
    e
}

#[test]
fn script_becomes_scenes_characters_and_shots() {
    let e = film();
    let p = e.project();
    assert_eq!(p.scenes.len(), 2);
    assert_eq!(p.scenes[1].time, DayTime::Sunset);
    let names: Vec<_> = p.characters.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Ana", "Leo"]);
    let (ana, leo) = (&p.characters[0].design, &p.characters[1].design);
    assert_eq!((ana.hair, ana.hair_color.as_str(), ana.outfit), (Hair::Long, "#c8402f", Outfit::Dress));
    assert_eq!(ana.top_color, "#f2c230");
    assert_eq!((leo.accessory, leo.top_color.as_str()), (Accessory::Glasses, "#4f9d5b"));
    let s = &p.scenes[0].shots;
    assert_eq!((s[0].moves[0].clip, s[0].moves[0].to.is_some()), (Clip::Run, true));
    assert_eq!((s[2].emotion, s[3].moves[0].clip), (Emotion::Surprised, Clip::Point));
    assert!(p.shots().all(|(_, s)| s.takes.len() == 3 && s.take().is_some()));
}

#[test]
fn spanish_scripts_work_too() {
    let mut e = Editor::default();
    let s = "INT. COCINA - NOCHE\n\nDoña Inés camina hacia Tomás.\n\nDOÑA INÉS\n(enojada)\n¿Quién se comió el pan?\n\nTOMÁS\n¡Yo no fui!\n\nTomás (un gato gris con bufanda roja) salta.";
    e.run(Command::WriteScript { script: s.into() }).unwrap();
    let p = e.project();
    assert_eq!((p.scenes[0].place, p.scenes[0].time), (Place::Room, DayTime::Night));
    assert_eq!(p.characters[0].id, "dona-ines");
    let t = &p.character("tomas").unwrap().design;
    assert_eq!((t.species, t.skin.as_str(), t.accessory, t.accessory_color.as_str()), (Species::Cat, "#9a9aa3", Accessory::Scarf, "#c8402f"));
    assert_eq!(p.scenes[0].shots[1].emotion, Emotion::Angry);
}

#[test]
fn rewriting_the_script_keeps_the_work_done() {
    let mut e = film();
    let id = e.project().scenes[0].shots[1].id.clone();
    e.run(Command::ChooseTake { shot: id.clone(), take_id: "take-3".into() }).unwrap();
    e.run(Command::UpdateShot { shot: id.clone(), duration: Some(7.0), emotion: None }).unwrap();
    e.run(Command::WriteScript { script: KITE.replace("Do you want to hold it?", "Take it.") }).unwrap();
    let s = e.project().shot(&id).unwrap();
    assert_eq!((s.chosen.as_str(), s.duration), ("take-3", 7.0));
    let ids: std::collections::HashSet<_> = e.project().shots().map(|(_, s)| &s.id).collect();
    assert_eq!(ids.len(), e.project().shots().count());
}

#[test]
fn undo_redo_and_failed_commands() {
    let mut e = film();
    let before = e.project().clone();
    let bad: Command = serde_json::from_str(r##"{"command":"update_character","character":"ana","design":{"hair_color":"red"}}"##).unwrap();
    assert!(e.run(bad).is_err());
    assert_eq!(e.project(), &before);
    let ok: Command = serde_json::from_str(r##"{"command":"update_character","character":"ana","design":{"hair_color":"#112233"}}"##).unwrap();
    e.run(ok).unwrap();
    assert_ne!(e.project(), &before);
    assert!(e.undo());
    assert_eq!(e.project(), &before);
    assert!(e.redo());
    assert_eq!(e.project().character("ana").unwrap().design.hair_color, "#112233");
}

#[test]
fn every_camera_is_valid_and_sees_the_subject() {
    let mut e = film();
    let shot = e.project().scenes[0].shots[1].id.clone();
    let mid = e.project().shot_start(&shot).unwrap() + 1.0;
    for &framing in Framing::ALL {
        for &angle in Angle::ALL {
            for &relation in Relation::ALL {
                for &movement in Movement::ALL {
                    let take = Take { framing, angle, relation, movement, ..Default::default() };
                    e.run(Command::AddTake { shot: shot.clone(), take, choose: true }).unwrap();
                    let f = evaluate(e.project(), mid).unwrap();
                    let c = f.camera;
                    let d: f32 = (0..3).map(|i| (c.eye[i] - c.target[i]).powi(2)).sum::<f32>().sqrt();
                    assert!(d.is_finite() && d > 0.2 && c.eye[1] > 0.0, "{framing:?} {angle:?} {relation:?} {movement:?}: {c:?}");
                    e.undo();
                }
            }
        }
    }
}

#[test]
fn evaluation_is_deterministic_and_covers_the_film() {
    let e = film();
    let p = e.project();
    let n = (p.duration() * p.fps as f32) as u32;
    for i in 0..=n {
        let t = i as f32 / p.fps as f32;
        assert_eq!(evaluate(p, t), evaluate(p, t));
        assert!(evaluate(p, t).unwrap().actors.len() == 2);
    }
    assert_eq!(evaluate(&Project::default(), 1.0), None);
}

#[test]
fn recommended_takes_respect_the_axis() {
    assert_eq!(eval::axis_jumps(film().project()), vec![]);
}

#[test]
fn catalog_covers_every_option() {
    let keys: Vec<&str> = Framing::ALL.iter().map(|v| v.key()).chain(Angle::ALL.iter().map(|v| v.key())).chain(Relation::ALL.iter().map(|v| v.key())).chain(Movement::ALL.iter().map(|v| v.key())).collect();
    assert_eq!(keys.len(), shots::CATALOG.len());
    assert!(keys.iter().all(|k| shots::name(k, 1) != "?"));
}

#[test]
fn projects_survive_saving() {
    let e = film();
    assert_eq!(&Project::from_json(&e.project().to_json()).unwrap(), e.project());
    assert!(Project::from_json(r#"{"format": 9}"#).is_err());
}

#[test]
fn library_never_writes_outside_its_folder() {
    let dir = std::env::temp_dir().join(format!("animatra-lib-{}", std::process::id()));
    let lib = library::Library::new(&dir);
    let mut c = film().project().characters[0].clone();
    c.name = "../../Evil Ana".into();
    let path = lib.save(&c).unwrap();
    assert_eq!(path.parent().unwrap(), dir);
    assert_eq!(lib.get("evil-ana").unwrap().design, c.design);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn parser_edge_cases() {
    use script::Element::*;
    assert_eq!(script::parse("BOOM!\n\nHello."), vec![Action("BOOM!".into()), Action("Hello.".into())]);
    assert_eq!(script::parse(""), vec![]);
    assert_eq!(script::sentences("Hi. A (b. c) d! 3.5 m"), ["Hi.", "A (b. c) d!", "3.5 m"]);
}

#[test]
fn a_character_presented_with_a_title_is_not_duplicated() {
    let mut e = Editor::default();
    e.run(Command::WriteScript { script: include_str!("../../../examples/el-gato-y-el-robot.txt").into() }).unwrap();
    let names: Vec<_> = e.project().characters.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Milo", "Beto", "Doña Luz"]);
    assert_eq!(e.project().scenes[1].actors.len(), 2);
}

#[test]
fn dragging_a_control_is_one_undo_step() {
    let mut e = film();
    let id = e.project().scenes[0].shots[0].id.clone();
    let before = e.project().clone();
    for d in [3.0, 3.5, 4.0] {
        e.run_grouped(Command::UpdateShot { shot: id.clone(), duration: Some(d), emotion: None }, "duration").unwrap();
    }
    e.undo();
    assert_eq!(e.project(), &before);
}

#[test]
fn every_reason_of_the_rules_is_translated() {
    for t in film().project().shots().flat_map(|(_, s)| &s.takes) {
        assert_ne!(shots::reason(&t.reason, 1), t.reason);
    }
}

#[test]
fn who_stays_seated_does_not_stand_up_at_each_cut() {
    let mut e = film();
    for shot in ["shot-1", "shot-2", "shot-3"] {
        e.run(Command::SetAction { shot: shot.into(), character: "leo".into(), clip: Clip::Sit, to: None }).unwrap();
    }
    let p = e.project();
    let lift = |t: f32| eval::evaluate(p, t).unwrap().actors.iter().find(|a| a.character == "leo").unwrap().pose.lift;
    for shot in ["shot-1", "shot-2", "shot-3"] {
        assert!(lift(p.shot_start(shot).unwrap() + 0.01) < -0.2, "{shot}");
    }
}

#[test]
fn generated_voices_follow_the_script() {
    use std::collections::HashMap;
    let mut e = Editor::new(Project::default());
    e.run(Command::WriteScript { script: "INT. SALA - NOCHE\n\nMichi (un gato) saluda a Tuercas (un robot).\n\nMICHI\n¿Hola? ¿Estás dormido?\n\nTUERCAS\nSin energía.".into() }).unwrap();
    let voices: Vec<Voice> = e.project().characters.iter().map(|c| c.voice.clone().unwrap()).collect();
    assert!(voices[0].speaker <= 5 && voices[1].speaker > 5 && voices[1].effect == VoiceEffect::Robot);
    let make = |p: &Project| -> HashMap<String, (String, String)> { voice::lines(p, "x").into_iter().map(|w| (w.key, ("a.wav".into(), "09".repeat(30)))).collect() };
    let lines = voice::lines(e.project(), "x");
    assert_eq!((lines.len(), lines[0].lang), (2, "es"));

    let (undo, ready) = (e.can_undo(), make(e.project()));
    assert!(e.amend(|p| voice::settle(p, &lines, &ready, false)));
    let shot = lines[0].shot.clone();
    // 3 s of sound, plus the silences around it.
    assert_eq!((e.project().shot(&shot).unwrap().duration, e.can_undo()), (3.5, undo));
    assert!(voice::mouth(e.project(), &shot, 0.2).unwrap() > 0.99);
    assert!(!e.amend(|p| voice::settle(p, &lines, &ready, false)));
    assert!(e.run(Command::RemoveAudio { audio: format!("voice-{shot}") }).is_err());

    // A chosen duration is respected; another voice is another line.
    e.run(Command::UpdateShot { shot: shot.clone(), duration: Some(6.0), emotion: None }).unwrap();
    e.run(Command::UpdateCharacter { character: "michi".into(), name: None, approved: None, design: None, voice: Some(serde_json::json!({"pitch": 0.9})) }).unwrap();
    let (again, ready) = (voice::lines(e.project(), "x"), make(e.project()));
    assert!(again[0].key != lines[0].key && again[1].key == lines[1].key);
    e.amend(|p| voice::settle(p, &again, &ready, false));
    assert_eq!((e.project().shot(&shot).unwrap().duration, e.project().audio.len()), (6.0, 2));

    // A recorded voice takes the place of the generated one.
    e.run(Command::AddAudio { path: "me.wav".into(), shot: Some(shot.clone()), start: 0.0, gain: None, voice: true, mouth: "5".into() }).unwrap();
    let rest = voice::lines(e.project(), "x");
    e.amend(|p| voice::settle(p, &rest, &ready, false));
    assert_eq!(e.project().audio.iter().filter(|a| a.shot.as_ref() == Some(&shot)).count(), 1);
    e.run(Command::SetVoices { on: false }).unwrap();
    e.amend(|p| voice::settle(p, &[], &ready, false));
    assert_eq!(e.project().audio.len(), 1);
    assert_eq!((text::language("The cat walks to the park."), text::language("Le chat marche dans la rue avec une fille.")), ("en", "fr"));
}
