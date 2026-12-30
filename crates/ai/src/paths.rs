//! Folders of the application. `ANIMATRA_HOME` replaces all of them (portable use and tests).

use std::{env, path::PathBuf};

pub fn home() -> PathBuf {
    env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map_or_else(|| ".".into(), PathBuf::from)
}

/// Base folder where applications keep their settings.
pub fn config_base() -> PathBuf {
    if cfg!(target_os = "macos") {
        home().join("Library/Application Support")
    } else if cfg!(windows) {
        env::var_os("APPDATA").map_or_else(|| home().join("AppData/Roaming"), PathBuf::from)
    } else {
        env::var_os("XDG_CONFIG_HOME").map_or_else(|| home().join(".config"), PathBuf::from)
    }
}

pub fn config() -> PathBuf {
    env::var_os("ANIMATRA_HOME").map_or_else(|| config_base().join("animatra"), PathBuf::from)
}

pub fn library() -> PathBuf {
    config().join("library").join("characters")
}

pub fn autosave() -> PathBuf {
    config().join("autosave.animatra")
}

pub fn link() -> PathBuf {
    config().join("link.json")
}

/// Folder offered for the projects of people who work from the browser.
pub fn projects() -> PathBuf {
    env::var_os("ANIMATRA_HOME").map_or_else(|| home().join("Animatra"), |h| PathBuf::from(h).join("projects"))
}
