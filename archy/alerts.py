"""Moteur d'alertes (pur, testable) + thread de fond. Une alerte se déclenche après
`for_secs` consécutifs au-dessus de `gt`, et ne se re-déclenche pas tant que le seuil
reste franchi."""

import threading
import time
from collections import deque

from . import log
from .timeutil import now_unix

MAX_TRIGGERED = 100


class AlertsState:
    def __init__(self):
        self.triggered = deque()
        self.breaching = {}  # id -> monotonic start
        self.fired = set()


def evaluate(rules, metrics, state, now, whitelist=None, executor=None):
    """metrics: {probe_name: metric_dict}. Retourne la liste des alertes nouvellement déclenchées."""
    fired = []
    for i, rule in enumerate(rules):
        rid = f"alert-{i}-{rule.get('metric', '')}"
        metric = metrics.get(rule.get("metric", ""))
        value = metric["samples"][0]["value"] if metric and metric.get("samples") else None
        if value is not None and value > rule.get("gt", 0):
            if rid in state.fired:
                continue
            start = state.breaching.setdefault(rid, now)
            if now - start >= rule.get("for_secs", 0):
                event = {
                    "id": rid,
                    "metric": rule.get("metric", ""),
                    "value": value,
                    "gt": rule.get("gt", 0),
                    "triggered_at": now_unix(),
                }
                state.triggered.append(event)
                while len(state.triggered) > MAX_TRIGGERED:
                    state.triggered.popleft()
                state.breaching.pop(rid, None)
                state.fired.add(rid)
                shortcut_id = rule.get("shortcut")
                if shortcut_id:
                    sc = whitelist.get(shortcut_id) if whitelist else None
                    if sc is not None and executor is not None:
                        try:
                            executor.execute(sc.action)
                        except Exception as e:
                            log.warn(f"shortcut={shortcut_id} error={e} alerte: échec d'exécution du raccourci")
                    elif sc is None:
                        log.warn(f"shortcut={shortcut_id} alerte: raccourci non listé, ignoré")
                fired.append(event)
        else:
            state.breaching.pop(rid, None)
            state.fired.discard(rid)
    return fired


def run_alerts(state, shutdown):
    interval = max(1, state.config["collector"]["interval_secs"])
    while not shutdown.is_set():
        with state.metrics_lock:
            snapshot = dict(state.metrics)
        with state.alerts_lock:
            fired = evaluate(
                state.config["alerts"], snapshot, state.alerts_state, time.monotonic(),
                whitelist=state.whitelist, executor=state.executor,
            )
        for event in fired:
            log.warn(
                f"id={event['id']} metric={event['metric']} value={event['value']} gt={event['gt']} alerte déclenchée"
            )
        time.sleep(interval)
