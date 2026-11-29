//! Injection clavier : isolée, dépend uniquement de la liste blanche validée par le serveur.
//! 0 dépendance : sous Windows, injection via outils OS (PowerShell + user32) ; ailleurs, simulation.

pub mod executor;
pub mod shortcut;

#[cfg(target_os = "windows")]
pub use executor::OsExecutor;
pub use executor::{default_executor, InputError, InputExecutor, RecordingExecutor};
pub use shortcut::{Action, Shortcut, Whitelist};
