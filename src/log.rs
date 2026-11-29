//! Journalisation interne (std uniquement) — remplace tracing.
//! Niveau lu dans `ARCHY_LOG` (error|warn|info|debug, défaut info). Sortie stderr horodatée UTC.

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::timeutil::{iso_utc, now_unix};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Error = 0,
    Warn = 1,
    Info = 2,
    Debug = 3,
}

impl Level {
    fn parse(s: &str) -> Option<Level> {
        match s.to_ascii_lowercase().as_str() {
            "error" => Some(Level::Error),
            "warn" => Some(Level::Warn),
            "info" => Some(Level::Info),
            "debug" => Some(Level::Debug),
            _ => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Level::Error => "ERROR",
            Level::Warn => "WARN",
            Level::Info => "INFO",
            Level::Debug => "DEBUG",
        }
    }
}

static CURRENT: AtomicUsize = AtomicUsize::new(Level::Info as usize);

pub fn init_from_env() {
    let level = std::env::var("ARCHY_LOG")
        .ok()
        .and_then(|v| Level::parse(&v))
        .unwrap_or(Level::Info);
    CURRENT.store(level as usize, Ordering::Relaxed);
}

pub fn set_level(level: Level) {
    CURRENT.store(level as usize, Ordering::Relaxed);
}

pub fn log(level: Level, args: std::fmt::Arguments<'_>) {
    if (level as usize) <= CURRENT.load(Ordering::Relaxed) {
        eprintln!("{} {:5} {}", iso_utc(now_unix()), level.label(), args);
    }
}

#[macro_export]
macro_rules! log_error {
    ($($arg:tt)*) => { $crate::log::log($crate::log::Level::Error, format_args!($($arg)*)) };
}

#[macro_export]
macro_rules! log_warn {
    ($($arg:tt)*) => { $crate::log::log($crate::log::Level::Warn, format_args!($($arg)*)) };
}

#[macro_export]
macro_rules! log_info {
    ($($arg:tt)*) => { $crate::log::log($crate::log::Level::Info, format_args!($($arg)*)) };
}

#[macro_export]
macro_rules! log_debug {
    ($($arg:tt)*) => { $crate::log::log($crate::log::Level::Debug, format_args!($($arg)*)) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_parse() {
        assert_eq!(Level::parse("INFO"), Some(Level::Info));
        assert_eq!(Level::parse("warn"), Some(Level::Warn));
        assert_eq!(Level::parse("nope"), None);
    }

    #[test]
    fn log_ne_panique_pas() {
        set_level(Level::Debug);
        log(Level::Info, format_args!("test {}", 42));
        set_level(Level::Info);
    }
}
