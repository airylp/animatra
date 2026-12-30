//! Local library of characters: one JSON file each, shared by all projects.

use crate::model::Character;
use crate::text::slug;
use std::{fs, path::PathBuf};

#[derive(Clone, Debug)]
pub struct Library {
    pub dir: PathBuf,
}

impl Library {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn list(&self) -> Vec<Character> {
        let mut v: Vec<Character> = fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| serde_json::from_str::<Character>(&fs::read_to_string(e.path()).ok()?).ok())
            .filter(|c| c.design.check().is_ok())
            .collect();
        v.sort_by(|a, b| a.name.cmp(&b.name));
        v
    }

    pub fn save(&self, c: &Character) -> Result<PathBuf, String> {
        c.design.check()?;
        fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        // The id is rebuilt so that it can never point outside the folder.
        let c = Character { id: slug(&c.name), approved: true, ..c.clone() };
        let path = self.dir.join(format!("{}.json", c.id));
        fs::write(&path, serde_json::to_string_pretty(&c).unwrap()).map_err(|e| e.to_string())?;
        Ok(path)
    }

    pub fn get(&self, id: &str) -> Option<Character> {
        self.list().into_iter().find(|c| c.id == id)
    }
}
