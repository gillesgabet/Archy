"""Serveur HTTP interne (stdlib http.server) : routeur + auth par jeton sur TOUTES les routes."""

import hmac
import json
import os
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlsplit

from . import log
from .alerts import run_alerts


def tokens_equal(a, b):
    """Comparaison en temps constant (hmac stdlib)."""
    return hmac.compare_digest(a.encode(), b.encode())


def _json_response(status, value):
    body = json.dumps(value, ensure_ascii=False).encode("utf-8")
    return status, "application/json; charset=utf-8", body


def _err(status, message):
    return _json_response(status, {"error": message})


_CONTENT_TYPES = {
    "index.html": "text/html; charset=utf-8",
    "app.js": "text/javascript; charset=utf-8",
    "style.css": "text/css; charset=utf-8",
}


def route(request, state):
    """request: dict {method, path, query, headers, body}. Retourne (status, content_type, body)."""
    # --- middleware d'authentification (toutes les routes, statiques compris)
    token = None
    auth = request["headers"].get("authorization", "")
    if auth.startswith("Bearer "):
        token = auth[len("Bearer "):].strip()
    if token is None:
        token = request["query"].get("token", [None])[0]
    if token is None or not tokens_equal(token, state.config["server"]["token"]):
        log.warn(f"uri={request['path']} requête rejetée: jeton manquant ou invalide")
        return _err(401, "unauthorized")

    method, path = request["method"], request["path"]
    query = request["query"]

    # --- statiques (allowlist de noms, pas de path traversal)
    if method == "GET" and path in ("/", "/index.html", "/app.js", "/style.css"):
        file = "index.html" if path in ("/", "/index.html") else path.lstrip("/")
        full = os.path.join(state.config["server"]["web_dir"], file)
        try:
            with open(full, "rb") as f:
                body = f.read()
            return 200, _CONTENT_TYPES[file], body
        except OSError as e:
            log.warn(f"path={full} error={e} fichier statique introuvable")
            return 404, "text/plain", b"not found"

    # --- API
    if method == "GET" and path == "/api/metrics":
        with state.metrics_lock:
            probes = sorted(state.metrics.values(), key=lambda m: m["probe"])
        return _json_response(200, {"probes": probes})

    if method == "GET" and path == "/api/metrics/history":
        probe = query.get("probe", [None])[0]
        with state.history_lock:
            if probe is not None:
                return _json_response(200, {"probe": probe, "points": state.history.get(probe)})
            return _json_response(200, {p: state.history.get(p) for p in state.history.probes()})

    if method == "GET" and path == "/api/input":
        return _json_response(200, state.whitelist.to_json())

    if method == "POST" and path == "/api/input":
        try:
            payload = json.loads(request["body"].decode("utf-8"))
            key = payload["key"]
        except (ValueError, KeyError, UnicodeDecodeError):
            return _err(400, "JSON invalide ou champ 'key' requis")
        shortcut = state.whitelist.get(key)
        if shortcut is None:
            log.warn(f"key={key} raccourci non déclaré dans la liste blanche, rejeté")
            return _err(403, "shortcut not allowed")
        try:
            state.executor.execute(shortcut.action)
        except Exception as e:
            log.warn(f"key={key} error={e} échec d'exécution du raccourci")
            return _err(500, str(e))
        log.info(f"key={key} action={shortcut.action.name} raccourci exécuté")
        return _json_response(200, {"status": "ok", "key": key, "action": shortcut.action.name})

    if method == "GET" and path == "/api/alerts":
        with state.alerts_lock:
            return _json_response(200, {"triggered": list(state.alerts_state.triggered)})

    if method == "GET" and path == "/api/weather":
        w = state.integrations["weather"]
        if w is None:
            return _err(503, "weather disabled")
        try:
            return _json_response(200, w.current())
        except Exception as e:
            log.warn(f"error={e} weather: échec")
            return _err(502, str(e))

    if method == "GET" and path == "/api/agenda":
        a = state.integrations["agenda"]
        if a is None:
            return _err(503, "agenda disabled")
        try:
            days = int(query.get("days", ["7"])[0])
        except ValueError:
            days = 7
        days = min(max(1, days), 3650)
        try:
            return _json_response(200, {"days": days, "events": a.next_events(days)})
        except Exception as e:
            log.warn(f"error={e} agenda: échec")
            return _err(502, str(e))

    if method == "GET" and path == "/api/tasks":
        t = state.integrations["tasks"]
        if t is None:
            return _err(503, "tasks disabled")
        try:
            return _json_response(200, {"tasks": t.list()})
        except Exception as e:
            log.warn(f"error={e} tasks: échec")
            return _err(502, str(e))

    if method == "POST" and path == "/api/assist":
        max_chars = state.config["integrations"]["assistant"].get("max_prompt_chars", 2000)
        try:
            payload = json.loads(request["body"].decode("utf-8"))
            prompt = payload["prompt"]
        except (ValueError, KeyError, UnicodeDecodeError):
            return _err(400, "JSON invalide ou champ 'prompt' requis")
        if not str(prompt).strip():
            return _err(400, "prompt vide")
        if len(prompt) > max_chars:
            log.warn(f"len={len(prompt)} max={max_chars} assist: prompt trop long, rejeté")
            return _err(400, "prompt trop long")
        a = state.integrations["assistant"]
        if a is None:
            return _err(503, "assistant disabled")
        try:
            reply = a.ask(prompt)
        except Exception as e:
            log.warn(f"error={e} assist: échec")
            return _err(502, str(e))
        log.info(f"provider={a.name} len={len(prompt)} assist: réponse reçue")  # jamais le contenu du prompt
        return _json_response(200, {"provider": a.name, "reply": reply})

    return _err(404, "not found")


class _Handler(BaseHTTPRequestHandler):
    server_version = "archy/0.2.0-py"
    state = None  # injecté par make_server

    def log_message(self, *args):  # silence le log par défaut de http.server
        pass

    def _handle(self):
        parsed = urlsplit(self.path)
        length = int(self.headers.get("Content-Length") or 0)
        body = self.rfile.read(length) if length > 0 else b""
        request = {
            "method": self.command,
            "path": parsed.path,
            "query": parse_qs(parsed.query),
            "headers": {k.lower(): v for k, v in self.headers.items()},
            "body": body,
        }
        try:
            status, content_type, resp_body = route(request, self.state)
        except Exception as e:  # jamais de 500 sauvage non journalisée
            log.error(f"erreur interne: {e}")
            status, content_type, resp_body = _err(500, "internal error")
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(resp_body)))
        self.send_header("Connection", "close")
        self.end_headers()
        self.wfile.write(resp_body)

    do_GET = _handle
    do_POST = _handle


def make_server(state, host, port):
    handler = type("BoundHandler", (_Handler,), {"state": state})
    httpd = ThreadingHTTPServer((host, port), handler)
    httpd.daemon_threads = True
    return httpd


def run_collector(state, shutdown):
    interval = max(1, state.config["collector"]["interval_secs"])
    while not shutdown.is_set():
        state.collect_once()
        time.sleep(interval)


def run(state, host, port):
    """Démarre le serveur (bloquant) + threads de collecte/alertes. shutdown: threading.Event."""
    httpd = make_server(state, host, port)
    shutdown = threading.Event()
    t1 = threading.Thread(target=run_collector, args=(state, shutdown), daemon=True)
    t2 = threading.Thread(target=run_alerts, args=(state, shutdown), daemon=True)
    t1.start()
    t2.start()
    log.info(f"addr={httpd.server_address} serveur HTTP démarré (authentification par jeton obligatoire)")
    try:
        httpd.serve_forever(poll_interval=0.2)
    finally:
        shutdown.set()
    return httpd
