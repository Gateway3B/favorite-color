//! Screens and shared UI.
//!
//! Layout: one directory per feature, plus `shell` for the parts that wrap
//! every screen. A directory's `mod.rs` re-exports its public components, and
//! this file re-exports the directories, so `app.rs` can import every screen
//! from one place and a feature can be deleted by removing one directory and
//! one line.

mod auth;

mod duel;

mod groups;

mod results;

mod scope;

mod settings;

pub mod shared;

mod shell;

mod updates;

mod vote;

pub use auth::*;
pub use duel::*;
pub use groups::*;
pub use results::*;
pub use scope::*;
pub use settings::*;
pub use shell::*;
pub use updates::*;
pub use vote::*;
