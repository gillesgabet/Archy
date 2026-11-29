"""Tests unitaires (unittest stdlib) du port Python."""

import os
import sys
import time
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from archy import alerts, collector, config, input, integrations, server
from archy.timeutil import iso_utc, now_unix, parse_ics_dt

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

BASE_TOML = """
[server]
listen_ip = "192.168.1.10"
port = 8080
token = "jeton-test"

[collector]
interval_secs = 2

[modules]

[input]
[[input.shortcuts]]
id = "media.play_pause"
profile = "media"
action = "media_play_pause"
"""


class ConfigTests(unittest.TestCase):
    def test_valide(self):
        self.assertIsNotNone(config.from_str(BASE_TOML))

    def test_wildcard_rejetee(self):
        for ip in ("0.0.0.0", "::"):
            with self.assertRaises(config.ConfigError):
                config.from_str(BASE_TOML.replace("192.168.1.10", ip))

    def test_ip_invalide_rejetee(self):
        with self.assertRaises(config.ConfigError):
            config.from_str(BASE_TOML.replace("192.168.1.10", "pas-une-ip"))

    def test_jeton_vide_rejete(self):
        with self.assertRaises(config.ConfigError):
            config.from_str(BASE_TOML.replace("jeton-test", "  "))

    def test_port_zero_rejete(self):
        with self.assertRaises(config.ConfigError):
            config.from_str(BASE_TOML.replace("port = 8080", "port = 0"))

    def test_action_inconnue_rejetee(self):
        with self.assertRaises(config.ConfigError):
            config.from_str(BASE_TOML.replace("media_play_pause", "executer_n_importe_quoi"))

    def test_id_doublon_rejete(self):
        extra = '\n[[input.shortcuts]]\nid = "media.play_pause"\nprofile = "media"\naction = "media_next"\n'
        with self.assertRaises(config.ConfigError):
            config.from_str(BASE_TOML + extra)

    def test_alerte_raccourci_inconnu_rejetee(self):
        extra = '\n[[alerts]]\nmetric = "cpu"\ngt = 90.0\nfor_secs = 300\nshortcut = "system.shutdown"\n'
        with self.assertRaises(config.ConfigError):
            config.from_str(BASE_TOML + extra)

    def test_integrations_desactivees_par_defaut(self):
        cfg = config.from_str(BASE_TOML)
        self.assertFalse(cfg["integrations"]["weather"].get("enabled", False))
        self.assertFalse(cfg["integrations"]["assistant"].get("enabled", False))

    def test_integration_fournisseur_inconnu_rejete(self):
        extra = ('\n[integrations]\n[integrations.weather]\nenabled = true\n'
                 'provider = "magic"\nlatitude = 48.85\nlongitude = 2.35\n')
        with self.assertRaises(config.ConfigError):
            config.from_str(BASE_TOML + extra)

    def test_default_toml_valide(self):
        cfg = config.load(os.path.join(ROOT, "config", "default.toml"))
        self.assertEqual(len(cfg["input"]["shortcuts"]), 19)
        self.assertTrue(cfg["integrations"]["weather"].get("enabled"))


class WhitelistTests(unittest.TestCase):
    def setUp(self):
        self.cfg = config.load(os.path.join(ROOT, "config", "default.toml"))
        self.wl = input.Whitelist(self.cfg["input"]["shortcuts"])

    def test_action_roundtrip(self):
        for name in input.Action._ALL:
            self.assertEqual(input.Action.from_name(name).name, name)
        self.assertIsNone(input.Action.from_name("shutdown"))

    def test_19_entrees(self):
        self.assertEqual(len(self.wl), 19)

    def test_chaque_entree_resoluble(self):
        for sc in self.cfg["input"]["shortcuts"]:
            found = self.wl.get(sc["id"])
            self.assertIsNotNone(found, sc["id"])
            self.assertEqual(found.action.name, sc["action"])
            self.assertTrue(found.profile.strip())

    def test_entree_media_play_pause(self):
        self.assertEqual(self.wl.get("media.play_pause").action.name, "media_play_pause")

    def test_entree_presentation_laser(self):
        self.assertEqual(self.wl.get("presentation.laser_pointer").action.name, "laser_pointer")

    def test_entree_productivity_paste(self):
        self.assertEqual(self.wl.get("productivity.paste").action.name, "paste")

    def test_entree_system_lock(self):
        self.assertEqual(self.wl.get("system.lock_session").action.name, "lock_session")

    def test_entree_system_screen_off(self):
        self.assertEqual(self.wl.get("system.screen_off").action.name, "screen_off")

    def test_inconnu_rejete(self):
        self.assertIsNone(self.wl.get("system.shutdown"))
        self.assertIsNone(self.wl.get(""))

    def test_profil_system_limite_aux_actions_sures(self):
        actions = [s.action.name for s in self.wl.all() if s.profile == "system"]
        self.assertEqual(actions, ["lock_session", "screen_off"])


class AuthTests(unittest.TestCase):
    def test_tokens_equal(self):
        self.assertTrue(server.tokens_equal("abc", "abc"))
        self.assertFalse(server.tokens_equal("abc", "abd"))
        self.assertFalse(server.tokens_equal("abc", "ab"))


class AlertsTests(unittest.TestCase):
    def _rules(self):
        return [{"metric": "cpu", "gt": 90.0, "for_secs": 60, "notify": True,
                 "shortcut": "system.lock_session"}]

    def _wl(self):
        return input.Whitelist([{"id": "system.lock_session", "profile": "system",
                                  "action": "lock_session"}])

    def _metrics(self, v):
        return {"cpu": {"probe": "cpu", "timestamp": 0,
                        "samples": [{"label": "global", "value": v, "unit": "%"}]}}

    def test_declenche_apres_for_secs(self):
        st = alerts.AlertsState()
        ex = input.RecordingExecutor()
        wl = self._wl()
        t0 = time.monotonic()
        m = self._metrics(95.0)
        self.assertEqual(alerts.evaluate(self._rules(), m, st, t0, wl, ex), [])
        fired = alerts.evaluate(self._rules(), m, st, t0 + 61, wl, ex)
        self.assertEqual(len(fired), 1)
        self.assertEqual(len(st.triggered), 1)
        self.assertEqual([a.name for a in ex.recorded()], ["lock_session"])

    def test_pas_de_redeclenchement(self):
        st = alerts.AlertsState()
        ex = input.RecordingExecutor()
        wl = self._wl()
        t0 = time.monotonic()
        m = self._metrics(95.0)
        alerts.evaluate(self._rules(), m, st, t0, wl, ex)
        alerts.evaluate(self._rules(), m, st, t0 + 61, wl, ex)
        self.assertEqual(alerts.evaluate(self._rules(), m, st, t0 + 120, wl, ex), [])
        self.assertEqual(len(st.triggered), 1)

    def test_rearmement(self):
        st = alerts.AlertsState()
        wl = self._wl()
        ex = input.RecordingExecutor()
        t0 = time.monotonic()
        rules = self._rules()
        alerts.evaluate(rules, self._metrics(95.0), st, t0, wl, ex)
        alerts.evaluate(rules, self._metrics(95.0), st, t0 + 61, wl, ex)
        alerts.evaluate(rules, self._metrics(10.0), st, t0 + 70, wl, ex)
        self.assertEqual(alerts.evaluate(rules, self._metrics(95.0), st, t0 + 80, wl, ex), [])
        self.assertEqual(len(alerts.evaluate(rules, self._metrics(95.0), st, t0 + 141, wl, ex)), 1)
        self.assertEqual(len(st.triggered), 2)

    def test_sous_le_seuil(self):
        st = alerts.AlertsState()
        fired = alerts.evaluate(self._rules(), self._metrics(50.0), st, time.monotonic() + 3600)
        self.assertEqual(fired, [])


class HistoryTests(unittest.TestCase):
    def test_borne_et_ordre(self):
        buf = collector.HistoryBuffer(3)
        for ts in range(10):
            buf.push({"probe": "cpu", "timestamp": ts, "samples": []})
        points = buf.get("cpu")
        self.assertEqual([p["timestamp"] for p in points], [7, 8, 9])
        self.assertEqual(buf.get("gpu"), [])


class ProbeTests(unittest.TestCase):
    def test_probes_ne_panloquent_pas(self):
        modules = {k: True for k in ("cpu", "ram", "gpu", "disk", "temperature", "network", "battery", "process")}
        for probe in collector.build_probes(modules):
            m = probe.poll()
            self.assertEqual(m["probe"], probe.name)

    def test_cpu_ram_disponibles(self):
        cpu = next(p for p in collector.build_probes({"cpu": True}) )
        m = cpu.poll()
        self.assertTrue(m["samples"])
        ram = collector.build_probes({"ram": True})[0].poll()
        self.assertEqual(len(ram["samples"]), 3)
        self.assertTrue(0.0 <= ram["samples"][0]["value"] <= 100.0)

    def test_build_probes_modules(self):
        probes = collector.build_probes({"cpu": True, "ram": True, "gpu": False})
        self.assertEqual([p.name for p in probes], ["cpu", "ram"])


class IntegrationsTests(unittest.TestCase):
    ICS = (
        "BEGIN:VCALENDAR\nVERSION:2.0\n"
        "BEGIN:VEVENT\nSUMMARY:Réunion équipe\nDTSTART:20200101T090000Z\nDTEND:21000101T000000Z\nLOCATION:Bureau\nEND:VEVENT\n"
        "BEGIN:VEVENT\nSUMMARY:Lointain\nDTSTART:20991231T230000Z\nEND:VEVENT\n"
        "BEGIN:VEVENT\nSUMMARY:Passé\nDTSTART:20190101T100000Z\nDTEND:20190101T110000Z\nEND:VEVENT\n"
        "END:VCALENDAR\n"
    )

    def test_parse_ics_filtre(self):
        now = 1800000000
        events = integrations.parse_ics(self.ICS, now, 30)
        self.assertEqual(len(events), 1)
        self.assertEqual(events[0]["summary"], "Réunion équipe")
        self.assertEqual(events[0]["start"], "2020-01-01T09:00:00Z")
        self.assertEqual(events[0]["location"], "Bureau")

    def test_parse_ics_horizon(self):
        events = integrations.parse_ics(self.ICS, 1800000000, 27000)
        names = [e["summary"] for e in events]
        self.assertIn("Réunion équipe", names)
        self.assertIn("Lointain", names)
        self.assertNotIn("Passé", names)

    def test_parse_ics_dt(self):
        self.assertEqual(parse_ics_dt("20261128T183000Z"), ("2026-11-28T18:30:00Z", 1795890600))
        self.assertIsNone(parse_ics_dt("invalide"))

    def test_weather_parse(self):
        sample = ('{"current": {"time": "2026-11-28T16:00", "temperature_2m": 8.4,'
                  ' "apparent_temperature": 5.1, "relative_humidity_2m": 81.0, "precipitation": 0.2,'
                  ' "weather_code": 61, "wind_speed_10m": 18.5}}')
        r = integrations.parse_open_meteo("open-meteo", sample)
        self.assertEqual(r["temperature_c"], 8.4)
        self.assertEqual(r["summary"], "pluie")
        with self.assertRaises(integrations.IntegrationError):
            integrations.parse_open_meteo("open-meteo", "pas du json")

    def test_wmo(self):
        self.assertEqual(integrations.wmo_summary(0), "ciel dégagé")
        self.assertEqual(integrations.wmo_summary(9999), "inconnu")

    def test_static_weather(self):
        r = integrations.StaticWeatherProvider().current()
        self.assertEqual(r["provider"], "static")

    def test_tasks_parse(self):
        tasks = integrations.parse_tasks('[[tasks]]\ntitle = "Courses"\ndone = false\ndue = "2026-11-30"\n', "t")
        self.assertEqual(len(tasks), 1)
        self.assertEqual(tasks[0]["title"], "Courses")
        self.assertFalse(tasks[0]["done"])

    def test_assist_stub_et_parse(self):
        self.assertIn("bonjour", integrations.StubAssistant().ask("bonjour"))
        self.assertEqual(
            integrations.parse_chat_reply('{"choices":[{"message":{"content":"Salut !"}}]}'),
            "Salut !",
        )
        with self.assertRaises(integrations.IntegrationError):
            integrations.parse_chat_reply('{"choices":[]}')

    def test_http_assistant_sans_cle(self):
        a = integrations.HttpAssistant("https://example.invalid/v1/chat", "m", "ARCHY_TEST_MISSING_KEY", 1)
        with self.assertRaises(integrations.IntegrationError):
            a.ask("test")


class TimeutilTests(unittest.TestCase):
    def test_iso(self):
        self.assertEqual(iso_utc(1795890600), "2026-11-28T18:30:00Z")
        self.assertGreaterEqual(now_unix(), 1700000000)


if __name__ == "__main__":
    unittest.main()
