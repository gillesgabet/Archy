# Instructions projet — Archy

## Contexte

Service développé en Rust, exécuté sur un PC (hub), qui collecte des métriques système, simule des raccourcis clavier sur demande, et sert une interface web légère consultée depuis un vieux téléphone Android 6.0 (navigateur, pas d'application native). Le téléphone sera connecté par USB ou au WI-FI du réseau domestique. Le téléphone agit comme tableau de bord et télécommande : métriques (CPU, GPU, RAM, températures), assistant IA avec entrée/sortie vocale, météo, heure, alarmes, agenda, tâches, etc.

## Règles techniques

- Langage : Rust (édition 2021). Tous les nouveaux modules en Rust sauf l'interface web (HTML/CSS/JS minimal).
- Asynchronisme : `tokio` comme runtime unique. Pas de blocage d'appels dans le contexte asynchrone.
- Crates privilégiées : `sysinfo` (métriques), `axum` (serveur HTTP/WebSocket), `serde`/`serde_json` (sérialisation), `enigo` (simulation clavier). Toute nouvelle dépendance doit être justifiée dans le message de commit ou la description.
- Cible minimale côté client : navigateur Android 6.0 (Chrome ancien). JavaScript ES5/ES6 de base, pas de framework, pas de bundler, pas de WASM côté client.
- Réseau : écoute limitée au réseau local (`0.0.0.0` interdit par défaut ; préférer l'IP locale explicite). Authentification par jeton partagé obligatoire pour tout point de terminaison.
- Sécurité de l'injection clavier : liste blanche explicite de raccourcis déclarés en configuration. Aucune injection de touches arbitraires à distance. Toute commande non listée est rejetée et journalisée.

## Architecture

- `collector/` : sondes système (lecture passive uniquement). Une sonde par source (CPU, GPU, RAM, température). Chaque sonde implémente le trait `Probe { fn poll(&self) -> Metric; }`.
- `server/` : serveur HTTP/WebSocket (axum). Expose `/api/metrics` (flux ou polling), `/api/command` (requêtes du téléphone), `/api/assist` (relais IA).
- `input/` : module d'injection clavier. Isolé, dépend uniquement de la liste blanche validée par le serveur.
- `integrations/` : adaptateurs externes (météo, agenda, tâches, IA). Un adaptateur = un trait commun, chaque source dans son fichier. Aucune logique métier dans les adaptateurs.
- `web/` : interface servie par le serveur Rust à `/`. Statique, sans dépendance de build.
- `config/` : configuration (fichier TOML) : adresse d'écoute, jeton, liste blanche des raccourcis, fréquences de collecte.

## Conventions de code

- Nommage anglais pour le code, commentaires en français acceptés.
- Erreurs : `thiserror` pour les erreurs applicatives, `anyhow` réservé au binaire principal. Aucun `unwrap()` hors des tests.
- Journalisation : crate `tracing`. Pas de `println!` dans le code de production.
- Tests : toute sonde, tout gestionnaire de requête et toute règle de la liste blanche doit avoir un test unitaire. `cargo test` doit passer avant tout commit.
- Formatage : `cargo fmt` et `cargo clippy` sans avertissement avant tout commit.

## Feuille de route par épics

Le projet est découpé en épics (voir `docs/epics/`) :

1. **Épic 01 — Fondations** : socle Rust (édition 2021, zéro dépendance), dépôt GitHub « Archy », installation du skill RUST (`rust-mcp-server-generator`, voir `HOWTO.md`).
2. **Épic 02 — Supervision du PC** : authentification par jeton, liste blanche de raccourcis, page web minimale, sondes CPU/RAM/GPU/DISQUE/température sur `/api/metrics`, configuration TOML, sondes additionnelles, seuils/alertes, historique en mémoire (~24 h).
3. **Épic 03 — Télécommande et productivité** : profils de raccourcis (Média, Présentation, Productivité, Système sûrs) exécutables via `POST /api/input`.
4. **Épic 04 — Intégrations externes et assistant** : météo (`GET /api/weather`), agenda ICS local (`GET /api/agenda`), tâches TOML locales (`GET /api/tasks`), relais IA (`POST /api/assist`) — traits communs dans `src/integrations/`, clés API via variables d'environnement uniquement.

### Règles de gestion git

- Une fois le dépôt opérationnel, la branche **`Master`** est la branche de déploiement utilisateur : tous les merges d'épic y sont intégrés.
- Chaque épic (02 à xx) crée sa branche depuis le dernier push de l'épic précédente (ex. `epic-02-supervision-pc` depuis `Master`, puis `epic-03-...` depuis `Master` après merge de l'épic 02).
- Chaque épic est testée automatiquement (`cargo test` + `clippy` + `fmt`) et manuellement avant merge.
- On ne bloque pas sur une approbation externe pour passer à l'épic suivante.
- Pour chaque épic, utiliser le skill RUST installé dans l'épic 01 (voir `HOWTO.md`).

## Ce qu'il ne faut pas faire

- Ne pas créer d'application Android native.
- Ne pas ajouter de base de données tant que l'historisation des métriques n'est pas explicitement demandée.
- Ne pas exposer le service sur Internet, ni ouvrir de port sur le routeur.
- Ne pas implémenter de contrôle clavier générique ; uniquement la liste blanche.
- Ne pas introduire de framework web côté client (React, Vue, etc.).
