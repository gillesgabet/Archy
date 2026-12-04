# trello-backlog-agent

Agent Mistral (SDK `mistralai-agents`) qui synchronise un backlog projet depuis Google Drive vers Trello.

## Ce qu'il fait

1. Lit `DEVBOOK.md` (description du projet) et les fichiers `SPxxUSxx.md` (user stories) sur le Google Drive de l'utilisateur via le connecteur `google_drive_mcp`.
2. Crée si besoin l'espace de travail Trello du projet, le board, et la liste obligatoire `Description du projet`.
3. Crée/met à jour une liste Trello par sprint (`SPxx`).
4. Crée/met à jour une carte par user story, avec une description structurée : `Description`, `Objectifs`, `Livrable`, `Critères d'acceptation`.

## Prérequis

- Connecteur **google_drive_mcp** connecté dans Mistral Studio (compte Google de l'utilisateur).
- Deux secrets dans le gestionnaire de secrets du workspace Mistral Studio :
  - `TRELLO_API_KEY` : clé API Trello (https://trello.com/power-ups/admin)
  - `TRELLO_TOKEN` : token utilisateur Trello (scope `read,write`, longue durée)
  Ces valeurs ne passent jamais dans le code ni dans le chat.

## Développement local

```bash
uv sync
TRELLO_API_KEY=... TRELLO_TOKEN=... uv run --env-file .env python main.py
uv run agents chat          # chat local
```

## Déploiement géré (Mistral Cloud)

```bash
git push                 # le déploiement build le commit poussé
mistral agents deploy --secret-binding TRELLO_API_KEY=secret:workspace:TRELLO_API_KEY --secret-binding TRELLO_TOKEN=secret:workspace:TRELLO_TOKEN
```

## Interagir avec l'agent déployé via Vibe

- **Vibe Code Web** : après le déploiement, le lien « Try the agent » ouvre une session de chat directement dans Vibe. Sinon, dans Vibe, charge l'agent par nom : `agents.Agent.load_from(agent_name="trello-backlog-agent")` puis `agent.run(...)` / `start_session()`.
- **CLI** : `mistral agents chat trello-backlog-agent`.
- Exemples de demandes : « Synchronise DEVBOOK.md depuis mon Drive », « Mets à jour le sprint SP02 à partir de SP02US01.md ».
