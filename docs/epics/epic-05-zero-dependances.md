# Épic 5 — Zéro dépendance externe (règle absolue)

## Objectif

Appliquer la règle absolue « **0 dépendance externe, tout est auto-développé** » :

1. **Documents** : la règle est inscrite dans `AGENTS.md` (bandeau + règles techniques + conventions + « ce qu'il ne faut pas faire »), `README.md`, `HOWTO.md`, `HELPBOOK.md`, et en bandeau de révision dans chaque `docs/epics/epic-0X-*.md`.
2. **Code** : `Cargo.toml` declare `[dependencies]` vide (aucune dépendance cible ni dev). Tout le code existant est réécrit sur `std` uniquement :

| Avant (crate) | Après (interne, std) |
|---|---|
| axum / tokio | `src/http.rs` : serveur HTTP/1.1 (thread par connexion) + `src/server/` |
| serde / serde_json | `src/json.rs` : `Value`, sérialisation + parseur |
| toml | `src/toml.rs` : parseur TOML (sous-ensemble) pour `config/` |
| tracing / tracing-subscriber | `src/log.rs` : niveaux via `ARCHY_LOG`, horodatage UTC |
| thiserror / anyhow | `impl std::error::Error` + `Display` à la main |
| sysinfo | `src/collector/` : `/proc`, `/sys` (Linux) + commandes OS lecture seule (Windows : PowerShell `Get-CimInstance`) |
| enigo | `src/input/executor.rs` : Windows → PowerShell `keybd_event` (user32) + `SendMessage(SC_MONITORPOWER)` ; ailleurs simulation journalisée |
| reqwest | `src/http.rs` : client HTTP/1.1 (`TcpStream`) pour `http://` ; `https://` via l'outil OS `curl` si présent, sinon erreur explicite |
| tower (dev) | tests d'intégration : vrai serveur sur `127.0.0.1:0`, requêtes via `std::net::TcpStream` |

## Sprints

### Sprint 5.1 — Règle dans tous les documents .md

- Bandeau « RÈGLE ABSOLUE : zéro dépendance externe » dans `AGENTS.md`, `README.md`, `HOWTO.md`, `HELPBOOK.md` et chaque `docs/epics/epic-0X-*.md` (révision) ; `HOWTO.md` : vérification `grep '^\[dependencies\]' Cargo.toml` avant chaque commit.

### Sprint 5.2 — Modules internes de base

- `src/log.rs`, `src/json.rs`, `src/toml.rs`, `src/timeutil.rs`, `src/http.rs` (serveur + client), chacun avec tests unitaires.

### Sprint 5.3 — Réécriture du domaine (config, collector, input, integrations, server, main)

- Même API externe (endpoints, JSON, format TOML) pour ne rien casser côté téléphone ; probes lecture passive uniquement ; injection clavier toujours limitée à la liste blanche.

### Sprint 5.4 — Tests + qualité

- `cargo test` (unitaires + intégration loopback), `clippy -D warnings`, `fmt`, test manuel loopback, puis merge dans `Master`.
- Critère absolu : `Cargo.toml` sans aucune dépendance, `cargo tree` vide.
