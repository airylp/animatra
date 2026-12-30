//! What a project takes on disk, file by file, and removal of what it no longer uses.

use animatra_core::Project;
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

/// Folders that Animatra fills next to the projects.
const OWN: [&str; 2] = ["voices", "audio"];

struct Entry {
    path: PathBuf,
    /// `None` if the project needs it and it is not there.
    bytes: Option<u64>,
    kind: &'static str,
    /// What is said in it, for the voices.
    text: String,
    unused: bool,
    /// Out of use, but undo could still bring it back.
    kept: bool,
}

fn size(path: &Path) -> Option<u64> {
    fs::metadata(path).ok().filter(|m| m.is_file()).map(|m| m.len())
}

fn files_in(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
    v.sort();
    v
}

/// `file` is the saved project, if it is. `videos` is the folder of its exports, `names` how they
/// may be called and `last` the latest one. `undo` are the sounds that undo could need.
pub fn report(p: &Project, file: Option<&Path>, videos: &Path, names: &[String], last: Option<&Path>, undo: &HashSet<String>) -> Value {
    let base = file.and_then(Path::parent).unwrap_or(Path::new(""));
    let mut seen = HashSet::new();
    let mut all: Vec<Entry> = vec![];
    let mut add = |path: PathBuf, kind, text: String, unused, needed| {
        let bytes = size(&path);
        if (bytes.is_some() || needed) && seen.insert(path.clone()) {
            all.push(Entry { path, bytes, kind, text, unused, kept: false });
        }
    };
    if let Some(f) = file {
        add(f.into(), "project", String::new(), false, false);
    }
    let mut exports: Vec<PathBuf> = last.map(Path::to_path_buf).into_iter().collect();
    exports.extend(names.iter().map(|n| videos.join(format!("{n}.mp4"))));
    for v in exports {
        add(v.with_extension("srt"), "subtitles", String::new(), false, false);
        add(v.with_extension("part.mp4"), "partial", String::new(), false, false);
        add(v, "video", String::new(), false, false);
    }
    for a in &p.audio {
        let line = a.shot.as_deref().filter(|_| a.voice || a.speech.is_some()).and_then(|id| p.shot(id));
        let text = line.map_or_else(String::new, |s| match s.character.as_deref().and_then(|c| p.character(c)) {
            Some(c) => format!("{}: {}", c.name, s.text),
            None => s.text.clone(),
        });
        add(base.join(&a.path), if line.is_some() { "voice" } else { "sound" }, text, false, true);
    }
    // Several projects may share the folder: what another one uses is not of this one.
    if let Some(own) = file {
        let (mut others, mut saved) = (HashSet::new(), HashSet::new());
        for f in files_in(base).into_iter().filter(|f| f.extension().is_some_and(|e| e == crate::host::EXT)) {
            let Some(q) = fs::read_to_string(&f).ok().and_then(|t| Project::from_json(&t).ok()) else {
                // Unknown needs: better to say nothing about loose files than to call them unused.
                others.extend(OWN.iter().flat_map(|d| files_in(&base.join(d))));
                continue;
            };
            let set = if f == own { &mut saved } else { &mut others };
            set.extend(q.audio.iter().map(|a| base.join(&a.path)));
        }
        for (dir, kind) in OWN.into_iter().zip(["voice", "sound"]) {
            for f in files_in(&base.join(dir)).into_iter().filter(|f| !others.contains(f)) {
                // The saved version may still need what the unsaved changes left out.
                let unused = !saved.contains(&f);
                add(f, kind, String::new(), unused, false);
            }
        }
        let undo: HashSet<_> = undo.iter().map(|a| base.join(a)).collect();
        for e in all.iter_mut().filter(|e| e.unused && undo.contains(&e.path)) {
            (e.unused, e.kept) = (false, true);
        }
    }

    let mut folders: Vec<(PathBuf, Vec<Entry>)> = vec![];
    for e in all {
        let dir = e.path.parent().unwrap_or(Path::new("")).to_path_buf();
        match folders.iter_mut().find(|(d, _)| *d == dir) {
            Some((_, v)) => v.push(e),
            None => folders.push((dir, vec![e])),
        }
    }
    let sum = |v: &[Entry]| v.iter().filter_map(|e| e.bytes).sum::<u64>();
    let list: Vec<_> = folders
        .iter()
        .map(|(dir, v)| {
            let inside = dir.strip_prefix(base).ok().filter(|d| file.is_some() && !d.as_os_str().is_empty());
            json!({
                "name": inside.unwrap_or(dir).to_string_lossy(), "main": file.is_some() && dir == base, "bytes": sum(v),
                "files": v.iter().map(|e| json!({
                    "name": e.path.file_name().map(|n| n.to_string_lossy()), "bytes": e.bytes, "kind": e.kind, "text": e.text, "unused": e.unused, "kept": e.kept,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({"saved": file.is_some(), "bytes": folders.iter().map(|(_, v)| sum(v)).sum::<u64>(), "folders": list})
}

/// Deletes the files of `wanted` («folder/name») that `report` still gives as unused, and nothing
/// else. Returns how many and their bytes.
pub fn clean(report: &Value, base: &Path, wanted: &[String]) -> Result<(u64, u64), String> {
    let (mut count, mut bytes) = (0, 0);
    for folder in report["folders"].as_array().into_iter().flatten() {
        let Some(dir) = OWN.into_iter().find(|d| folder["name"] == *d) else { continue };
        for f in folder["files"].as_array().into_iter().flatten().filter(|f| f["unused"] == true) {
            let Some(name) = f["name"].as_str().filter(|n| wanted.contains(&format!("{dir}/{n}"))) else { continue };
            fs::remove_file(base.join(dir).join(name)).map_err(|e| format!("{name}: {e}"))?;
            count += 1;
            bytes += f["bytes"].as_u64().unwrap_or(0);
        }
    }
    Ok((count, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use animatra_core::{Editor, command::Command};

    #[test]
    fn only_what_belongs_to_the_project_is_counted() {
        let dir = crate::host::temp("files");
        for d in OWN {
            fs::create_dir_all(dir.join(d)).unwrap();
        }
        let project = |sounds: &[&str]| {
            let mut e = Editor::new(Project::default());
            for s in sounds {
                e.run(Command::AddAudio { path: (*s).into(), shot: None, start: 0.0, gain: None, voice: false, mouth: String::new() }).unwrap();
            }
            e.project().clone()
        };
        let p = project(&["audio/mine.wav", "audio/lost.wav"]);
        let file = dir.join("film.animatra");
        fs::write(&file, p.to_json()).unwrap();
        fs::write(dir.join("other.animatra"), project(&["audio/theirs.wav"]).to_json()).unwrap();
        for (f, n) in [("audio/mine.wav", 10), ("audio/theirs.wav", 100), ("voices/old.wav", 1000), ("Film.mp4", 10_000), ("Other.mp4", 100_000), ("notes.txt", 5)] {
            fs::write(dir.join(f), vec![0; n]).unwrap();
        }
        let r = report(&p, Some(&file), &dir, &["Film".into()], None, &HashSet::new());
        let text = r.to_string();
        assert_eq!(r["bytes"], 11_010 + p.to_json().len());
        assert!(!text.contains("theirs") && !text.contains("Other") && !text.contains("notes"));
        let find = |n: &str| r["folders"].as_array().unwrap().iter().flat_map(|f| f["files"].as_array().unwrap()).find(|f| f["name"] == n).unwrap().clone();
        assert!(find("lost.wav")["bytes"].is_null());
        assert!(find("old.wav")["unused"] == true && find("mine.wav")["unused"] == false);

        let new = report(&Project::default(), None, &dir, &["New".into()], None, &HashSet::new());
        assert!(new["saved"] == false && new["bytes"] == 0);

        // What undo needs stays, and only what was asked for is deleted.
        fs::write(dir.join("audio/undone.wav"), "x").unwrap();
        fs::write(dir.join("audio/new.wav"), "x").unwrap();
        let r = report(&p, Some(&file), &dir, &["Film".into()], None, &["audio/undone.wav".to_owned()].into());
        let wanted = ["voices/old.wav", "audio/undone.wav", "audio/mine.wav", "audio/theirs.wav", "/Film.mp4", "audio/../notes.txt"].map(String::from);
        assert_eq!(clean(&r, &dir, &wanted), Ok((1, 1000)));
        assert!(!dir.join("voices/old.wav").exists());
        for f in ["audio/undone.wav", "audio/new.wav", "audio/mine.wav", "audio/theirs.wav", "Film.mp4", "notes.txt"] {
            assert!(dir.join(f).exists(), "{f}");
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
