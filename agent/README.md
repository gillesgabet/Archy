# trello-backlog-agent

Agent Mistral (SDK `mistralai-agents`) qui synchronise un backlog projet depuis Google Drive vers Trello.

## Ce qu'il fait

1. Lit `DEVBOOK.md` (description du projet) et les fichiers `SPxxUSxx.md` (user stories) sur le Google Drive de l'utilisateur via le connecteur `google_drive_mcp`.
2. Via le serveur MCP officiel Trello, crée si besoin l'espace de travail du projet, le board, et la liste obligatoire `Description du projet`.
3. Crée/met à jour une liste Trello par sprint (`SPxx`).
4. Crée/met à jour une carte par user story, avec une description structurée : `Description`, `Objectifs`, `Livrable`, `Critères d'acceptation`.

## Prérequis

1. Connecteur **google_drive_mcp** connecté dans Mistral Studio (compte Google de l'utilisateur).
2. Connecteur personnalisé **nommé `trello_9a07`** dans Mistral Studio (déjà ajouté et connecté), pointant sur le serveur MCP officiel Trello :
   - URL : `https://mcp.trello.com/v1`
   - Authentification : OAuth 2.0 (connexion au compte Trello dans le navigateur ; Trello ne supporte pas les jetons API pour MCP).
   - À ajouter depuis : https://console.mistral.ai/connectors/marketplace (rechercher « Trello MCP » / ajouter un serveur MCP personnalisé).
   - Note : le serveur MCP Atlassian « AI Gateway » (mcp.atlassian.com/v2/mcp, Jira/Confluence/Bitbucket) ne couvre pas Trello ; Trello dispose de son propre serveur MCP.

Aucun secret n'est requis : l'authentification Trello se fait par OAuth au moment de la session.

## Développement local

```bash
uv sync
uv run --env-file .env python main.py
uv run agents chat          # chat local
```

## Déploiement géré (Mistral Cloud)

```bash
git push
mistral agents deploy
```

Le déploiement est « hardened » (l'agent agit au nom de l'utilisateur de la session via ses connecteurs OAuth).

## Interagir avec l'agent déployé via Vibe

- **Vibe Code Web** : après le déploiement, le lien « Try the agent » ouvre une session de chat directement dans Vibe. Sinon, dans Vibe : `agents.Agent.load_from(agent_name="trello-backlog-agent")` puis `agent.run(...)` / `start_session()`.
- **CLI** : `mistral agents chat trello-backlog-agent`.
- Exemples de demandes : « Synchronise DEVBOOK.md depuis mon Drive », « Mets à jour le sprint SP02 à partir de SP02US01.md ».
