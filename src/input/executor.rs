use std::fmt;
use std::sync::Mutex;

use super::shortcut::Action;

#[derive(Debug, Clone, PartialEq)]
pub struct InputError(pub String);

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "échec de l'exécution de l'action '{}'", self.0)
    }
}

impl std::error::Error for InputError {}

/// Exécuteur d'injection clavier, isolé par plateforme (0 dépendance : outils OS uniquement).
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
        crate::log_info!("action={} injection simulée (hors Windows)", action.name());
        if let Ok(mut guard) = self.executed.lock() {
            guard.push(*action);
        }
        Ok(())
    }
}

#[cfg(target_os = "windows")]
pub struct OsExecutor;

/// Exécuteur Windows 0 dépendance : PowerShell + `keybd_event` (user32) pour les touches,
/// `SendMessage(WM_SYSCOMMAND, SC_MONITORPOWER)` pour éteindre l'écran.
#[cfg(target_os = "windows")]
impl InputExecutor for OsExecutor {
    fn execute(&self, action: &Action) -> Result<(), InputError> {
        match action {
            Action::ScreenOff => return screen_off_windows(),
            _ => {}
        }
        let keys: &[(u8, bool)] = match action {
            Action::MediaPlayPause => &[(0xB3, false)],
            Action::MediaNext => &[(0xB0, false)],
            Action::MediaPrev => &[(0xB1, false)],
            Action::VolumeUp => &[(0xAF, false)],
            Action::VolumeDown => &[(0xAE, false)],
            Action::Mute => &[(0xAD, false)],
            Action::Copy => &[(0x11, true), (0x43, false), (0x11, false)],
            Action::Paste => &[(0x11, true), (0x56, false), (0x11, false)],
            Action::Undo => &[(0x11, true), (0x5A, false), (0x11, false)],
            Action::Find => &[(0x11, true), (0x46, false), (0x11, false)],
            Action::NewTab => &[(0x11, true), (0x54, false), (0x11, false)],
            Action::CloseTab => &[(0x11, true), (0x57, false), (0x11, false)],
            Action::LaserPointer => &[(0x11, true), (0x50, false), (0x11, false)],
            Action::NextSlide => &[(0x22, false)],
            Action::PrevSlide => &[(0x21, false)],
            Action::StartSlideshow => &[(0x74, false)],
            Action::EndSlideshow => &[(0x1B, false)],
            Action::LockSession => &[(0x5B, true), (0x4C, false), (0x5B, false)],
            Action::ScreenOff => unreachable!(),
        };
        send_keys_windows(keys).map_err(|e| InputError(format!("{} ({e})", action.name())))
    }
}

/// Exécute une séquence de touches : (code virtuel, true = modificateur maintenu).
#[cfg(target_os = "windows")]
fn send_keys_windows(keys: &[(u8, bool)]) -> Result<(), String> {
    let mut script = String::from(
        "Add-Type -TypeDefinition 'using System;using System.Runtime.InteropServices;public class K{[DllImport(\"user32.dll\")]public static extern void keybd_event(byte bVk, byte bScan, uint dwFlags, UIntPtr dwExtraInfo);}';",
    );
    for (vk, modifier) in keys {
        if *modifier {
            script.push_str(&format!(
                "[K]::keybd_event({vk},0,0,[UIntPtr]::Zero);Start-Sleep -Milliseconds 60;"
            ));
        } else {
            script.push_str(&format!(
                "[K]::keybd_event({vk},0,0,[UIntPtr]::Zero);Start-Sleep -Milliseconds 60;[K]::keybd_event({vk},0,2,[UIntPtr]::Zero);Start-Sleep -Milliseconds 60;"
            ));
        }
    }
    // relâche les modificateurs restants (sécurité)
    for (vk, modifier) in keys {
        if *modifier {
            script.push_str(&format!("[K]::keybd_event({vk},0,2,[UIntPtr]::Zero);"));
        }
    }
    let status = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("powershell exit {status}"))
    }
}

/// Éteint l'écran via SendMessage(HWND_BROADCAST, WM_SYSCOMMAND, SC_MONITORPOWER, 2).
#[cfg(target_os = "windows")]
fn screen_off_windows() -> Result<(), InputError> {
    let status = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Add-Type -TypeDefinition 'using System;using System.Runtime.InteropServices;public class M{[DllImport(\"user32.dll\")]public static extern int SendMessage(int h,int m,int w,int l);}'; [M]::SendMessage(-1,0x0112,0xF170,2)",
        ])
        .status()
        .map_err(|e| InputError(format!("screen_off ({e})")))?;
    if status.success() {
        Ok(())
    } else {
        Err(InputError(format!("screen_off exit {status}")))
    }
}

pub fn default_executor() -> Box<dyn InputExecutor> {
    #[cfg(target_os = "windows")]
    {
        Box::new(OsExecutor)
    }
    #[cfg(not(target_os = "windows"))]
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
