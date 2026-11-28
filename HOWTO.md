# HOWTO — Guide de contribution

## Règle de base

- Une fonctionnalité = un commit.
- Avant chaque commit, exécuter systématiquement :

```bash
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

- `cargo fmt` et `cargo clippy` doivent passer **sans avertissement** avant tout commit.
- Pas de `println!` en production (utiliser `tracing`) ; aucun `unwrap()` hors des tests.
- Toute nouvelle dépendance doit être justifiée dans le message de commit.

## Skill RUST (installé dans l'épic 01, sprint 1.3)

Skill utilisé pour tout le développement Rust du projet : **`rust-mcp-server-generator`** (source `github/awesome-copilot`).

### Prérequis

- Node.js + `npx` (vérifié avec `node --version` / `npx --version`).

### Installation

```bash
npx skills add https://github.com/github/awesome-copilot --skill rust-mcp-server-generator --agent '*' -y
```

Vérification :

```bash
npx skills list   # doit afficher rust-mcp-server-generator (Project Skills)
```

Le skill est enregistré dans le projet sous `.agents/skills/rust-mcp-server-generator/`.

### Cas d'usage pendant le développement d'Archy

- Structure de projet Rust propre (`Cargo.toml`, `src/`, `tests/`), `.gitignore` avec `/target`.
- État partagé via `Arc<RwLock<T>>` (tokio), typé et `Clone`.
- Journalisation `tracing` (`info!`/`warn!`/`error!`), initialisée dans le binaire principal.
- Erreurs typées avec `Result` + `thiserror` côté bibliothèque, `anyhow` réservé au binaire.
- Tests unitaires par module + tests d'intégration dans `tests/` ; `cargo test` avant chaque commit.
- Documentation (doc comments) sur tous les items publics.

## Branches et épics

- `Master` : branche de déploiement utilisateur (tous les merges d'épic).
- Chaque épic `XX` travaille sur `epic-XX-<slug>` créée depuis le dernier push de l'épic précédente, puis est mergée dans `Master` après tests automatiques et manuels.
- Ne pas attendre d'approbation externe pour passer à l'épic suivante.
