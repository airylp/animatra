//! What an assistant can do. The editing tools are the commands of the core, with the same names.

use animatra_core::*;
use serde_json::{Map, Value, json};

/// Tools that change the project, in the order of the [`Command`] enum.
pub const EDITS: [&str; 21] = [
    "set_title", "set_style", "set_format", "write_script", "add_character", "update_character", "remove_character", "import_character", "set_scene",
    "place_actor", "remove_actor", "update_shot", "set_action", "add_take", "update_take", "choose_take", "remove_take", "add_audio", "update_audio", "remove_audio", "set_voices",
];

fn keys<T: Copy>(all: &[T], key: fn(T) -> &'static str) -> Value {
    json!({"type": "string", "enum": all.iter().map(|v| key(*v)).collect::<Vec<_>>()})
}

fn text(d: &str) -> Value {
    json!({"type": "string", "description": d})
}

fn number(d: &str) -> Value {
    json!({"type": "number", "description": d})
}

/// Fields ending in `*` are required.
fn tool(name: &str, description: &str, read_only: bool, fields: Vec<(&str, Value)>) -> Value {
    let (mut props, mut required) = (Map::new(), vec![]);
    for (k, v) in fields {
        let key = k.trim_end_matches('*');
        if key != k {
            required.push(key.to_owned());
        }
        props.insert(key.into(), v);
    }
    json!({
        "name": name,
        "description": description,
        "inputSchema": {"type": "object", "properties": props, "required": required, "additionalProperties": false},
        "annotations": {"readOnlyHint": read_only, "destructiveHint": false, "openWorldHint": false},
    })
}

fn design() -> Value {
    let color = || text("#rrggbb");
    json!({
        "type": "object",
        "description": "Only the fields to change",
        "additionalProperties": false,
        "properties": {
            "species": keys(Species::ALL, Species::key),
            "height": number("0.5 to 1.4; adult 1.0, child about 0.7"),
            "build": number("0.6 thin to 1.6 stout"),
            "head": number("0.7 to 1.6; children look better around 1.25"),
            "skin": color(), "hair": keys(Hair::ALL, Hair::key), "hair_color": color(), "eye_color": color(),
            "outfit": keys(Outfit::ALL, Outfit::key), "top_color": color(), "bottom_color": color(), "shoe_color": color(),
            "accessory": keys(Accessory::ALL, Accessory::key), "accessory_color": color(),
        }
    })
}

fn voice() -> Value {
    json!({
        "type": "object",
        "description": "Generated voice of the character; only the fields to change",
        "additionalProperties": false,
        "properties": {
            "speaker": {"type": "integer", "minimum": 1, "maximum": 10, "description": "1 to 5 are higher (women, children), 6 to 10 lower (men)"},
            "pitch": number("0.6 deep to 1.6 high; 1 natural, 1.2 for a child or a small animal"),
            "speed": number("0.6 to 1.6; 1 natural"),
            "effect": keys(VoiceEffect::ALL, VoiceEffect::key),
        }
    })
}

fn camera(required: bool) -> Vec<(&'static str, Value)> {
    vec![
        (if required { "framing*" } else { "framing" }, keys(Framing::ALL, Framing::key)),
        ("angle", keys(Angle::ALL, Angle::key)),
        ("relation", keys(Relation::ALL, Relation::key)),
        ("movement", keys(Movement::ALL, Movement::key)),
        ("subject", text("Id of the main character of the image")),
        ("reason", text("Why this shot helps the story; the user reads it")),
    ]
}

pub fn list() -> Vec<Value> {
    let shot = || text("Id of the shot, such as shot-3");
    let take = || text("Id of the take, such as take-1");
    let who = || text("Id of the character");
    let with = |mut a: Vec<(&'static str, Value)>, b: Vec<(&'static str, Value)>| {
        a.extend(b);
        a
    };
    vec![
        tool("get_project", "Current project: script, characters, scenes, shots, takes, sounds and warnings.", true, vec![]),
        tool("get_shot_catalog", "Reference catalog of framings, angles, relations and camera movements, and what each one is for.", true, vec![]),
        tool("write_script", "Replaces the whole screenplay and rebuilds scenes and shots. New characters get a proposed look taken from their description. Shots whose line did not change keep their work.", false, vec![("script*", text("Screenplay in plain text"))]),
        tool("set_title", "Changes the title of the film.", false, vec![("title*", text("Title"))]),
        tool("set_style", "Changes the visual style of the whole film.", false, vec![("style*", keys(Style::ALL, Style::key))]),
        tool("set_format", "Changes the size and speed of the video. 1920×1080 for YouTube, 1080×1920 for Shorts.", false, vec![("width*", json!({"type": "integer"})), ("height*", json!({"type": "integer"})), ("fps*", json!({"type": "integer"}))]),
        tool("add_character", "Adds a character that is not in the script yet. The look is proposed from the description; `design` adjusts it.", false, vec![("name*", text("Name")), ("description", text("Look and personality")), ("design", design())]),
        tool("update_character", "Changes the look or the name of a character.", false, vec![("character*", who()), ("name", text("New name")), ("approved", json!({"type": "boolean", "description": "True only when the user accepts the proposal"})), ("design", design()), ("voice", voice())]),
        tool("remove_character", "Removes a character from the project.", false, vec![("character*", who())]),
        tool("set_scene", "Changes the set or the time of day of a scene.", false, vec![("scene*", text("Id of the scene")), ("place", keys(Place::ALL, Place::key)), ("time", keys(DayTime::ALL, DayTime::key))]),
        tool("place_actor", "Places an actor where the scene starts. x goes from left (-) to right (+), z towards the camera (+). Meters.", false, vec![("scene*", text("Id of the scene")), ("character*", who()), ("x*", number("-12 to 12; 1.7 is a good distance between two people")), ("z*", number("-8 to 8; usually near 0")), ("facing", number("Degrees: 0 looks at the audience, 90 to the right, -90 to the left"))]),
        tool("remove_actor", "Takes an actor out of a scene.", false, vec![("scene*", text("Id of the scene")), ("character*", who())]),
        tool("update_shot", "Changes how long a shot lasts or its emotion.", false, vec![("shot*", shot()), ("duration", number("Seconds")), ("emotion", keys(Emotion::ALL, Emotion::key))]),
        tool("set_action", "Sets what an actor does during a shot. With `to`, it moves there.", false, vec![("shot*", shot()), ("character*", who()), ("clip*", keys(Clip::ALL, Clip::key)), ("to", json!({"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2, "description": "Destination [x, z] in meters"}))]),
        tool("add_take", "Adds a virtual camera to a shot.", false, with(vec![("shot*", shot())], with(camera(true), vec![("choose", json!({"type": "boolean", "description": "Use it in the film (true by default)"}))]))),
        tool("update_take", "Adjusts a take.", false, vec![("shot*", shot()), ("take_id*", take()), ("changes*", {
            let p: Map<String, Value> = camera(false).into_iter().map(|(k, v)| (k.into(), v)).collect();
            json!({"type": "object", "properties": p, "additionalProperties": false})
        })]),
        tool("choose_take", "Chooses the take that the film uses for a shot.", false, vec![("shot*", shot()), ("take_id*", take())]),
        tool("remove_take", "Deletes a take.", false, vec![("shot*", shot()), ("take_id*", take())]),
        tool("add_audio", "Adds a recorded voice, music or effect from a file on this computer.", false, vec![("path*", text("Path to a wav, mp3, ogg, m4a or flac file")), ("shot", text("If given, the sound follows this shot")), ("start", number("Seconds from the start of the shot, or of the film")), ("gain", number("1 is the original volume; background music around 0.25")), ("voice", json!({"type": "boolean", "description": "True if it is the recorded line of the shot: it replaces the generated voice and moves the mouth"}))]),
        tool("update_audio", "Changes when a sound starts or its volume.", false, vec![("audio*", text("Sound id, e.g. audio-1")), ("start", number("Seconds from the start of the shot, or of the film")), ("gain", number("1 is the original volume"))]),
        tool("set_voices", "Turns on or off the generated voices of the film. When on (the default), every line of dialogue without a recorded voice is said by the voice of its character, and it is made again by itself after each change.", false, vec![("on*", json!({"type": "boolean"}))]),
        tool("remove_audio", "Removes a sound from the film.", false, vec![("audio*", text("Id of the audio"))]),
        tool("undo", "Undoes the last change, whoever made it.", false, vec![]),
        tool("redo", "Redoes the last change undone.", false, vec![]),
        tool("storyboard", "Returns one small image of every shot with its chosen take, or only of the given shots. The quickest way to review the film: prefer it over several render_frame calls.", true, vec![("shots", json!({"type": "array", "items": {"type": "string"}, "description": "Shot ids; all if missing"}))]),
        tool("render_frame", "Draws one frame and returns the image, to check how it looks. Give a time, or a shot and optionally a take.", true, vec![("time", number("Second of the film")), ("shot", shot()), ("take_id", take())]),
        tool("compare_takes", "Returns one image of each take of a shot, to choose between them.", true, vec![("shot*", shot())]),
        tool("seek", "Shows a moment of the film to the user in the application.", false, vec![("time", number("Second of the film")), ("shot", shot()), ("play", json!({"type": "boolean", "description": "Start playing from there"}))]),
        tool("library_list", "Characters saved in the local library, shared by all projects.", true, vec![]),
        tool("library_save", "Saves a character of the project to the local library.", false, vec![("character*", who())]),
        tool("library_use", "Brings a character from the library, or gives its look to one of the project.", false, vec![("id*", text("Id in the library")), ("replace", text("Id of the project character that takes this look"))]),
        tool("new_project", "Starts an empty project. The current one must be saved first.", false, vec![("title*", text("Title"))]),
        tool("open_project", "Opens a .animatra project. The current one must be saved first.", false, vec![("path*", text("Path"))]),
        tool("save_project", "Saves the project. The path is needed only the first time.", false, vec![("path", text("Path ending in .animatra"))]),
        tool("export_video", "Starts exporting the film to MP4, with an .srt next to it. It takes a while: check it with export_status.", false, vec![("path*", text("Path ending in .mp4"))]),
        tool("export_status", "Progress of the export.", true, vec![]),
    ]
}
