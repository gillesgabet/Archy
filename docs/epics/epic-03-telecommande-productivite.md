> **RÉVISION (épic 05) — RÈGLE ABSOLUE : zéro dépendance externe.** Toute fonctionnalité est auto-développée sur `std` uniquement ; les références à des crates externes ci-dessous (axum, tokio, serde, sysinfo, enigo, reqwest, etc.) sont remplacées par les modules internes (`src/http.rs`, `src/json.rs`, `src/toml.rs`, `src/log.rs`, `src/collector/`, `src/input/`). Voir `docs/epics/epic-05-zero-dependances.md`.

# Épic 3 — Télécommande et productivité (PROJET.md §4.3)

## Objectif

Déployer les profils de raccourcis clavier déclarés dans la configuration TOML, groupés par profil (Média, Présentation, Productivité, Système sûrs), exécutables à distance via `POST /api/input`. Chaque entrée de la liste blanche fait l'objet d'un test unitaire. Feuille de route : étape 9 — les 5 raccourcis de base sont livrés par l'épic 2 (sprint 2.2) ; cet épic déploie les profils complets. Prérequis : sprint 2.2 (moteur de liste blanche + `POST /api/input`) stable.

Références techniques : TECHNIQUE.md §5.2 (`POST /api/input`), §6 (liste blanche stricte, actions sûres uniquement), §10 (un test par entrée).

Règle absolue : le client envoie une **clé** de raccourci déclarée dans le TOML, jamais de combinaison ou commande en clair. Actions système limitées aux actions sûres (verrouiller la session, éteindre l'écran) — jamais d'arrêt machine arbitraire.

## Sprints

### Sprint 3.1 — Profil Média

- **Correspondance** : §4.3, groupe « Média : play/pause, précédent/suivant, volume, muet ».
- **Objectif** : déclarer et exécuter les raccourcis média (play/pause, précédent, suivant, volume haut/bas, muet) via la liste blanche et `POST /api/input`.
- **Livrables** : entrées `[input.shortcuts]` profil `media` dans `default.toml`, exécution via `input/executor.rs` (Windows : SendInput, isolé plateforme), un test unitaire par entrée, boutons correspondants sur la page web.
- **Critères d'acceptation** : chaque raccourci média exécute l'action attendue ; entrée non déclarée → 403 + log ; tests unitaires par entrée ; `cargo test` + `clippy` + `fmt` passent.

### Sprint 3.2 — Profil Présentation

- **Correspondance** : §4.3, groupe « Présentation : diapos suivante/précédente, mode diaporama, pointeur laser ».
- **Objectif** : déclarer et exécuter les raccourcis de présentation (diapo suivante/précédente, début/fin de diaporama, pointeur laser).
- **Livrables** : entrées `[input.shortcuts]` profil `presentation`, tests unitaires par entrée, boutons page web.
- **Critères d'acceptation** : idem sprint 3.1 (test par entrée, rejet 403 des non déclarés).

### Sprint 3.3 — Profil Productivité

- **Correspondance** : §4.3, groupe « Productivité : copier/coller, annuler, rechercher, nouvel onglet, fermer l'onglet ».
- **Objectif** : déclarer et exécuter les raccourcis de productivité (copier, coller, annuler, rechercher, nouvel onglet, fermer l'onglet).
- **Livrables** : entrées `[input.shortcuts]` profil `productivity`, tests unitaires par entrée, boutons page web.
- **Critères d'acceptation** : idem sprint 3.1.

### Sprint 3.4 — Profil Système (sûrs uniquement)

- **Correspondance** : §4.3, groupe « Système (sûrs) : verrouiller la session, éteindre l'écran — jamais d'arrêt machine arbitraire ».
- **Objectif** : déclarer et exécuter les seules actions système autorisées : verrouillage de session et extinction de l'écran. Aucune autre action système n'est exposable.
- **Livrables** : entrées `[input.shortcuts]` profil `system` limitées à `lock_session` et `screen_off`, tests unitaires par entrée, boutons page web, journalisation des exécutions (action sensible).
- **Critères d'acceptation** : seules les actions sûres sont exécutables ; toute tentative hors liste → 403 + `tracing::warn!` ; `cargo test` + `clippy` + `fmt` passent.
