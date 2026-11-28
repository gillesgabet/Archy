use std::sync::Mutex;

use thiserror::Error;

use super::shortcut::Action;

#[derive(Debug, Error)]
pub enum InputError {
    #[error("échec de l'exécution de l'action '{0}'")]
    Execution(String),
}

/// Exécuteur d'injection clavier, isolé par plateforme.
pub trait InputExecutor: Send + Sync {
    fn execute(&self, action: &Action) -> Result<(), InputError>;
}

/// Exécuteur d'enregistrement : utilisé hors Windows (simulation) et dans les tests.
pub struct RecordingExecutor {
    pub executed: Mutex<Vec<Action>>,
}

impl RecordingExecutor {
    pub fn new() -> Self {
        RecordingExecutor {
            executed: Mutex::new(Vec::new()),
        }
    }

    pub fn recorded(&self) -> Vec<Action> {
        match self.executed.lock() {
            Ok(guard) => guard.clone(),
            Err(_) => Vec::new(),
        }
    }
}

impl Default for RecordingExecutor {
    fn default() -> Self {
        Self::new()
    }
}

impl InputExecutor for RecordingExecutor {
    fn execute(&self, action: &Action) -> Result<(), InputError> {
        tracing::info!(action = action.name(), "injection simulée (hors Windows)");
        if let Ok(mut guard) = self.executed.lock() {
            guard.push(*action);
        }
        Ok(())
    }
}

#[cfg(windows)]
pub struct EnigoExecutor;

#[cfg(windows)]
impl InputExecutor for EnigoExecutor {
    fn execute(&self, action: &Action) -> Result<(), InputError> {
        use enigo::{Direction, Enigo, Key, Keyboard, Settings};
        let mut enigo = Enigo::new(&Settings::default())
            .map_err(|_| InputError::Execution(action.name().into()))?;
        let result = match action {
            Action::MediaPlayPause => enigo.key(Key::MediaPlayPause, Direction::Click),
            Action::MediaNext => enigo.key(Key::MediaNextTrack, Direction::Click),
            Action::MediaPrev => enigo.key(Key::MediaPrevTrack, Direction::Click),
            Action::VolumeUp => enigo.key(Key::VolumeUp, Direction::Click),
            Action::VolumeDown => enigo.key(Key::VolumeDown, Direction::Click),
            Action::Mute => enigo.key(Key::VolumeMute, Direction::Click),
            Action::Copy => chord(&mut enigo, Key::Control, Key::Unicode('c')),
            Action::Paste => chord(&mut enigo, Key::Control, Key::Unicode('v')),
            Action::Undo => chord(&mut enigo, Key::Control, Key::Unicode('z')),
            Action::Find => chord(&mut enigo, Key::Control, Key::Unicode('f')),
            Action::NewTab => chord(&mut enigo, Key::Control, Key::Unicode('t')),
            Action::CloseTab => chord(&mut enigo, Key::Control, Key::Unicode('w')),
            Action::NextSlide => enigo.key(Key::PageDown, Direction::Click),
            Action::PrevSlide => enigo.key(Key::PageUp, Direction::Click),
            Action::StartSlideshow => enigo.key(Key::F5, Direction::Click),
            Action::EndSlideshow => enigo.key(Key::Escape, Direction::Click),
            Action::LaserPointer => chord(&mut enigo, Key::Control, Key::Unicode('p')),
            Action::LockSession => chord(&mut enigo, Key::Meta, Key::Unicode('l')),
            Action::ScreenOff => return screen_off_windows(),
        };
        result.map_err(|_| InputError::Execution(action.name().into()))
    }
}

#[cfg(windows)]
fn chord(
    enigo: &mut enigo::Enigo,
    modifier: enigo::Key,
    key: enigo::Key,
) -> Result<(), enigo::InputError> {
    use enigo::{Direction, Keyboard};
    enigo.key(modifier, Direction::Press)?;
    enigo.key(key, Direction::Click)?;
    enigo.key(modifier, Direction::Release)?;
    Ok(())
}

/// Éteint l'écran via SendMessage(WM_SYSCOMMAND, SC_MONITORPOWER) — action sûre whitelistée.
#[cfg(windows)]
fn screen_off_windows() -> Result<(), InputError> {
    let status = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Add-Type -TypeDefinition 'using System;using System.Runtime.InteropServices;public class M{[DllImport(\"user32.dll\")]public static extern int SendMessage(int h,int m,int w,int l);}'; [M]::SendMessage(-1,0x0112,0xF170,2)",
        ])
        .status()
        .map_err(|_| InputError::Execution(Action::ScreenOff.name().into()))?;
    if status.success() {
        Ok(())
    } else {
        Err(InputError::Execution(Action::ScreenOff.name().into()))
    }
}

pub fn default_executor() -> Box<dyn InputExecutor> {
    #[cfg(windows)]
    {
        Box::new(EnigoExecutor)
    }
    #[cfg(not(windows))]
    {
        Box::new(RecordingExecutor::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recording_executor_enregistre_les_actions() {
        let exec = RecordingExecutor::new();
        assert!(exec.execute(&Action::MediaPlayPause).is_ok());
        assert!(exec.execute(&Action::LockSession).is_ok());
        assert_eq!(
            exec.recorded(),
            vec![Action::MediaPlayPause, Action::LockSession]
        );
    }
}
