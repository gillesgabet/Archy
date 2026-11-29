# Archy

> **Branche `Python-test`** : cette branche porte le projet en **Python (stdlib uniquement)** car la compilation Rust échoue dans certains environnements de développement. Voir `docs/epics/epic-06-python-test-branch.md`. Sur `Master`, le projet reste en Rust.

> **RÈGLE ABSOLUE : zéro dépendance externe.** Tout est auto-développé sur la bibliothèque standard Rust (`std`) uniquement — `Cargo.toml` ne déclare aucune dépendance. Serveur HTTP, JSON, TOML, journalisation, sondes système et injection clavier sont des modules internes (`src/http.rs`, `src/json.rs`, `src/toml.rs`, `src/log.rs`, `src/collector/`, `src/input/`).

Hub local en Rust exécuté sur un PC qui collecte des métriques système (CPU, GPU, RAM, disques, températures, réseau, batterie, processus), simule des raccourcis clavier **uniquement depuis une liste blanche déclarée en configuration**, relaie un assistant IA et des intégrations (météo, agenda, tâches), et sert une interface web légère consultée depuis un téléphone Android 6.0 (navigateur uniquement, aucune application native).

Le téléphone, connecté en USB ou au WI-FI domestique, agit comme tableau de bord et télécommande.

## Démarrage rapide

```bash
cargo build --release
./target/release/archy --config config/default.toml
```

Puis ouvrir `http://<ip-locale-du-hub>:<port>/?token=<jeton>` depuis le téléphone.

## Sécurité

- Écoute limitée au réseau local : l'IP d'écoute est explicite (jamais `0.0.0.0`, rejetée au démarrage).
- Authentification par jeton partagé obligatoire sur **tous** les endpoints (`Authorization: Bearer <token>` ou `?token=...`).
- Injection clavier : le client envoie une **clé** de raccourci déclarée dans le TOML, jamais une combinaison en clair. Toute commande non listée → `403` + journalisation.

## Dépôt et branches

- `main` : branche principale (socle de l'épic 01).
- `Master` : branche de déploiement utilisateur, tous les merges d'épic y aboutissent.
- `epic-XX-*` : une branche par épic, créée depuis le dernier push de l'épic précédente.

Voir `AGENTS.md` (règles du projet), `HOWTO.md` (contribution + skill RUST) et `docs/epics/` (découpage en épics).

## Tests et qualité

Avant tout commit :

```bash
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```
