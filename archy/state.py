"""État partagé de l'application."""

import threading

from . import collector, integrations
from .input import Whitelist


class AppState:
    def __init__(self, config, executor=None):
        from .input import default_executor

        self.config = config
        self.probes = collector.build_probes(config["modules"])
        interval = max(1, config["collector"]["interval_secs"])
        cap = config["collector"]["ring_buffer_hours"] * 3600 // interval
        self.history = collector.HistoryBuffer(cap)
        self.metrics = {}
        self.metrics_lock = threading.Lock()
        self.history_lock = threading.Lock()
        from .alerts import AlertsState

        self.alerts_state = AlertsState()
        self.alerts_lock = threading.Lock()
        self.whitelist = Whitelist(config["input"]["shortcuts"])
        self.executor = executor if executor is not None else default_executor()
        self.integrations = integrations.build_integrations(config["integrations"])

    def collect_once(self):
        results = sorted((p.poll() for p in self.probes), key=lambda m: m["probe"])
        with self.metrics_lock, self.history_lock:
            for metric in results:
                self.history.push(metric)
                self.metrics[metric["probe"]] = metric
