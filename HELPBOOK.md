# HELPBOOK — Guide utilisateur / FAQ (squelette)

> **Projet 100 % auto-développé** : zéro dépendance externe, `std` uniquement (voir `AGENTS.md`).

## Comment se connecter depuis le téléphone ?

1. Le PC hub exécute `archy` avec `config/default.toml`.
2. Depuis le téléphone (WI-FI domestique ou USB), ouvrir `http://<ip-locale-du-hub>:<port>/?token=<jeton>`.
3. Saisir le jeton dans la page si demandé. Le jeton est stocké localement dans le navigateur (`localStorage`).

## Que signifient les codes d'erreur ?

- `401` : jeton manquant ou invalide. Vérifier le jeton dans `config/default.toml` (`[server] token`).
- `403` : raccourci non déclaré dans la liste blanche `[input.shortcuts]`. Aucune injection clavier hors liste blanche n'est possible.
- `400` : requête mal formée (JSON invalide, clé inconnue, etc.).

## Où voir les métriques ?

- Page web `/` : métriques courantes + courbes (historique ~24 h en mémoire), météo, agenda, tâches, assistant, télécommande.
- API : `GET /api/metrics` (courant), `GET /api/metrics/history?probe=cpu` (historique), `GET /api/alerts` (alertes déclenchées), `POST /api/input` (raccourci whitelisté), `GET /api/weather`, `GET /api/agenda?days=N`, `GET /api/tasks`, `POST /api/assist` (relais IA). Toutes protégées par jeton.

## Comment ajouter un raccourci ?

Déclarer une entrée dans `[input.shortcuts]` de `config/default.toml` (profil, action connue), puis redémarrer. Un test unitaire est requis par entrée de liste blanche (voir `HOWTO.md`).

## FAQ

- **Le service est-il exposé sur Internet ?** Non. L'écoute est limitée à une IP locale explicite ; aucun port n'est ouvert sur le routeur.
- **Puis-je envoyer une combinaison de touches arbitraire ?** Non. Seules les clés déclarées dans le TOML sont exécutables.
- **Les métriques sont-elles historisées en base de données ?** Non. Historique en mémoire uniquement (ring buffer ~24 h), aucune base de données.
