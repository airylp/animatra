//! Reference catalog of shots and the rules that recommend them when no AI is connected.

use crate::model::*;

pub struct Reference {
    /// Category: framing, angle, relation or movement.
    pub group: &'static str,
    pub key: &'static str,
    /// Names in English, Spanish and French.
    pub name: [&'static str; 3],
    pub shows: &'static str,
    pub use_for: &'static str,
}

const fn r(group: &'static str, key: &'static str, name: [&'static str; 3], shows: &'static str, use_for: &'static str) -> Reference {
    Reference { group, key, name, shows, use_for }
}

pub const CATALOG: &[Reference] = &[
    r("framing", "extreme_wide", ["Extreme wide", "Gran plano general", "Plan très large"], "The place; characters are small", "Opening a scene, loneliness, scale"),
    r("framing", "wide", ["Wide", "Plano general", "Plan large"], "Characters with plenty of space around", "Showing where everybody is, group action"),
    r("framing", "full", ["Full", "Plano entero", "Plan en pied"], "One character from head to toe", "Walking, dancing, body language"),
    r("framing", "american", ["American", "Plano americano", "Plan américain"], "From the knees up", "Gestures with the arms, confrontation"),
    r("framing", "medium", ["Medium", "Plano medio", "Plan taille"], "From the waist up", "Ordinary conversation"),
    r("framing", "close_up", ["Close-up", "Primer plano", "Gros plan"], "The face", "Emotion, an important line"),
    r("framing", "extreme_close_up", ["Extreme close-up", "Primerísimo primer plano", "Très gros plan"], "Eyes and mouth", "Tension, a revelation"),
    r("angle", "eye_level", ["Eye level", "Normal", "Hauteur des yeux"], "Camera at the height of the eyes", "Neutral default"),
    r("angle", "high", ["High angle", "Picado", "Plongée"], "Camera looks down", "Weakness, sadness, overview"),
    r("angle", "low", ["Low angle", "Contrapicado", "Contre-plongée"], "Camera looks up", "Power, threat, triumph"),
    r("angle", "overhead", ["Overhead", "Cenital", "Zénithal"], "Straight down", "Patterns, being trapped, choreography"),
    r("angle", "worm_eye", ["Worm's eye", "Nadir", "Contre-plongée totale"], "From the floor, looking up", "Giants, vertigo"),
    r("angle", "dutch", ["Dutch angle", "Holandés", "Plan débullé"], "Tilted horizon", "Unease, madness, comedy"),
    r("relation", "single", ["Single", "Individual", "Seul"], "One character", "Focus on who speaks or acts"),
    r("relation", "over_shoulder", ["Over the shoulder", "Sobre el hombro", "Par-dessus l'épaule"], "The subject, past the shoulder of the other", "Dialogue; shot and reverse shot"),
    r("relation", "two_shot", ["Two-shot", "Dos personajes", "Plan à deux"], "Both characters", "Relationship, arrivals, comedy"),
    r("relation", "pov", ["Point of view", "Subjetiva", "Caméra subjective"], "What the other character sees", "Discovery, identification"),
    r("movement", "fixed", ["Fixed", "Fija", "Fixe"], "No movement", "Calm, comedy, clear action"),
    r("movement", "pan", ["Pan", "Paneo", "Panoramique"], "Turns sideways", "Revealing the place"),
    r("movement", "tilt", ["Tilt", "Cabeceo", "Panoramique vertical"], "Turns up", "Introducing a character, height"),
    r("movement", "tracking", ["Tracking", "Travelling", "Travelling latéral"], "Moves along with the subject", "Walking and running"),
    r("movement", "push_in", ["Push in", "Acercamiento", "Travelling avant"], "Moves closer slowly", "Rising emotion, a decision"),
    r("movement", "pull_out", ["Pull out", "Alejamiento", "Travelling arrière"], "Moves away slowly", "Endings, loneliness"),
    r("movement", "orbit", ["Orbit", "Órbita", "Orbite"], "Circles the subject", "Triumph, dance, love"),
    r("movement", "crane", ["Crane", "Grúa", "Grue"], "Rises while looking at the subject", "Openings and endings"),
    r("movement", "handheld", ["Handheld", "Cámara en mano", "Caméra portée"], "Slight natural shake", "Fear, chases, urgency"),
];

/// Localized name of a catalog entry (0 English, 1 Spanish, 2 French).
pub fn name(key: &str, lang: usize) -> &'static str {
    CATALOG.iter().find(|r| r.key == key).map_or("?", |r| r.name[lang.min(2)])
}

fn take(n: usize, framing: Framing, angle: Angle, relation: Relation, movement: Movement, reason: &str) -> Take {
    Take { id: format!("take-{n}"), framing, angle, relation, movement, subject: None, reason: reason.into(), author: Author::Rules }
}

/// Three takes of the same moment, best first.
/// `index` is the position in the scene, `others` the number of other actors.
pub fn recommend(shot: &Shot, index: usize, last: bool, others: usize) -> Vec<Take> {
    use {Angle as A, Framing as F, Movement as M, Relation as R};
    let clip = shot.moves.iter().find(|m| Some(&m.character) == shot.character.as_ref()).map(|m| m.clip);
    let pair = if others > 0 { R::TwoShot } else { R::Single };
    let strong = matches!(shot.emotion, Emotion::Angry | Emotion::Surprised | Emotion::Scared | Emotion::Sad);

    let first = if index == 0 {
        take(1, F::Wide, A::Eye, pair, M::PushIn, "Opens the scene: shows where everybody is")
    } else if last && shot.kind == LineKind::Action {
        take(1, F::ExtremeWide, A::High, pair, M::Crane, "Closes the scene by leaving the characters")
    } else if matches!(clip, Some(Clip::Walk | Clip::Run)) {
        take(1, F::Full, A::Eye, R::Single, M::Tracking, "Follows the movement with the whole body in frame")
    } else if matches!(clip, Some(Clip::Jump | Clip::Cheer | Clip::Dance)) {
        take(1, F::Full, A::Low, R::Single, M::Fixed, "A big gesture needs the whole body; the low angle adds energy")
    } else if shot.kind == LineKind::Dialogue && strong {
        take(1, F::CloseUp, if shot.emotion == Emotion::Sad { A::High } else { A::Eye }, R::Single, M::PushIn, "Strong emotion: the face matters most")
    } else if shot.kind == LineKind::Dialogue && others > 0 && index % 3 != 2 {
        take(1, F::Medium, A::Eye, R::OverShoulder, M::Fixed, "Conversation: shot and reverse shot")
    } else if shot.kind == LineKind::Dialogue {
        take(1, F::CloseUp, A::Eye, R::Single, M::Fixed, "Moves closer as the conversation advances")
    } else {
        take(1, F::American, A::Eye, R::Single, M::Fixed, "Shows the gesture and the expression")
    };

    let (mut b, mut c) = if shot.kind == LineKind::Dialogue {
        (
            take(2, F::CloseUp, A::Eye, R::Single, M::PushIn, "Alternative: closer, more intimate"),
            take(3, F::Full, A::Eye, pair, M::Fixed, "Safety shot: both characters, useful to cut away"),
        )
    } else {
        (
            take(2, F::Medium, A::Low, R::Single, M::Handheld, "Alternative: closer, with more energy"),
            take(3, F::Wide, A::Eye, pair, M::Fixed, "Safety shot: the whole action"),
        )
    };
    let same = |a: &Take, b: &Take| (a.framing, a.relation) == (b.framing, b.relation);
    if same(&first, &b) {
        b.framing = Framing::Medium;
        b.movement = Movement::Orbit;
        b.reason = "Alternative: a little wider, circling".into();
    }
    if same(&first, &c) {
        c.framing = Framing::Full;
        c.angle = Angle::High;
    }
    vec![first, b, c]
}

/// Reasons given by the rules, in English, Spanish and French.
pub const REASONS: [[&str; 3]; 13] = [
    ["Opens the scene: shows where everybody is", "Abre la escena: muestra dónde está cada quien", "Ouvre la scène : montre où se trouve chacun"],
    ["Closes the scene by leaving the characters", "Cierra la escena alejándose de los personajes", "Ferme la scène en quittant les personnages"],
    ["Follows the movement with the whole body in frame", "Sigue el movimiento con todo el cuerpo en cuadro", "Suit le mouvement avec le corps entier dans le cadre"],
    ["A big gesture needs the whole body; the low angle adds energy", "Un gesto grande pide todo el cuerpo; el contrapicado da energía", "Un grand geste demande tout le corps ; la contre-plongée donne de l'énergie"],
    ["Strong emotion: the face matters most", "Emoción fuerte: lo que importa es el rostro", "Émotion forte : le visage compte avant tout"],
    ["Conversation: shot and reverse shot", "Conversación: plano y contraplano", "Conversation : champ et contrechamp"],
    ["Moves closer as the conversation advances", "Se acerca conforme avanza la conversación", "Se rapproche à mesure que la conversation avance"],
    ["Shows the gesture and the expression", "Muestra el gesto y la expresión", "Montre le geste et l'expression"],
    ["Alternative: closer, more intimate", "Alternativa: más cerca, más íntima", "Alternative : plus près, plus intime"],
    ["Safety shot: both characters, useful to cut away", "Toma de seguridad: ambos personajes, útil para cortar", "Plan de sécurité : les deux personnages, utile au montage"],
    ["Alternative: closer, with more energy", "Alternativa: más cerca y con más energía", "Alternative : plus près, avec plus d'énergie"],
    ["Safety shot: the whole action", "Toma de seguridad: toda la acción", "Plan de sécurité : toute l'action"],
    ["Alternative: a little wider, circling", "Alternativa: un poco más abierta, girando", "Alternative : un peu plus large, en orbite"],
];

/// A reason in the language of the interface. Those written by people or assistants stay as they are.
pub fn reason(text: &str, lang: usize) -> &str {
    REASONS.iter().find(|r| r[0] == text).map_or(text, |r| r[lang.min(2)])
}
