"""Injection clavier : liste blanche stricte + exécuteur isolé par plateforme (stdlib uniquement).

Windows : PowerShell + keybd_event (user32) / SendMessage(SC_MONITORPOWER).
Ailleurs : simulation journalisée (RecordingExecutor, aussi utilisé dans les tests).
"""

import os
import subprocess
import sys
import threading

from . import log


class InputError(Exception):
    pass


class Action:
    _ALL = [
        "media_play_pause", "media_next", "media_prev", "volume_up", "volume_down", "mute",
        "copy", "paste", "undo", "find", "new_tab", "close_tab",
        "next_slide", "prev_slide", "start_slideshow", "end_slideshow", "laser_pointer",
        "lock_session", "screen_off",
    ]

    def __init__(self, name):
        self.name = name

    @classmethod
    def from_name(cls, name):
        return cls(name) if name in cls._ALL else None

    def __eq__(self, other):
        return isinstance(other, Action) and self.name == other.name

    def __hash__(self):
        return hash(self.name)

    def __repr__(self):
        return f"Action({self.name})"


class Shortcut:
    def __init__(self, id, profile, action):
        self.id = id
        self.profile = profile
        self.action = action

    def to_json(self):
        return {"id": self.id, "profile": self.profile, "action": self.action.name}


class Whitelist:
    """Le client ne peut envoyer qu'une clé (id) déclarée ici, jamais une combinaison en clair."""

    def __init__(self, shortcut_configs):
        self._shortcuts = {}
        for sc in shortcut_configs:
            action = Action.from_name(sc.get("action", ""))
            if action is not None:
                self._shortcuts[sc["id"]] = Shortcut(sc["id"], sc.get("profile", ""), action)

    def get(self, id):
        return self._shortcuts.get(id)

    def all(self):
        return sorted(self._shortcuts.values(), key=lambda s: (s.profile, s.id))

    def to_json(self):
        return {"shortcuts": [s.to_json() for s in self.all()]}

    def __len__(self):
        return len(self._shortcuts)


class InputExecutor:
    def execute(self, action):
        raise NotImplementedError


class RecordingExecutor(InputExecutor):
    """Hors Windows (simulation) et dans les tests."""

    def __init__(self):
        self.executed = []
        self._lock = threading.Lock()

    def execute(self, action):
        log.info(f"action={action.name} injection simulée (hors Windows)")
        with self._lock:
            self.executed.append(action)
        return None

    def recorded(self):
        with self._lock:
            return list(self.executed)


# Codes virtuels Windows (user32 keybd_event)
_VK = {
    "media_play_pause": [0xB3], "media_next": [0xB0], "media_prev": [0xB1],
    "volume_up": [0xAF], "volume_down": [0xAE], "mute": [0xAD],
    "copy": [0x11, 0x43], "paste": [0x11, 0x56], "undo": [0x11, 0x5A], "find": [0x11, 0x46],
    "new_tab": [0x11, 0x54], "close_tab": [0x11, 0x57], "laser_pointer": [0x11, 0x50],
    "next_slide": [0x22], "prev_slide": [0x21], "start_slideshow": [0x74], "end_slideshow": [0x1B],
    "lock_session": [0x5B, 0x4C],
}
_MODIFIERS = {0x11, 0x5B}  # VK_CONTROL, VK_LWIN


class OsExecutor(InputExecutor):
    """Windows, 0 dépendance : PowerShell + user32."""

    def execute(self, action):
        if action.name == "screen_off":
            return self._screen_off()
        vks = _VK[action.name]
        script = (
            "Add-Type -TypeDefinition 'using System;using System.Runtime.InteropServices;"
            "public class K{[DllImport(\"user32.dll\")]public static extern void keybd_event("
            "byte bVk, byte bScan, uint dwFlags, UIntPtr dwExtraInfo);}';"
        )
        for vk in vks:
            if vk in _MODIFIERS:
                script += f"[K]::keybd_event({vk},0,0,[UIntPtr]::Zero);Start-Sleep -Milliseconds 60;"
            else:
                script += (
                    f"[K]::keybd_event({vk},0,0,[UIntPtr]::Zero);Start-Sleep -Milliseconds 60;"
                    f"[K]::keybd_event({vk},0,2,[UIntPtr]::Zero);Start-Sleep -Milliseconds 60;"
                )
        for vk in vks:
            if vk in _MODIFIERS:
                script += f"[K]::keybd_event({vk},0,2,[UIntPtr]::Zero);"
        proc = subprocess.run(
            ["powershell", "-NoProfile", "-Command", script],
            capture_output=True, text=True,
        )
        if proc.returncode != 0:
            raise InputError(f"{action.name} (powershell exit {proc.returncode})")
        return None

    def _screen_off(self):
        script = (
            "Add-Type -TypeDefinition 'using System;using System.Runtime.InteropServices;"
            "public class M{[DllImport(\"user32.dll\")]public static extern int SendMessage("
            "int h,int m,int w,int l);}'; [M]::SendMessage(-1,0x0112,0xF170,2)"
        )
        proc = subprocess.run(
            ["powershell", "-NoProfile", "-Command", script], capture_output=True, text=True
        )
        if proc.returncode != 0:
            raise InputError(f"screen_off (powershell exit {proc.returncode})")
        return None


def default_executor():
    if sys.platform == "win32":
        return OsExecutor()
    return RecordingExecutor()
