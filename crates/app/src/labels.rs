//! Names of every option of a project, shared by the window and the web page.

use crate::lang::Lang;
use animatra_core::{shots, *};
use serde_json::{Value, json};

/// Names of the options in the language of the user; the shots take theirs from the catalog.
pub fn label(l: Lang, key: &str) -> &str {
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
        "radio" => e("Radio", "Radio", "Radio"),
        "giant" => e("Giant", "Gigante", "Géant"),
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

/// All the options, for the web page.
pub fn options() -> Value {
    fn list<T: Copy>(all: &[T], key: fn(T) -> &'static str) -> Value {
        all.iter()
            .map(|v| {
                let k = key(*v);
                let hint = shots::CATALOG.iter().find(|r| r.key == k).map(|r| format!("{}. {}", r.shows, r.use_for));
                json!({"key": k, "names": Lang::ALL.map(|(l, _)| label(l, k)), "hint": hint})
            })
            .collect()
    }
    json!({
        "style": list(Style::ALL, Style::key), "species": list(Species::ALL, Species::key), "hair": list(Hair::ALL, Hair::key),
        "outfit": list(Outfit::ALL, Outfit::key), "accessory": list(Accessory::ALL, Accessory::key), "place": list(Place::ALL, Place::key),
        "effect": list(VoiceEffect::ALL, VoiceEffect::key), "time": list(DayTime::ALL, DayTime::key), "emotion": list(Emotion::ALL, Emotion::key), "clip": list(Clip::ALL, Clip::key),
        "framing": list(Framing::ALL, Framing::key), "angle": list(Angle::ALL, Angle::key), "relation": list(Relation::ALL, Relation::key),
        "movement": list(Movement::ALL, Movement::key),
    })
}
