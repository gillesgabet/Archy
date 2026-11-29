"""Adaptateurs externes (météo, agenda, tâches, IA) : une classe par source, aucune logique métier.

HTTP via archy.httpclient (stdlib). Clés API lues dans des variables d'environnement uniquement.
"""

import json
import os
import tomllib
from urllib.parse import urlencode

from . import httpclient, log
from .timeutil import now_unix, parse_ics_dt


class IntegrationError(Exception):
    pass


# ---------------------------------------------------------------- météo

WMO = {
    0: "ciel dégagé", 1: "plutôt dégagé", 2: "partiellement nuageux", 3: "couvert",
    45: "brouillard", 48: "brouillard",
    51: "bruine", 53: "bruine", 55: "bruine", 56: "bruine", 57: "bruine",
    61: "pluie", 63: "pluie", 65: "pluie", 66: "pluie", 67: "pluie",
    71: "neige", 73: "neige", 75: "neige", 77: "neige",
    80: "averses", 81: "averses", 82: "averses", 85: "averses de neige", 86: "averses de neige",
    95: "orage", 96: "orage avec grêle", 99: "orage avec grêle",
}


def wmo_summary(code):
    return WMO.get(int(code), "inconnu")


def parse_open_meteo(provider, body):
    """Parse une réponse Open-Meteo (fonction pure, testable hors réseau)."""
    try:
        data = json.loads(body)
        c = data["current"]
        report = {
            "provider": provider,
            "observed_at": str(c.get("time", "")),
            "temperature_c": float(c["temperature_2m"]),
            "feels_like_c": float(c["apparent_temperature"]),
            "humidity_percent": float(c["relative_humidity_2m"]),
            "wind_speed_kmh": float(c["wind_speed_10m"]),
            "precipitation_mm": float(c["precipitation"]),
            "weather_code": int(c["weather_code"]),
        }
        report["summary"] = wmo_summary(report["weather_code"])
        return report
    except (ValueError, KeyError, TypeError) as e:
        raise IntegrationError(f"réponse invalide de '{provider}': {e}")


class StaticWeatherProvider:
    name = "static"

    def current(self):
        from .timeutil import iso_utc

        return {
            "provider": self.name,
            "observed_at": iso_utc(now_unix()),
            "temperature_c": 21.5,
            "feels_like_c": 20.8,
            "humidity_percent": 55.0,
            "wind_speed_kmh": 12.0,
            "precipitation_mm": 0.0,
            "weather_code": 2,
            "summary": wmo_summary(2),
        }


class OpenMeteoProvider:
    """Open-Meteo (https://open-meteo.com), sans clé API. Appel sortant uniquement."""

    name = "open-meteo"

    def __init__(self, latitude, longitude, timeout=10):
        self.latitude = latitude
        self.longitude = longitude
        self.timeout = timeout

    def current(self):
        query = urlencode({
            "latitude": self.latitude,
            "longitude": self.longitude,
            "current": "temperature_2m,apparent_temperature,relative_humidity_2m,precipitation,weather_code,wind_speed_10m",
            "timezone": "auto",
        })
        url = f"https://api.open-meteo.com/v1/forecast?{query}"
        try:
            body = httpclient.http_request("GET", url, timeout=self.timeout)
        except httpclient.HttpError as e:
            raise IntegrationError(f"intégration '{self.name}' indisponible: {e}")
        return parse_open_meteo(self.name, body)


def build_weather(cfg):
    if not cfg.get("enabled", False):
        return None
    provider = cfg.get("provider", "open-meteo")
    if provider == "static":
        return StaticWeatherProvider()
    if provider == "open-meteo":
        lat, lon = cfg.get("latitude"), cfg.get("longitude")
        if lat is not None and lon is not None:
            return OpenMeteoProvider(lat, lon)
    return None


# ---------------------------------------------------------------- agenda

def parse_ics(ics, now, within_days):
    """Parse ICS : dépliage des lignes, VEVENT, filtre « à venir », tri chronologique."""
    unfolded = []
    for line in ics.splitlines():
        if line.startswith((" ", "\t")):
            if unfolded:
                unfolded[-1] += line.lstrip(" \t")
        else:
            unfolded.append(line.rstrip("\r"))
    horizon = now + within_days * 86400
    events, current = [], None
    for line in unfolded:
        if line == "BEGIN:VEVENT":
            current = {}
        elif line == "END:VEVENT":
            if current is not None:
                ev = _build_event(current, now, horizon)
                if ev:
                    events.append(ev)
            current = None
        elif current is not None and ":" in line:
            key, value = line.split(":", 1)
            current[key.split(";")[0].upper()] = value
    events.sort(key=lambda e: e["start"])
    return events


def _build_event(props, now, horizon):
    start = parse_ics_dt(props.get("DTSTART", ""))
    if start is None:
        return None
    end = parse_ics_dt(props.get("DTEND", "")) if props.get("DTEND") else None
    start_iso, start_unix = start
    end_unix = end[1] if end else start_unix
    if end_unix < now or start_unix > horizon:
        return None
    return {
        "summary": props.get("SUMMARY", "(sans titre)"),
        "start": start_iso,
        "end": end[0] if end else None,
        "location": props.get("LOCATION"),
    }


class IcsAgendaProvider:
    def __init__(self, path):
        self.path = path

    def next_events(self, days):
        try:
            with open(self.path, encoding="utf-8") as f:
                content = f.read()
        except OSError as e:
            raise IntegrationError(f"lecture de {self.path}: {e}")
        return parse_ics(content, now_unix(), days)


def build_agenda(cfg):
    if not cfg.get("enabled", False):
        return None
    path = cfg.get("ics_path")
    return IcsAgendaProvider(path) if path else None


# ---------------------------------------------------------------- tâches

def parse_tasks(content, source):
    try:
        data = tomllib.loads(content)
    except tomllib.TOMLDecodeError as e:
        raise IntegrationError(f"réponse invalide de '{source}': {e}")
    tasks = []
    for item in data.get("tasks", []):
        if "title" not in item:
            raise IntegrationError(f"réponse invalide de '{source}': tasks[].title absent")
        tasks.append({
            "title": str(item["title"]),
            "done": bool(item.get("done", False)),
            "due": item.get("due"),
        })
    return tasks


class TomlTasksProvider:
    def __init__(self, path):
        self.path = path

    def list(self):
        try:
            with open(self.path, encoding="utf-8") as f:
                content = f.read()
        except OSError as e:
            raise IntegrationError(f"lecture de {self.path}: {e}")
        return parse_tasks(content, self.path)


def build_tasks(cfg):
    if not cfg.get("enabled", False):
        return None
    path = cfg.get("path")
    return TomlTasksProvider(path) if path else None


# ---------------------------------------------------------------- assistant

def parse_chat_reply(body):
    """Parse une réponse « chat completions » (fonction pure, testable hors réseau)."""
    try:
        data = json.loads(body)
        return str(data["choices"][0]["message"]["content"])
    except (ValueError, KeyError, IndexError, TypeError) as e:
        raise IntegrationError(f"réponse invalide de 'assistant': {e}")


class StubAssistant:
    name = "stub"

    def ask(self, prompt):
        return f"[assistant stub] {prompt[:500]}"


class HttpAssistant:
    """Relais « chat completions » compatible OpenAI. Clé API via variable d'environnement uniquement."""

    name = "openai-compatible"

    def __init__(self, endpoint, model, api_key_env, timeout=30):
        self.endpoint = endpoint
        self.model = model
        self.timeout = timeout
        key = os.environ.get(api_key_env, "").strip()
        self.api_key = key or None
        if not self.api_key:
            log.warn(f"env={api_key_env} clé API assistant absente de l'environnement")

    def ask(self, prompt):
        if not self.api_key:
            raise IntegrationError(
                "intégration désactivée ou non configurée (clé API absente de l'environnement ?)"
            )
        body = {
            "model": self.model,
            "messages": [{"role": "user", "content": prompt}],
            "max_tokens": 512,
        }
        try:
            resp = httpclient.post_json(
                self.endpoint, body,
                headers={"Authorization": f"Bearer {self.api_key}"},
                timeout=self.timeout,
            )
        except httpclient.HttpError as e:
            raise IntegrationError(f"intégration '{self.name}' indisponible: {e}")
        return parse_chat_reply(resp)


def build_assistant(cfg):
    if not cfg.get("enabled", False):
        return None
    provider = cfg.get("provider", "stub")
    if provider == "stub":
        return StubAssistant()
    if provider == "openai-compatible":
        endpoint = cfg.get("endpoint")
        if not endpoint:
            return None
        return HttpAssistant(
            endpoint,
            cfg.get("model", "mistral-small-latest"),
            cfg.get("api_key_env", "ARCHY_ASSIST_API_KEY"),
            cfg.get("timeout_secs", 30),
        )
    return None


def build_integrations(cfg):
    return {
        "weather": build_weather(cfg.get("weather", {})),
        "agenda": build_agenda(cfg.get("agenda", {})),
        "tasks": build_tasks(cfg.get("tasks", {})),
        "assistant": build_assistant(cfg.get("assistant", {})),
    }
