use std::collections::HashMap;
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::collector::Metric;
use crate::config::AlertConfig;
use crate::input::{InputExecutor, Whitelist};
use crate::timeutil::now_unix;

use super::state::{AlertEvent, AlertsState, AppState};

pub const MAX_TRIGGERED: usize = 100;

/// Moteur d'alertes pur (testable) : évalue les règles sur un snapshot de métriques.
/// Une alerte ne se déclenche qu'après `for_secs` consécutifs au-dessus de `gt`,
/// et ne se re-déclenche pas tant que le seuil reste franchi.
pub fn evaluate(
    rules: &[AlertConfig],
    metrics: &HashMap<String, Metric>,
    state: &mut AlertsState,
    now: Instant,
    whitelist: Option<&Whitelist>,
    executor: Option<&dyn InputExecutor>,
) -> Vec<AlertEvent> {
    let mut fired = Vec::new();
    for (i, rule) in rules.iter().enumerate() {
        let id = format!("alert-{i}-{}", rule.metric);
        let value = metrics.get(&rule.metric).and_then(|m| m.primary_value());
        match value {
            Some(v) if v > rule.gt => {
                if state.fired.contains(&id) {
                    continue;
                }
                let start = *state.breaching.entry(id.clone()).or_insert(now);
                if now.duration_since(start) >= Duration::from_secs(rule.for_secs) {
                    let event = AlertEvent {
                        id: id.clone(),
                        metric: rule.metric.clone(),
                        value: v,
                        gt: rule.gt,
                        triggered_at: now_unix(),
                    };
                    state.triggered.push_back(event.clone());
                    while state.triggered.len() > MAX_TRIGGERED {
                        state.triggered.pop_front();
                    }
                    state.breaching.remove(&id);
                    state.fired.insert(id.clone());
                    if let Some(shortcut_id) = &rule.shortcut {
                        match whitelist.and_then(|wl| wl.get(shortcut_id)) {
                            Some(shortcut) => {
                                if let Some(exec) = executor {
                                    if let Err(e) = exec.execute(&shortcut.action) {
                                        crate::log_warn!(
                                            "shortcut={shortcut_id} error={e} alerte: échec d'exécution du raccourci"
                                        );
                                    }
                                }
                            }
                            None => {
                                crate::log_warn!(
                                    "shortcut={shortcut_id} alerte: raccourci non listé, ignoré"
                                )
                            }
                        }
                    }
                    fired.push(event);
                }
            }
            _ => {
                state.breaching.remove(&id);
                state.fired.remove(&id);
            }
        }
    }
    fired
}

/// Thread de fond : évalue les alertes à chaque intervalle de collecte.
pub fn run_alerts(state: AppState, shutdown: Arc<AtomicBool>) {
    let interval = Duration::from_secs(state.config.collector.interval_secs.max(1));
    while !shutdown.load(Ordering::Relaxed) {
        let snapshot = state.metrics.read().map(|m| m.clone()).unwrap_or_default();
        let rules = state.config.alerts.clone();
        let whitelist = state.whitelist.clone();
        let executor = state.executor.clone();
        let alerts = state.alerts.clone();
        let fired = {
            let mut guard = match alerts.lock() {
                Ok(g) => g,
                Err(_) => break,
            };
            evaluate(
                &rules,
                &snapshot,
                &mut guard,
                Instant::now(),
                Some(&whitelist),
                Some(executor.as_ref()),
            )
        };
        for event in fired {
            crate::log_warn!(
                "id={} metric={} value={} gt={} alerte déclenchée",
                event.id,
                event.metric,
                event.value,
                event.gt
            );
        }
        sleep(interval);
    }
}

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ShortcutConfig;
    use crate::input::{Action, RecordingExecutor};

    fn rules() -> Vec<AlertConfig> {
        vec![AlertConfig {
            metric: "cpu".to_string(),
            gt: 90.0,
            for_secs: 60,
            notify: true,
            shortcut: Some("system.lock_session".to_string()),
        }]
    }

    fn whitelist() -> Whitelist {
        Whitelist::from_config(&[ShortcutConfig {
            id: "system.lock_session".to_string(),
            profile: "system".to_string(),
            action: "lock_session".to_string(),
        }])
    }

    fn metric_cpu(value: f64) -> HashMap<String, Metric> {
        let mut map = HashMap::new();
        map.insert(
            "cpu".to_string(),
            Metric::new(
                "cpu",
                vec![crate::collector::Sample {
                    label: "global".to_string(),
                    value,
                    unit: "%".to_string(),
                }],
            ),
        );
        map
    }

    #[test]
    fn alerte_se_declenche_apres_for_secs() {
        let rules = rules();
        let wl = whitelist();
        let exec = RecordingExecutor::new();
        let mut state = AlertsState::default();
        let t0 = Instant::now();
        let metrics = metric_cpu(95.0);

        let fired = evaluate(&rules, &metrics, &mut state, t0, Some(&wl), Some(&exec));
        assert!(fired.is_empty(), "pas d'alerte avant for_secs");

        let fired = evaluate(
            &rules,
            &metrics,
            &mut state,
            t0 + Duration::from_secs(61),
            Some(&wl),
            Some(&exec),
        );
        assert_eq!(fired.len(), 1);
        assert_eq!(fired[0].metric, "cpu");
        assert_eq!(state.triggered.len(), 1);
        assert_eq!(exec.recorded(), vec![Action::LockSession]);
    }

    #[test]
    fn alerte_ne_se_redeclenche_pas_tant_que_le_seuil_reste_franchi() {
        let rules = rules();
        let wl = whitelist();
        let exec = RecordingExecutor::new();
        let mut state = AlertsState::default();
        let t0 = Instant::now();
        let metrics = metric_cpu(95.0);

        evaluate(&rules, &metrics, &mut state, t0, Some(&wl), Some(&exec));
        evaluate(
            &rules,
            &metrics,
            &mut state,
            t0 + Duration::from_secs(61),
            Some(&wl),
            Some(&exec),
        );
        let fired = evaluate(
            &rules,
            &metrics,
            &mut state,
            t0 + Duration::from_secs(120),
            Some(&wl),
            Some(&exec),
        );
        assert!(fired.is_empty());
        assert_eq!(state.triggered.len(), 1);
    }

    #[test]
    fn alerte_se_rearme_quand_la_valeur_redescend() {
        let rules = rules();
        let wl = whitelist();
        let exec = RecordingExecutor::new();
        let mut state = AlertsState::default();
        let t0 = Instant::now();

        evaluate(
            &rules,
            &metric_cpu(95.0),
            &mut state,
            t0,
            Some(&wl),
            Some(&exec),
        );
        evaluate(
            &rules,
            &metric_cpu(95.0),
            &mut state,
            t0 + Duration::from_secs(61),
            Some(&wl),
            Some(&exec),
        );
        evaluate(
            &rules,
            &metric_cpu(10.0),
            &mut state,
            t0 + Duration::from_secs(70),
            Some(&wl),
            Some(&exec),
        );
        let fired = evaluate(
            &rules,
            &metric_cpu(95.0),
            &mut state,
            t0 + Duration::from_secs(80),
            Some(&wl),
            Some(&exec),
        );
        assert!(
            fired.is_empty(),
            "nouveau franchissement: la durée repart de zéro"
        );
        let fired = evaluate(
            &rules,
            &metric_cpu(95.0),
            &mut state,
            t0 + Duration::from_secs(141),
            Some(&wl),
            Some(&exec),
        );
        assert_eq!(fired.len(), 1, "re-déclenchée après for_secs");
        assert_eq!(state.triggered.len(), 2);
    }

    #[test]
    fn alerte_sous_le_seuil_ne_declenche_rien() {
        let rules = rules();
        let mut state = AlertsState::default();
        let t0 = Instant::now();
        let fired = evaluate(
            &rules,
            &metric_cpu(50.0),
            &mut state,
            t0 + Duration::from_secs(3600),
            None,
            None,
        );
        assert!(fired.is_empty());
        assert!(state.triggered.is_empty());
    }
}
