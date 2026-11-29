> **RÉVISION (épic 05) — RÈGLE ABSOLUE : zéro dépendance externe.** Toute fonctionnalité est auto-développée sur `std` uniquement ; les références à des crates externes ci-dessous (axum, tokio, serde, sysinfo, enigo, reqwest, etc.) sont remplacées par les modules internes (`src/http.rs`, `src/json.rs`, `src/toml.rs`, `src/log.rs`, `src/collector/`, `src/input/`). Voir `docs/epics/epic-05-zero-dependances.md`.

# Épic 2 — Supervision du PC (PROJET.md §4.2)

## Objectif

Livrer l'intégralité du domaine « Supervision du PC » défini au §4.2 de PROJET.md : authentification par jeton sur tous les endpoints, liste blanche de raccourcis clavier avec rejet et journalisation, page web minimale sur `/`, sondes CPU/RAM/GPU/DISQUE/température exposées sur `/api/metrics`, configuration TOML, sondes additionnelles (réseau, batterie/UPS, processus), seuils et alertes configurables, et historique en mémoire (~24 h) pour tracer des courbes. Cet épic couvre le « squelette validé » et les étapes 8-11 de la feuille de route (PROJET.md §7).

Ordre de livraison effectif (PROJET.md §7) : la configuration TOML (sprint 2.5) est un prérequis des sprints 2.1 (jeton) et 2.2 (liste blanche) — elle est donc réalisée en premier, suivie du jeton, de la sonde CPU et de la page web (étape 8), puis de la liste blanche avec 5 raccourcis de base (étape 9), des sondes additionnelles (étape 10), des seuils/alertes et de l'historique (étape 11). Les sprints sont numérotés dans l'ordre des éléments énumérés au §4.2.

Références techniques : TECHNIQUE.md §2 (architecture, trait `Probe`), §3.1 (ring buffer), §4 (TOML), §5 (API et authentification), §6 (sécurité), §7 (sondes par plateforme), §8 (frontend compatible Android 6.0), §9 (tâches de fond), §10 (tests et qualité).

## Sprints

### Sprint 2.1 — Authentification par jeton sur tous les endpoints

- **Correspondance** : §4.2, élément « Authentification par jeton sur tous les endpoints » ; feuille de route étape 8 (jeton) ; TECHNIQUE.md §5.1, §6.1.
- **Objectif** : mettre en place le middleware d'authentification : header `Authorization: Bearer <token>`, accepté aussi en query `?token=...` pour les fichiers statiques et EventSource ; comparaison en temps constant ; échec → `401` + `tracing::warn!`.
- **Livrables** : `src/server/auth.rs`, application du middleware sur toutes les routes y compris les statiques, tests d'intégration (401 sans token, 401 mauvais token, 200 avec bon token sur `/`, `/api/metrics` et un fichier statique).
- **Critères d'acceptation** : aucune ressource servie sans jeton valide ; journalisation des échecs ; `cargo test` + `clippy` + `fmt` passent.

### Sprint 2.2 — Liste blanche de raccourcis clavier + rejet/journalisation

- **Correspondance** : §4.2, élément « Liste blanche de raccourcis clavier avec rejet + journalisation des commandes non déclarées » ; feuille de route étape 9 (liste blanche + 5 raccourcis de base + tests) ; TECHNIQUE.md §5.2, §6.2, §10.
- **Objectif** : moteur de liste blanche (`input/`) : structure `Shortcut { id, profil, keys, action }`, route `POST /api/input` recevant une **clé** de raccourci (jamais de commande en clair), exécution via `executor.rs` isolé par plateforme (Windows : SendInput), rejet `403` + `tracing::warn!` si non déclaré. 5 raccourcis de base déclarés dans le TOML (étape 9). Un test unitaire par entrée de la liste blanche.
- **Livrables** : `src/input/{mod,shortcut,executor}.rs`, `src/server/routes_input.rs`, 5 raccourcis de base dans `config/default.toml` + leurs tests unitaires.
- **Critères d'acceptation** : tout raccourci non déclaré → 403 et log ; aucun passage de commande arbitraire depuis le client ; un test par entrée de liste blanche ; `cargo test` + `clippy` + `fmt` passent.

### Sprint 2.3 — Page web minimale servie sur `/`

- **Correspondance** : §4.2, élément « Page web minimale servie sur `/` » ; feuille de route étape 8 (page web) ; TECHNIQUE.md §5.2, §8.
- **Objectif** : servir les fichiers statiques `web/` (page unique `index.html` + `app.js` + `style.css`) derrière l'auth par jeton. JS ES5/ES6 uniquement, `XMLHttpRequest` (pas de `fetch` non polyfillé), compatible navigateur Android 6.0.
- **Livrables** : `src/server/static_files.rs`, `web/index.html`, `web/app.js`, `web/style.css` — page minimale avec champ de saisie du token et affichage des métriques de `/api/metrics`.
- **Critères d'acceptation** : la page se charge depuis un navigateur Android 6.0 avec le token et affiche les métriques ; sans token → 401 ; `cargo test` + `clippy` + `fmt` passent.

### Sprint 2.4 — Sondes de base CPU/RAM/GPU/DISQUE/température sur `/api/metrics`

- **Correspondance** : §4.2, élément « Sonde CPU/RAM/GPU/DISQUE/température exposée sur `/api/metrics` » ; feuille de route étape 8 (sonde CPU Windows prioritaire) ; TECHNIQUE.md §2.2, §5.2, §7, §9.
- **Objectif** : implémenter le trait `Probe { fn name(); fn poll() -> Metric; }`, le registre des sondes actives, la tâche de collecte périodique (`interval_secs`), et la route `GET /api/metrics`. Cible Windows d'abord, sonde CPU prioritaire, puis RAM, GPU, disque, températures.
- **Livrables** : `src/collector/{mod,cpu,ram,gpu,disk,temperature}.rs`, `src/server/routes_metrics.rs`, `src/server/state.rs` (AppState partagé), `Metric` sérialisable en JSON.
- **Critères d'acceptation** : `/api/metrics` (avec token) renvoie les métriques courantes de chaque sonde active en JSON ; chaque sonde activable/désactivable via `[modules]` ; `cargo test` + `clippy` + `fmt` passent.

### Sprint 2.5 — Configuration TOML (IP locale, jeton, liste blanche, fréquences de collecte)

- **Correspondance** : §4.2, élément « Configuration TOML (IP locale, jeton, liste blanche, fréquences de collecte) » ; feuille de route étape 8 (TOML) ; TECHNIQUE.md §4.
- **Objectif** : charger `config/default.toml` au démarrage et valider la configuration : IP d'écoute valide et non wildcard (jamais `0.0.0.0`), token non vide, fréquences de collecte (`[collector] interval_secs`), chaque raccourci de la liste blanche référence une action connue.
- **Livrables** : `src/config/mod.rs`, `src/config/schema.rs` (structures Serde), `config/default.toml` minimal (`[server]` listen_ip/port/token, `[collector]` interval_secs, `[input.shortcuts]`), tests unitaires de validation (IP wildcard rejetée, token vide rejeté, raccourci inconnu rejeté).
- **Critères d'acceptation** : le binaire refuse de démarrer sur une config invalide avec un message d'erreur explicite ; `cargo test` + `clippy` + `fmt` passent.

### Sprint 2.6 — Sondes additionnelles (une par fichier dans `collector/`)

- **Correspondance** : §4.2, élément « Sondes additionnelles (une par fichier dans `collector/`) : GPU, RAM, disques, températures, réseau, batterie/UPS, processus (top consommateurs, lecture seule) » ; feuille de route étape 10 ; TECHNIQUE.md §2.2, §7.
- **Objectif** : garantir le découpage « une sonde = un fichier » derrière le trait `Probe` : consolider GPU/RAM/disques/températures si la version du sprint 2.4 était allégée, et ajouter réseau (`network.rs`), batterie/UPS (`battery.rs`), processus top consommateurs en lecture seule (`process.rs`). Chaque sonde activable/désactivable via `[modules]`. Windows prioritaire.
- **Livrables** : `src/collector/{network,battery,process}.rs` (+ compléments des sondes existantes), tests unitaires par sonde, métriques exposées via `/api/metrics`.
- **Critères d'acceptation** : chaque sonde active publie sa `Metric` dans `/api/metrics` ; processus en lecture seule uniquement ; `cargo test` + `clippy` + `fmt` passent.

### Sprint 2.7 — Seuils et alertes configurables

- **Correspondance** : §4.2, élément « Seuils et alertes configurables (ex. CPU > 90 % pendant 5 min) → notification sur le téléphone et/ou exécution d'un raccourci listé » ; feuille de route étape 11 ; TECHNIQUE.md §4, §5.2.
- **Objectif** : section `[alerts]` du TOML (`metric`, `gt`, `for_secs`, `notify`, `shortcut`) ; moteur d'évaluation périodique sur les métriques collectées ; notification envoyée à la page web ouverte (téléphone) et/ou exécution d'un raccourci de la liste blanche ; route `GET /api/alerts` listant les alertes déclenchées.
- **Livrables** : moteur d'alertes (tâche de fond), `GET /api/alerts`, config `[alerts]` exemple dans `default.toml`, tests (seuil franchi → alerte levée après `for_secs` ; raccourci listé exécuté).
- **Critères d'acceptation** : alerte déclenchée après la durée configurée, notifiée sur la page web, journalisée ; aucune exécution de raccourci non listé ; `cargo test` + `clippy` + `fmt` passent.

### Sprint 2.8 — Historique en mémoire (ring buffer ~24 h) et courbes

- **Correspondance** : §4.2, élément « Historique en mémoire (ring buffer ~24 h) pour tracer des courbes sur la page web » ; feuille de route étape 11 ; TECHNIQUE.md §3.1, §5.2, §8.
- **Objectif** : ring buffer borné `VecDeque<Metric>` (~24 h, `ring_buffer_hours`), alimenté par le collecteur, exposé via `GET /api/metrics/history`, et rendu sous forme de courbes sur la page web (canvas ou SVG, compatible Android 6.0). Pas de base de données, mémoire uniquement.
- **Livrables** : ring buffer dans `AppState`, route history dans `src/server/routes_metrics.rs`, courbes dans `web/app.js`, tests (capacité bornée, ordonnancement temporel).
- **Critères d'acceptation** : `/api/metrics/history` renvoie l'historique borné ; la page web trace les courbes ; `cargo test` + `clippy` + `fmt` passent.
