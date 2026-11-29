"""Configuration TOML (tomllib, stdlib) + validation. Aucune dépendance externe."""

import os
import tomllib


class ConfigError(Exception):
    pass


def _req(d, path):
    cur = d
    for part in path.split("."):
        if not isinstance(cur, dict) or part not in cur:
            raise ConfigError(f"champ requis manquant: {path}")
        cur = cur[part]
    return cur


def _opt(d, path, default=None):
    try:
        return _req(d, path)
    except ConfigError:
        return default


def load(path):
    try:
        with open(path, "rb") as f:
            raw = tomllib.load(f)
    except OSError as e:
        raise ConfigError(f"lecture du fichier de configuration {path}: {e}")
    except tomllib.TOMLDecodeError as e:
        raise ConfigError(f"TOML invalide: {e}")
    return from_dict(raw)


def from_str(content):
    raw = tomllib.loads(content)
    return from_dict(raw)


def from_dict(d):
    cfg = {
        "server": {
            "listen_ip": _req(d, "server.listen_ip"),
            "port": _req(d, "server.port"),
            "token": _req(d, "server.token"),
            "web_dir": _opt(d, "server.web_dir", "web"),
        },
        "collector": {
            "interval_secs": _req(d, "collector.interval_secs"),
            "ring_buffer_hours": _opt(d, "collector.ring_buffer_hours", 24),
        },
        "modules": {k: _opt(d, f"modules.{k}", True) for k in
                    ("cpu", "ram", "gpu", "disk", "temperature", "network", "battery", "process")},
        "input": {"shortcuts": _opt(d, "input.shortcuts", [])},
        "alerts": _opt(d, "alerts", []),
        "integrations": {
            "weather": _opt(d, "integrations.weather", {}),
            "agenda": _opt(d, "integrations.agenda", {}),
            "tasks": _opt(d, "integrations.tasks", {}),
            "assistant": _opt(d, "integrations.assistant", {}),
        },
    }
    validate(cfg)
    return cfg


def validate(cfg):
    import ipaddress

    from .input import Action

    ip_raw = cfg["server"]["listen_ip"]
    try:
        ip = ipaddress.ip_address(ip_raw)
    except ValueError:
        raise ConfigError(f"IP d'écoute invalide ou wildcard interdite (0.0.0.0 / ::): {ip_raw}")
    if ip.is_unspecified:
        raise ConfigError(f"IP d'écoute invalide ou wildcard interdite (0.0.0.0 / ::): {ip_raw}")
    if cfg["server"]["port"] == 0:
        raise ConfigError(f"port invalide: {cfg['server']['port']}")
    if not str(cfg["server"]["token"]).strip():
        raise ConfigError("jeton d'authentification vide")
    if cfg["collector"]["interval_secs"] < 1:
        raise ConfigError(f"interval_secs doit être >= 1 (valeur: {cfg['collector']['interval_secs']})")
    if cfg["collector"]["ring_buffer_hours"] < 1:
        raise ConfigError(
            f"ring_buffer_hours doit être >= 1 (valeur: {cfg['collector']['ring_buffer_hours']})"
        )
    ids = set()
    for sc in cfg["input"]["shortcuts"]:
        sid = sc.get("id", "")
        if not str(sid).strip() or sid in ids:
            raise ConfigError(f"raccourci '{sid}': id vide ou doublon")
        ids.add(sid)
        if not str(sc.get("profile", "")).strip():
            raise ConfigError(f"raccourci '{sid}': profil vide")
        if Action.from_name(sc.get("action", "")) is None:
            raise ConfigError(f"raccourci '{sid}': action inconnue '{sc.get('action')}'")
    for alert in cfg["alerts"]:
        metric = alert.get("metric", "")
        if not str(metric).strip():
            raise ConfigError("alerte: metric vide")
        if alert.get("for_secs", 0) < 1:
            raise ConfigError(f"alerte sur '{metric}': for_secs doit être >= 1")
        gt = alert.get("gt")
        if gt is None or gt != gt or gt in (float("inf"), float("-inf")):
            raise ConfigError(f"alerte sur '{metric}': seuil gt non fini")
        shortcut = alert.get("shortcut")
        if shortcut is not None and shortcut not in ids:
            raise ConfigError(
                f"alerte sur '{metric}': raccourci '{shortcut}' non déclaré dans [input.shortcuts]"
            )
    _validate_integrations(cfg["integrations"])


def _validate_integrations(integ):
    w = integ["weather"]
    if w.get("enabled", False):
        provider = w.get("provider", "open-meteo")
        if provider == "open-meteo":
            lat, lon = w.get("latitude"), w.get("longitude")
            if lat is None or lon is None:
                raise ConfigError("intégration 'weather': paramètre 'latitude/longitude' requis quand enabled=true")
            if not (-90.0 <= lat <= 90.0) or not (-180.0 <= lon <= 180.0):
                raise ConfigError("intégration 'weather': paramètre 'latitude/longitude' invalide (hors plage)")
        elif provider != "static":
            raise ConfigError(f"intégration 'weather': fournisseur inconnu '{provider}'")
    a = integ["agenda"]
    if a.get("enabled", False) and not str(a.get("ics_path") or "").strip():
        raise ConfigError("intégration 'agenda': paramètre 'ics_path' requis quand enabled=true")
    t = integ["tasks"]
    if t.get("enabled", False) and not str(t.get("path") or "").strip():
        raise ConfigError("intégration 'tasks': paramètre 'path' requis quand enabled=true")
    s = integ["assistant"]
    if s.get("enabled", False):
        provider = s.get("provider", "stub")
        if provider == "openai-compatible":
            for param in ("endpoint", "api_key_env"):
                if not str(s.get(param) or "").strip():
                    raise ConfigError(f"intégration 'assistant': paramètre '{param}' requis quand enabled=true")
        elif provider != "stub":
            raise ConfigError(f"intégration 'assistant': fournisseur inconnu '{provider}'")
        if s.get("max_prompt_chars", 2000) < 1:
            raise ConfigError("intégration 'assistant': paramètre 'max_prompt_chars' invalide (doit être >= 1)")
        if s.get("timeout_secs", 30) < 1:
            raise ConfigError("intégration 'assistant': paramètre 'timeout_secs' invalide (doit être >= 1)")
