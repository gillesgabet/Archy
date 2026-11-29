# HOWTO — Guide de contribution

> **RÈGLE ABSOLUE : zéro dépendance externe.** Aucune crate ne doit être ajoutée à `Cargo.toml` (`[dependencies]`, `[target...]`, `[dev-dependencies]` tous vides), même « standard » ou justifiée. HTTP, JSON, TOML, log, erreurs, sondes et injection clavier : modules internes uniquement (`src/`). Vérification avant chaque commit : `grep -A3 '^\[dependencies\]' Cargo.toml` → section vide, et `cargo tree` → vide.

## Règle de base

- Une fonctionnalité = un commit.
- **Zéro dépendance externe** : aucun `cargo add`, aucune crate externe. Si une fonctionnalité semble nécessiter une crate, elle est auto-développée dans `src/`.
- Avant chaque commit, exécuter systématiquement :

```bash
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

- `cargo fmt` et `cargo clippy` doivent passer **sans avertissement** avant tout commit.
- Pas de `println!` en production (utiliser `tracing`) ; aucun `unwrap()` hors des tests.
- Toute tentative d'ajout de dépendance externe est un blocage de merge (règle absolue, voir AGENTS.md).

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
