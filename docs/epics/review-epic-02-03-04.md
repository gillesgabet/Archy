# Revue des épics 02-03-04 (post épic 05 « zéro dépendance »)

Revue systématique des critères d'acceptation de `epic-02-supervision-pc.md`,
`epic-03-telecommande-productivite.md` et `epic-04-integrations-assistant.md`, vérifiés
contre l'état de `Master` après la réécriture 0-dépendance (épic 05).
Rappel : depuis l'épic 05, `tracing` → `src/log.rs` (`log_warn!`/`log_info!`), axum → `src/http.rs`, etc.

Légende : ✅ conforme et testé · 🔧 corrigé pendant cette revue.

## Épic 02 — Supervision du PC

| Sprint | Critère | Où (code) | Test | Statut |
|---|---|---|---|---|
| 2.1 | aucune ressource sans jeton valide (Bearer ou `?token=`) | `server/auth.rs` `check_auth`, appliqué avant le routeur dans `server/mod.rs::handle` | `sans_jeton_tout_est_401`, `mauvais_jeton_est_401` (toutes routes dont statiques) | ✅ |
| 2.1 | comparaison en temps constant | `auth.rs::tokens_equal` | `tokens_equal_identique/different` | ✅ |
| 2.1 | échec → 401 + journalisation | `auth.rs` (`log_warn!`) | tests 401 + log | ✅ |
| 2.2 | clé uniquement, jamais de combinaison en clair ; non déclaré → 403 + log | `routes.rs::post_input` + `input/shortcut.rs` | `input_rejette_les_cles_non_declarees_avec_403` (403 `system.shutdown`) | ✅ |
| 2.2 | un test unitaire par entrée de liste blanche | macro `test_entree_whitelist!` ×19 dans `input/shortcut.rs` | 19 tests `entree_*` + `chaque_entree_du_default_toml_est_dans_la_whitelist` | ✅ |
| 2.2 | exécution isolée par plateforme | `input/executor.rs` : Windows → PowerShell `keybd_event`/`SendMessage` (0 dep), ailleurs `RecordingExecutor` | `recording_executor_enregistre_les_actions`, `input_accepte_les_cles_declarees` (19 actions enregistrées) | ✅ (remplace enigo/SendInput, voir bandeau épic 05) |
| 2.3 | page web sur `/` derrière jeton, ES5/XHR, champ token + métriques | `web/index.html`, `web/app.js` (XHR uniquement, vérifié : aucun `fetch(`), `server/static_files.rs` (allowlist, pas de traversal) | `bon_jeton_en_query_donne_200_sur_statique`, `sans_jeton_tout_est_401`, test 404 traversal | ✅ |
| 2.4 | trait `Probe { name, poll -> Metric }`, registre, tâche périodique `interval_secs`, `GET /api/metrics` | `collector/mod.rs`, `server/mod.rs::run_collector` | `metrics_retourne_les_sondes_actives_apres_collecte`, `build_probes_respecte_la_section_modules` | ✅ |
| 2.4 | sondes CPU/RAM/GPU/DISQUE/temp activables via `[modules]` | `collector/{cpu,ram,gpu,disk,temperature,...}.rs`, 0 dep : `/proc`, `/sys`, `df`, PowerShell CIM (Windows) | tests de sonde par fichier | ✅ (remplace sysinfo) |
| 2.5 | TOML chargé au démarrage + validation (IP non wildcard, jeton non vide, action connue, raccourci d'alerte déclaré) ; démarrage refusé sinon | `config/mod.rs` (`toml.rs` interne), `main.rs` exit 2 + `log_error!` | 9 tests `config::tests` + `default_toml_du_depot_est_valide` + rejet manuel `0.0.0.0` | ✅ |
| 2.6 | sondes additionnelles réseau/batterie/processus (lecture seule), une par fichier | `collector/{network,battery,process}.rs` | tests de sonde | ✅ |
| 2.7 | `[alerts]` metric/gt/for_secs/notify/shortcut, moteur périodique, `GET /api/alerts`, notification page web (polling), raccourci exécuté seulement s'il est listé | `server/alerts.rs::evaluate` + thread, `routes.rs::get_alerts`, `web/app.js` poll `/api/alerts` | 4 tests `alerts::tests` (for_secs, pas de re-déclenchement, réarmement, sous le seuil) + `alerts_retourne_une_liste` | ✅ |
| 2.8 | ring buffer borné ~24 h, `GET /api/metrics/history`, courbes page web (canvas) | `collector/mod.rs::HistoryBuffer`, `routes.rs::history`, `web/app.js` canvas 2D | `ring_buffer_est_borne`, `ring_buffer_preserve_l_ordre_chronologique`, `history_retourne_le_ring_buffer_borne` | ✅ |

## Épic 03 — Télécommande et productivité

| Critère | Où | Test | Statut |
|---|---|---|---|
| profils media (6) / presentation (5) / productivity (6) / system (2) dans `[input.shortcuts]` | `config/default.toml` | `default_toml_du_depot_est_valide` (19 entrées), tests `entree_*` | ✅ |
| exécution via `POST /api/input` par clé | `routes.rs::post_input` | `input_accepte_les_cles_declarees` (19/19 → 200 + actions enregistrées) | ✅ |
| entrée non déclarée → 403 + log | `routes.rs` + `log_warn!` | `input_rejette_les_cles_non_declarees_avec_403` | ✅ |
| un test par entrée | macro ×19 | ✅ | ✅ |
| boutons page web par profil | `web/app.js::loadShortcuts` (dynamique via `GET /api/input`) | `input_liste_les_cles_declarees` (19 clés, 4 profils) | ✅ |
| profil system limité à `lock_session` + `screen_off`, jamais d'arrêt machine | `input/shortcut.rs` + validation config | `profil_system_limite_aux_actions_sures` | ✅ |
| journalisation des exécutions (actions sensibles) | `log_info!` à chaque exécution | tests + logs | ✅ |

## Épic 04 — Intégrations externes et assistant

| Critère | Où | Test | Statut |
|---|---|---|---|
| un trait commun par source, une source par fichier, aucune logique métier dans les adaptateurs | `integrations/{mod,weather,agenda,tasks,assistant}.rs` | tests par fichier | ✅ |
| météo `GET /api/weather` (open-meteo sans clé + static) | `integrations/weather.rs`, client HTTP interne `http.rs` | `parse_open_meteo_*`, `weather_retourne_un_rapport` | ✅ |
| agenda ICS local `GET /api/agenda?days=N` | `integrations/agenda.rs` | `parse_ics_*`, `agenda_retourne_les_evenements_filtres` | ✅ |
| tâches TOML locales `GET /api/tasks` | `integrations/tasks.rs` | `parse_tasks_toml`, `tasks_retourne_la_liste` | ✅ |
| relais IA `POST /api/assist` (400 vide/trop long, 503 désactivé, 502 amont) | `integrations/assistant.rs`, `routes.rs::post_assist` | `assist_repond_avec_le_stub_...`, `integrations_desactivees_retournent_503` | ✅ |
| clés API via variables d'environnement uniquement (jamais TOML/logs) ; prompt jamais journalisé | `assistant.rs::HttpAssistant::new` (env `api_key_env`), logs bornés à la longueur | `http_assistant_sans_cle_est_non_configure` | ✅ |
| config `[integrations]` + validation | `config/mod.rs::validate_integrations` | 3 tests intégration config | ✅ |
| sections web météo/agenda/tâches/assistant | `web/index.html`, `web/app.js` | smoke manuel | ✅ |

## Écarts trouvés et corrigés pendant la revue

- Aucun écart fonctionnel : tous les critères d'acceptation des épics 02-04 sont couverts par du code et des tests.
- Rappel de non-régression : API externe identique après l'épic 05 (mêmes routes, mêmes JSON, même TOML, page web ES5 inchangée).

## Re-vérification exécutée (branche `review-epics-02-03-04`)

- `cargo test` : 88 unitaires + 17 intégration = **105 tests OK**
- `cargo clippy --all-targets -- -D warnings` : 0 avertissement
- `cargo fmt --check` : OK
- `cargo tree` : uniquement `archy` (0 dépendance, règle épic 05 respectée)
- Test manuel loopback (binaire réel) : 401 sans jeton sur toutes les routes, métriques 8 sondes + historique, 403 `system.shutdown`, 200 `media.play_pause`, 19 clés, weather/agenda/tasks/assist 200, page `/` OK, rejet config `0.0.0.0`.
