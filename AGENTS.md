# Instructions projet — Archy

> **RÈGLE ABSOLUE (révision) : ZÉRO dépendance externe.** Tout le code est auto-développé sur la bibliothèque standard Rust (`std`) uniquement. `Cargo.toml` ne déclare **aucune** dépendance : `[dependencies]` vide, pas de dépendance cible (`[target...]`), pas de dev-dependance. Aucune crate externe n'est autorisée (pas de serde, tokio, axum, sysinfo, enigo, thiserror, reqwest, tower, etc.), même « standard » ou justifiée. HTTP, JSON, TOML, journalisation, sondes système et injection clavier sont des **modules internes** (`src/http.rs`, `src/json.rs`, `src/toml.rs`, `src/log.rs`, `src/collector/`, `src/input/`). Toute violation bloque le merge.

## Contexte

Service développé en Rust, exécuté sur un PC (hub), qui collecte des métriques système, simule des raccourcis clavier sur demande, et sert une interface web légère consultée depuis un vieux téléphone Android 6.0 (navigateur, pas d'application native). Le téléphone sera connecté par USB ou au WI-FI du réseau domestique. Le téléphone agit comme tableau de bord et télécommande : métriques (CPU, GPU, RAM, températures), assistant IA avec entrée/sortie vocale, météo, heure, alarmes, agenda, tâches, etc.

## Règles techniques

- Langage : Rust (édition 2021). Tous les nouveaux modules en Rust sauf l'interface web (HTML/CSS/JS minimal).
- **Zéro dépendance externe (règle absolue, voir bandeau)** : `std` uniquement. Pas de runtime async externe : un thread par connexion HTTP (`std::thread`) + threads de collecte dédiés. Pas d'appel bloquant dans un thread de service au-delà du traitement de la requête elle-même.
- Remplaçants internes obligatoires :
  - `src/http.rs` : serveur HTTP/1.1 et client HTTP (remplace axum/reqwest) ;
  - `src/json.rs` : sérialisation/parseur JSON (remplace serde_json) ;
  - `src/toml.rs` : parseur TOML (sous-ensemble : sections, `[[array-of-tables]]`, chaînes/entiers/flottants/booléens) pour la configuration (remplace toml/serde) ;
  - `src/log.rs` : journalisation structurée par niveaux via `ARCHY_LOG` (remplace tracing) ;
  - `src/collector/` : sondes en lecture seule via `/proc`, `/sys` (Linux) et commandes OS (`powershell`/`Get-CimInstance`, `df`, `lspci`, `nvidia-smi`) — jamais de bibliothèque système externe (remplace sysinfo) ;
  - `src/input/executor.rs` : injection clavier via outils OS uniquement — sous Windows, PowerShell avec `keybd_event` (user32) et `SendMessage(WM_SYSCOMMAND, SC_MONITORPOWER)` (remplace enigo) ; ailleurs, simulation journalisée.
- Cible minimale côté client : navigateur Android 6.0 (Chrome ancien). JavaScript ES5/ES6 de base, pas de framework, pas de bundler, pas de WASM côté client.
- Réseau : écoute limitée au réseau local (`0.0.0.0` interdit par défaut ; préférer l'IP locale explicite). Authentification par jeton partagé obligatoire pour tout point de terminaison.
- Sécurité de l'injection clavier : liste blanche explicite de raccourcis déclarés en configuration. Aucune injection de touches arbitraires à distance. Toute commande non listée est rejetée et journalisée.

## Architecture

- `collector/` : sondes système (lecture passive uniquement). Une sonde par source (CPU, GPU, RAM, température). Chaque sonde implémente le trait `Probe { fn poll(&self) -> Metric; }`.
- `server/` : serveur HTTP interne (std). Expose `/api/metrics` (polling), `/api/input` (requêtes du téléphone), `/api/assist` (relais IA), `/api/weather`, `/api/agenda`, `/api/tasks`, `/api/alerts`.
- `input/` : module d'injection clavier. Isolé, dépend uniquement de la liste blanche validée par le serveur.
- `integrations/` : adaptateurs externes (météo, agenda, tâches, IA). Un adaptateur = un trait commun, chaque source dans son fichier. Aucune logique métier dans les adaptateurs.
- `web/` : interface servie par le serveur Rust à `/`. Statique, sans dépendance de build.
- `config/` : configuration (fichier TOML) : adresse d'écoute, jeton, liste blanche des raccourcis, fréquences de collecte.

## Conventions de code

- Nommage anglais pour le code, commentaires en français acceptés.
- Erreurs : `impl std::error::Error` + `Display` écrits à la main (pas de crate d'erreurs). Aucun `unwrap()` hors des tests.
- Journalisation : module interne `src/log.rs`. Pas de `println!` dans le code de production.
- Tests : toute sonde, tout gestionnaire de requête et toute règle de la liste blanche doit avoir un test unitaire. `cargo test` doit passer avant tout commit. Les tests d'intégration lancent le vrai serveur sur `127.0.0.1:0` et parlent HTTP via `std::net::TcpStream`.
- Formatage : `cargo fmt` et `cargo clippy` sans avertissement avant tout commit.
- **Vérification 0 dépendance avant tout commit** : `grep -A5 '^\[dependencies\]' Cargo.toml` doit montrer une section vide.

## Feuille de route par épics

Le projet est découpé en épics (voir `docs/epics/`) :

1. **Épic 01 — Fondations** : socle Rust (édition 2021, zéro dépendance), dépôt GitHub « Archy », installation du skill RUST (`rust-mcp-server-generator`, voir `HOWTO.md`).
2. **Épic 02 — Supervision du PC** : authentification par jeton, liste blanche de raccourcis, page web minimale, sondes CPU/RAM/GPU/DISQUE/température sur `/api/metrics`, configuration TOML, sondes additionnelles, seuils/alertes, historique en mémoire (~24 h).
3. **Épic 03 — Télécommande et productivité** : profils de raccourcis (Média, Présentation, Productivité, Système sûrs) exécutables via `POST /api/input`.
4. **Épic 04 — Intégrations externes et assistant** : météo (`GET /api/weather`), agenda ICS local (`GET /api/agenda`), tâches TOML locales (`GET /api/tasks`), relais IA (`POST /api/assist`).
5. **Épic 05 — Zéro dépendance** : règle absolue dans tous les documents, puis réécriture complète sur `std` uniquement (HTTP, JSON, TOML, log, sondes, injection clavier, client HTTP internes).

### Règles de gestion git

- La branche **`Master`** est la branche de déploiement utilisateur : tous les merges d'épic y sont intégrés.
- Chaque épic (02 à xx) crée sa branche depuis le dernier push de l'épic précédente.
- Chaque épic est testée automatiquement (`cargo test` + `clippy` + `fmt`) et manuellement avant merge.
- On ne bloque pas sur une approbation externe pour passer à l'épic suivante.
- Pour chaque épic, utiliser le skill RUST installé dans l'épic 01 (voir `HOWTO.md`).

## Ce qu'il ne faut pas faire

- **Ne jamais ajouter de dépendance externe** (règle absolue) : pas de crate, même pour HTTP/JSON/TOML/log/erreurs — tout est auto-développé dans `src/`.
- Ne pas créer d'application Android native.
- Ne pas ajouter de base de données tant que l'historisation des métriques n'est pas explicitement demandée.
- Ne pas exposer le service sur Internet, ni ouvrir de port sur le routeur.
- Ne pas implémenter de contrôle clavier générique ; uniquement la liste blanche.
- Ne pas introduire de framework web côté client (React, Vue, etc.).
- Ne pas utiliser de dépendance externe.
