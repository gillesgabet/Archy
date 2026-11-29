# Branche « Python test » (port Python de tout le projet)

## Contexte

La compilation Rust échoue dans l'environnement de développement de l'utilisateur.
Cette branche porte **l'intégralité du projet en Python**, sur la **bibliothèque
standard uniquement** (règle « 0 dépendance externe » conservée : aucun `pip install`).

- Branche demandée : `Python test` → nom invalide en git (les espaces sont interdits
  dans les refnames), branche créée sous **`Python-test`**, depuis `origin/Master`.
- `Master` reste la version Rust de référence ; cette branche est un port parallèle.

## Contenu du port (miroir 1:1 de la version Rust)

| Rust (Master) | Python (cette branche) |
|---|---|
| `src/http.rs` (serveur) | `archy/server.py` : `http.server.ThreadingHTTPServer`, routeur + auth jeton (hmac.compare_digest) sur toutes les routes |
| client HTTP interne | `archy/httpclient.py` : `urllib.request` (http **et** https via TLS stdlib) |
| `src/json.rs` | `json` (stdlib) |
| `src/toml.rs` | `tomllib` (stdlib, Python ≥ 3.11) + `archy/config.py` (mêmes règles de validation, exit 2 si invalide) |
| `src/log.rs` | `archy/log.py` (niveaux `ARCHY_LOG`, horodatage UTC) |
| `src/collector/` | `archy/collector.py` : `/proc`, `/sys`, `df` (Linux), `subprocess` PowerShell `Get-CimInstance` (Windows) — cpu, ram, gpu, disk, temperature, network, battery, process |
| `src/input/` | `archy/input.py` : liste blanche (clé uniquement, 403 + log sinon), Windows → PowerShell `keybd_event`/`SendMessage`, ailleurs simulation |
| `src/integrations/` | `archy/integrations.py` : météo (open-meteo sans clé + static), agenda ICS, tâches TOML, assistant (stub + HTTP, clé API via env uniquement) |
| `src/server/alerts.rs` | `archy/alerts.py` : même moteur (for_secs, réarmement, raccourci whitelisté) |
| ring buffer ~24 h | `collector.HistoryBuffer` (`collections.deque(maxlen=...)`) |

API identique : mêmes routes (`/`, `/api/metrics`, `/api/metrics/history`, `/api/input`,
`/api/alerts`, `/api/weather`, `/api/agenda`, `/api/tasks`, `/api/assist`), mêmes JSON,
même `config/default.toml`, même `web/` (ES5, inchangé), mêmes fixtures.

## Lancement

```bash
python3 -m archy --config config/default.toml
# ou
python3 archy.py --config config/default.toml
```

## Tests (stdlib unittest, 0 dépendance)

```bash
python3 -m unittest discover -s tests -v
```

Tests d'intégration : le vrai serveur tourne sur `127.0.0.1:0`, requêtes via `http.client`.
