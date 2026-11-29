> **RÉVISION (épic 05) — RÈGLE ABSOLUE : zéro dépendance externe.** Toute fonctionnalité est auto-développée sur `std` uniquement ; les références à des crates externes ci-dessous (axum, tokio, serde, sysinfo, enigo, reqwest, etc.) sont remplacées par les modules internes (`src/http.rs`, `src/json.rs`, `src/toml.rs`, `src/log.rs`, `src/collector/`, `src/input/`). Voir `docs/epics/epic-05-zero-dependances.md`.

# Épic 4 — Intégrations externes et assistant (PROJET.md §4.4, module `integrations/` + `/api/assist`)

## Objectif

Livrer le domaine « Intégrations externes et assistant » : un **trait commun par source**, une source par fichier dans `src/integrations/`, aucune logique métier dans les adaptateurs, exposés via le serveur (auth jeton obligatoire comme tout endpoint) et affichés sur la page web :

- météo courante (`GET /api/weather`),
- agenda / prochains événements (`GET /api/agenda?days=N`),
- tâches (`GET /api/tasks`),
- relais assistant IA (`POST /api/assist`).

Règles : aucune clé API dans le fichier TOML commité (clés lues via variables d'environnement) ; aucun contenu de prompt journalisé ; l'écoute réseau reste locale (les adaptateurs HTTP ne font que des appels **sortants** vers des API publiques, jamais d'exposition entrante).

## Sprints

### Sprint 4.1 — Trait commun `integrations/` + configuration `[integrations]`

- Traits `WeatherProvider`, `AgendaProvider`, `TasksProvider`, `AssistantProvider` (futures boxées, dyn-compatibles, sans nouvelle dépendance), `IntegrationError` (thiserror), builders depuis la config.
- Section `[integrations]` du TOML : `enabled`, `provider`, paramètres non secrets ; validation (fournisseur connu, paramètres requis quand `enabled`, plages lat/lon, `max_prompt_chars >= 1`, `timeout_secs >= 1`).
- Livrables : `src/integrations/mod.rs`, `src/config/schema.rs` (+ validation), tests de validation.

### Sprint 4.2 — Météo (`integrations/weather.rs`, `GET /api/weather`)

- Fournisseurs : `open-meteo` (HTTP sortant, sans clé API) et `static` (réponse embarquée, tests/démo).
- `WeatherReport` sérialisable (température, ressentie, humidité, vent, précipitations, code WMO + libellé).
- Livrables : `weather.rs`, route, parsing testé sur un échantillon JSON embarqué, test unitaire du mapping WMO.

### Sprint 4.3 — Agenda (`integrations/agenda.rs`, `GET /api/agenda?days=N`)

- Lecture d'un fichier `.ics` local (`ics_path`), parseur ICS minimal (dépliage des lignes, VEVENT, DTSTART/DTEND/SUMMARY/LOCATION), filtre sur les événements à venir (`days`, borné), tri chronologique.
- Livrables : `agenda.rs`, route, `config/agenda.ics` d'exemple, tests sur ICS embarqué.

### Sprint 4.4 — Tâches (`integrations/tasks.rs`, `GET /api/tasks`)

- Lecture seule d'un fichier TOML local (`[[tasks]] title/done/due`).
- Livrables : `tasks.rs`, route, `config/tasks.toml` d'exemple, tests sur TOML embarqué.

### Sprint 4.5 — Assistant IA (`integrations/assistant.rs`, `POST /api/assist`)

- Fournisseurs : `stub` (local, démo/tests) et `openai-compatible` (HTTP sortant vers `endpoint`, clé lue dans la variable d'environnement `api_key_env`, jamais dans le TOML ni les logs).
- `POST /api/assist {"prompt": "..."}` : prompt vide → 400, trop long (`max_prompt_chars`) → 400, intégration désactivée → 503, échec amont → 502. Le contenu du prompt n'est jamais journalisé.
- Livrables : `assistant.rs`, route, tests (stub, parsing de réponse, clé absente → non configuré).

### Sprint 4.6 — Page web

- Sections météo, agenda, tâches, assistant (champ + réponse) et horloge client sur `web/index.html` + `app.js` (ES5/XHR, Android 6.0), polling des endpoints `/api/*`.
- Critères : sans jeton → 401 partout ; avec jeton → sections alimentées ; `cargo test` + `clippy` + `fmt` passent.
