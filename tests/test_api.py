"""Tests d'intégration HTTP (stdlib) : le VRAI serveur tourne sur 127.0.0.1:0,
les requêtes passent par http.client."""

import http.client
import json
import os
import sys
import threading
import time
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from archy import config, input, server
from archy.state import AppState

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

TEST_TOML = """
[server]
listen_ip = "127.0.0.1"
port = 18080
token = "test-token"
web_dir = "web"

[collector]
interval_secs = 1
ring_buffer_hours = 1

[modules]
cpu = true
ram = true
gpu = false
disk = true
temperature = false
network = true
battery = false
process = true

[input]
""" + "".join(
    f'[[input.shortcuts]]\nid = "{i}"\nprofile = "{p}"\naction = "{a}"\n'
    for i, p, a in [
        ("media.play_pause", "media", "media_play_pause"),
        ("media.next", "media", "media_next"),
        ("media.prev", "media", "media_prev"),
        ("media.volume_up", "media", "volume_up"),
        ("media.volume_down", "media", "volume_down"),
        ("media.mute", "media", "mute"),
        ("presentation.next_slide", "presentation", "next_slide"),
        ("presentation.prev_slide", "presentation", "prev_slide"),
        ("presentation.start_slideshow", "presentation", "start_slideshow"),
        ("presentation.end_slideshow", "presentation", "end_slideshow"),
        ("presentation.laser_pointer", "presentation", "laser_pointer"),
        ("productivity.copy", "productivity", "copy"),
        ("productivity.paste", "productivity", "paste"),
        ("productivity.undo", "productivity", "undo"),
        ("productivity.find", "productivity", "find"),
        ("productivity.new_tab", "productivity", "new_tab"),
        ("productivity.close_tab", "productivity", "close_tab"),
        ("system.lock_session", "system", "lock_session"),
        ("system.screen_off", "system", "screen_off"),
    ]
) + """
[[alerts]]
metric = "cpu"
gt = 99.0
for_secs = 1
notify = true

[integrations]
[integrations.weather]
enabled = true
provider = "static"
[integrations.agenda]
enabled = true
ics_path = "tests/fixtures/agenda.ics"
[integrations.tasks]
enabled = true
path = "tests/fixtures/tasks.toml"
[integrations.assistant]
enabled = true
provider = "stub"
max_prompt_chars = 100
timeout_secs = 5
"""


def start_server(toml=TEST_TOML):
    cfg = config.from_str(toml)
    executor = input.RecordingExecutor()
    state = AppState(cfg, executor=executor)
    httpd = server.make_server(state, "127.0.0.1", 0)
    port = httpd.server_address[1]
    shutdown = threading.Event()
    t_col = threading.Thread(target=server.run_collector, args=(state, shutdown), daemon=True)
    t_al = threading.Thread(target=server.run_alerts, args=(state, shutdown), daemon=True)
    t_srv = threading.Thread(target=httpd.serve_forever, kwargs={"poll_interval": 0.1}, daemon=True)
    t_col.start()
    t_al.start()
    t_srv.start()
    time.sleep(0.2)
    return port, shutdown, executor, httpd


def req(port, method, path, headers=None, body=None):
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    conn.request(method, path, body=body, headers=headers or {})
    resp = conn.getresponse()
    data = resp.read().decode("utf-8", "replace")
    status = resp.status
    conn.close()
    return status, data


def get(port, path, token=None):
    headers = {"Authorization": f"Bearer {token}"} if token else {}
    return req(port, "GET", path, headers=headers)


class ApiTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.port, cls.shutdown, cls.executor, cls.httpd = start_server()

    @classmethod
    def tearDownClass(cls):
        cls.shutdown.set()
        cls.httpd.shutdown()
        cls.httpd.server_close()

    def test_sans_jeton_tout_401(self):
        for path in ["/", "/api/metrics", "/api/metrics/history?probe=cpu", "/api/input",
                     "/api/alerts", "/api/weather", "/api/agenda?days=7", "/api/tasks",
                     "/app.js", "/style.css"]:
            status, body = get(self.port, path)
            self.assertEqual(status, 401, path)
            self.assertIn("unauthorized", body)
        status, _ = req(self.port, "POST", "/api/assist", {"Content-Type": "application/json"}, '{"prompt":"x"}')
        self.assertEqual(status, 401)

    def test_mauvais_jeton_401(self):
        status, _ = get(self.port, "/api/metrics", token="mauvais")
        self.assertEqual(status, 401)
        status, _ = get(self.port, "/app.js?token=mauvais")
        self.assertEqual(status, 401)

    def test_bon_jeton_200(self):
        for path in ["/", "/api/metrics", "/api/metrics/history?probe=cpu", "/api/input",
                     "/api/alerts", "/api/weather", "/api/agenda", "/api/tasks"]:
            status, _ = get(self.port, path, token="test-token")
            self.assertEqual(status, 200, path)

    def test_statique_avec_query_token(self):
        status, body = get(self.port, "/app.js?token=test-token")
        self.assertEqual(status, 200)
        self.assertIn("XMLHttpRequest", body)
        status, body = get(self.port, "/?token=test-token")
        self.assertEqual(status, 200)
        self.assertIn("Archy", body)
        status, _ = get(self.port, "/../Cargo.toml?token=test-token")
        self.assertEqual(status, 404)

    def test_metrics_apres_collecte(self):
        time.sleep(2.5)
        status, body = get(self.port, "/api/metrics", token="test-token")
        self.assertEqual(status, 200)
        probes = json.loads(body)["probes"]
        names = [p["probe"] for p in probes]
        for expected in ("cpu", "ram", "disk", "network", "process"):
            self.assertIn(expected, names)
        self.assertNotIn("gpu", names)
        cpu = next(p for p in probes if p["probe"] == "cpu")
        self.assertTrue(cpu["samples"])

    def test_history_borne(self):
        time.sleep(0.5)
        status, body = get(self.port, "/api/metrics/history?probe=cpu", token="test-token")
        self.assertEqual(status, 200)
        points = json.loads(body)["points"]
        self.assertTrue(points)
        for a, b in zip(points, points[1:]):
            self.assertLessEqual(a["timestamp"], b["timestamp"])

    def test_input_403_non_declaree(self):
        status, body = req(self.port, "POST", "/api/input",
                            {"Authorization": "Bearer test-token", "Content-Type": "application/json"},
                            '{"key":"system.shutdown"}')
        self.assertEqual(status, 403)
        self.assertIn("not allowed", body)

    def test_input_200_declarees(self):
        cles = ["media.play_pause", "media.next", "media.prev", "media.volume_up", "media.volume_down",
                "media.mute", "presentation.next_slide", "presentation.prev_slide",
                "presentation.start_slideshow", "presentation.end_slideshow", "presentation.laser_pointer",
                "productivity.copy", "productivity.paste", "productivity.undo", "productivity.find",
                "productivity.new_tab", "productivity.close_tab", "system.lock_session", "system.screen_off"]
        for key in cles:
            status, body = req(self.port, "POST", "/api/input",
                                {"Authorization": "Bearer test-token", "Content-Type": "application/json"},
                                json.dumps({"key": key}))
            self.assertEqual(status, 200, key)
            self.assertIn('"status": "ok"', body.replace("'", '"'))
        self.assertEqual([a.name for a in self.executor.recorded()], cles and
                         [k for k in [
                             "media_play_pause", "media_next", "media_prev", "volume_up", "volume_down",
                             "mute", "next_slide", "prev_slide", "start_slideshow", "end_slideshow",
                             "laser_pointer", "copy", "paste", "undo", "find", "new_tab", "close_tab",
                             "lock_session", "screen_off"]])

    def test_input_liste_19(self):
        status, body = get(self.port, "/api/input", token="test-token")
        self.assertEqual(status, 200)
        shortcuts = json.loads(body)["shortcuts"]
        self.assertEqual(len(shortcuts), 19)
        ids = [s["id"] for s in shortcuts]
        for id in ("media.play_pause", "presentation.laser_pointer", "productivity.paste",
                   "system.lock_session", "system.screen_off"):
            self.assertIn(id, ids)
        for profil in ("media", "presentation", "productivity", "system"):
            self.assertTrue(any(s["profile"] == profil for s in shortcuts))

    def test_weather(self):
        status, body = get(self.port, "/api/weather", token="test-token")
        self.assertEqual(status, 200)
        j = json.loads(body)
        self.assertEqual(j["provider"], "static")
        self.assertIsInstance(j["temperature_c"], float)

    def test_agenda(self):
        status, body = get(self.port, "/api/agenda?days=30", token="test-token")
        self.assertEqual(status, 200)
        events = json.loads(body)["events"]
        names = [e["summary"] for e in events]
        self.assertIn("Événement en cours", names)
        self.assertNotIn("Événement lointain", names)
        status, body = get(self.port, "/api/agenda?days=3650", token="test-token")
        names = [e["summary"] for e in json.loads(body)["events"]]
        self.assertIn("Événement lointain", names)

    def test_tasks(self):
        status, body = get(self.port, "/api/tasks", token="test-token")
        self.assertEqual(status, 200)
        tasks = json.loads(body)["tasks"]
        self.assertEqual(len(tasks), 2)
        self.assertEqual(tasks[0]["title"], "Tâche de test A")
        self.assertFalse(tasks[0]["done"])

    def test_assist(self):
        h = {"Authorization": "Bearer test-token", "Content-Type": "application/json"}
        status, body = req(self.port, "POST", "/api/assist", h, '{"prompt":"bonjour"}')
        self.assertEqual(status, 200)
        self.assertIn("bonjour", json.loads(body)["reply"])
        status, _ = req(self.port, "POST", "/api/assist", h, '{"prompt":"   "}')
        self.assertEqual(status, 400)
        status, _ = req(self.port, "POST", "/api/assist", h, json.dumps({"prompt": "x" * 101}))
        self.assertEqual(status, 400)
        status, _ = req(self.port, "POST", "/api/assist", h, "pas du json")
        self.assertEqual(status, 400)

    def test_alerts(self):
        status, body = get(self.port, "/api/alerts", token="test-token")
        self.assertEqual(status, 200)
        self.assertIn("triggered", body)

    def test_404_avec_jeton(self):
        status, _ = get(self.port, "/api/nope", token="test-token")
        self.assertEqual(status, 404)


class DisabledIntegrationsTests(unittest.TestCase):
    def test_503_si_desactive(self):
        toml = TEST_TOML.replace("integrations", "integrations_desactive")
        port, shutdown, _, httpd = start_server(toml)
        try:
            for path in ("/api/weather", "/api/agenda", "/api/tasks"):
                status, _ = get(port, path, token="test-token")
                self.assertEqual(status, 503, path)
            status, _ = req(port, "POST", "/api/assist",
                             {"Authorization": "Bearer test-token", "Content-Type": "application/json"},
                             '{"prompt":"test"}')
            self.assertEqual(status, 503)
        finally:
            shutdown.set()
            httpd.shutdown()
            httpd.server_close()


if __name__ == "__main__":
    unittest.main()
