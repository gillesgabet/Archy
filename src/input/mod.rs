//! Injection clavier : isolée, dépend uniquement de la liste blanche validée par le serveur.

pub mod executor;
pub mod shortcut;

#[cfg(windows)]
pub use executor::EnigoExecutor;
pub use executor::{default_executor, InputError, InputExecutor, RecordingExecutor};
pub use shortcut::{Action, Shortcut, Whitelist};
