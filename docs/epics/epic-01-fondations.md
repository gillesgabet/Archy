> **RÉVISION (épic 05) — RÈGLE ABSOLUE : zéro dépendance externe.** Toute fonctionnalité est auto-développée sur `std` uniquement ; les références à des crates externes ci-dessous (axum, tokio, serde, sysinfo, enigo, reqwest, etc.) sont remplacées par les modules internes (`src/http.rs`, `src/json.rs`, `src/toml.rs`, `src/log.rs`, `src/collector/`, `src/input/`). Voir `docs/epics/epic-05-zero-dependances.md`.

# Épic 1 — Fondations (PROJET.md §4.1)

## Objectif

Mettre en place l'environnement de développement de HTM **avant tout code applicatif** : socle de développement Rust, dépôt GitHub « Archy », et installation du skill RUST MCP. Cet épic correspond aux étapes 1-3 de la feuille de route (PROJET.md §7) : description du projet, cahier technique, préparation du socle de développement — avec la règle d'or « aucune dépendance externe sans autorisation » (TECHNIQUE.md §1).

Références : PROJET.md §4.1, §7 (étapes 1-3), §8 (documentation associée) ; TECHNIQUE.md §1 (stack), §2.1 (arborescence), §10 (tests et qualité), §11 (build) ; OBJECTIFS.md §7 (étapes 1-3 et rédaction de README/HELPBOOK/HOWTO).

## Sprints

### Sprint 1.1 — Socle de développement Rust

- **Correspondance** : §4.1, élément « Socle de développement RUST » ; feuille de route étape 3 (préparer le socle, aucune dépendance externe sans autorisation).
- **Objectif** : initialiser le projet Rust (edition 2021) avec l'arborescence source prévue (TECHNIQUE.md §2.1) et la chaîne qualité `cargo test` + `cargo clippy` + `cargo fmt` avant chaque commit. Le socle démarre avec la bibliothèque standard seule : aucune crate externe tant que les dépendances ne sont pas autorisées (TECHNIQUE.md §1, §12 point 1).
- **Livrables** : `Cargo.toml` (edition 2021, zéro dépendance), `src/main.rs` (binaire minimal qui démarre et s'arrête proprement), arborescence `src/{collector,server,input,integrations,config}/` avec modules déclarés vides, répertoires `config/`, `web/`, `tests/`.
- **Critères d'acceptation** : `cargo build` produit un binaire fonctionnel ; `cargo test`, `cargo clippy` et `cargo fmt --check` passent sur le socle ; `Cargo.toml` ne déclare aucune dépendance externe.

### Sprint 1.2 — Création du repository GitHub « Archy »

- **Correspondance** : §4.1, élément « Créer repository github https://github.com/gillesgabet/Archy » ; PROJET.md §8 (documentation associée à la racine du dépôt).
- **Objectif** : créer le dépôt distant `https://github.com/gillesgabet/Archy`, initialiser le dépôt local, pousser le socle du sprint 1.1 sur la branche principale, et poser les documents racine exigés par PROJET.md §8.
- **Livrables** : dépôt GitHub créé sous `gillesgabet/Archy` ; `.gitignore` (`target/`, binaires) ; `README.md` (présentation rapide du projet), `HELPBOOK.md` (guide utilisateur / FAQ, squelette), `HOWTO.md` (guide de contribution : une fonctionnalité = un commit, `cargo test` + `clippy` + `fmt` systématiques avant commit) ; historique git local initialisé et premier push effectué.
- **Critères d'acceptation** : `git remote -v` pointe vers `https://github.com/gillesgabet/Archy` ; le contenu du sprint 1.1 est poussé et visible sur GitHub ; `README.md`, `HELPBOOK.md` et `HOWTO.md` existent à la racine du dépôt.

### Sprint 1.3 — Installation du skill RUST MCP

- **Correspondance** : §4.1, élément « Install skill RUST MCP : npx skills add https://github.com/github/awesome-copilot --skill rust-mcp-server-generator ».
- **Objectif** : installer le skill `rust-mcp-server-generator` depuis awesome-copilot avec la commande prescrite, vérifier qu'il est bien enregistré dans l'environnement de développement, et documenter son usage pour le développement Rust de HTM.
- **Livrables** : prérequis Node.js/npx vérifié ; skill installé via `npx skills add https://github.com/github/awesome-copilot --skill rust-mcp-server-generator` et présent dans la liste des skills installés ; section dédiée dans `HOWTO.md` (commande d'installation, prérequis, cas d'usage du skill RUST MCP pendant le développement de HTM).
- **Critères d'acceptation** : la commande d'installation s'exécute sans erreur et le skill apparaît comme installé ; `HOWTO.md` documente la procédure et les cas d'usage.
