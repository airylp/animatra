//! Engine-independent core of Animatra.
//!
//! Everything that defines a film lives here: project, script, characters, shots and timeline.
//! [`eval::evaluate`] turns a project and a time into a plain description of what must be drawn,
//! so any renderer can be plugged in. Every edit is a [`command::Command`], shared by the
//! interface and by AI assistants.

pub mod command;
pub mod design;
pub mod direct;
pub mod eval;
pub mod library;
pub mod model;
pub mod script;
pub mod shots;
pub mod text;
pub mod voice;

pub use command::{Command, Editor};
pub use eval::{Frame, evaluate};
pub use model::*;
