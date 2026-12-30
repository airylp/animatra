//! Language of the interface and other settings of the user.

use animatra_ai::paths;
use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    En,
    Es,
    Fr,
}

impl Lang {
    pub const ALL: [(Lang, &'static str); 3] = [(Lang::En, "English"), (Lang::Es, "Español"), (Lang::Fr, "Français")];

    pub fn system() -> Self {
        let v = ["ANIMATRA_LANG", "LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default();
        match v.get(..2) {
            Some("es") => Lang::Es,
            Some("fr") => Lang::Fr,
            _ => Lang::En,
        }
    }

    pub fn t(self, en: &'static str, es: &'static str, fr: &'static str) -> &'static str {
        [en, es, fr][self as usize]
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: Lang,
    /// The connection wizard has already been shown.
    pub welcomed: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { lang: Lang::system(), welcomed: false }
    }
}

impl Settings {
    pub fn load() -> Self {
        fs::read_to_string(paths::config().join("settings.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save(&self) {
        let _ = fs::create_dir_all(paths::config());
        let _ = fs::write(paths::config().join("settings.json"), serde_json::to_string_pretty(self).unwrap());
    }
}
