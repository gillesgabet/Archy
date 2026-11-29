"""Journalisation interne (stdlib) — niveaux via ARCHY_LOG (error|warn|info|debug)."""

import os
import sys
import time

_LEVELS = {"error": 0, "warn": 1, "info": 2, "debug": 3}
_current = _LEVELS["info"]


def init_from_env():
    global _current
    _current = _LEVELS.get(os.environ.get("ARCHY_LOG", "info").lower(), _LEVELS["info"])


def set_level(name):
    global _current
    _current = _LEVELS[name]


def _iso_utc(ts):
    import datetime

    return datetime.datetime.fromtimestamp(ts, datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def log(level, msg):
    if _LEVELS[level] <= _current:
        print(f"{_iso_utc(time.time())} {level.upper():5} {msg}", file=sys.stderr, flush=True)


def error(msg):
    log("error", msg)


def warn(msg):
    log("warn", msg)


def info(msg):
    log("info", msg)


def debug(msg):
    log("debug", msg)
