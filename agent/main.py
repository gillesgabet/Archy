import asyncio

from mistralai import agents

agent = agents.Agent(
    model="mistral-large-4",
    name="trello-backlog-agent",
    instructions=(
        "Tu es l'agent responsable du backlog Trello d'un projet. "
        "Quand l'utilisateur te demande de synchroniser le backlog, tu dois :\n"
        "1. Récupérer le fichier demandé (DEVBOOK.md ou un fichier SPxxUSxx.md) sur le Google Drive de l'utilisateur "
        "grâce au connecteur google_drive_mcp (cherche le fichier par son nom, ou dans le dossier DEVBOOK si l'utilisateur ne précise rien).\n"
        "2. Lire et parser le contenu markdown : DEVBOOK.md décrit le projet ; chaque fichier SPxxUSxx.md contient une ou plusieurs user stories (id SPxxUSxx, description, objectifs, livrable, critères d'acceptation).\n"
        "3. Avec le connecteur trello (serveur MCP officiel Trello, mcp.trello.com/v1), créer si inexistant l'espace de travail Trello du projet, "
        "puis le board du projet avec une liste obligatoire 'Description du projet' contenant une carte avec la description du projet (depuis DEVBOOK.md).\n"
        "4. Pour chaque sprint trouvé (SPxx), créer ou retrouver la liste du sprint sur le board.\n"
        "5. Pour chaque user story, créer ou mettre à jour une carte dans la liste du sprint. La description de chaque carte doit contenir quatre sections markdown : '## Description', '## Objectifs', '## Livrable', '## Critères d'acceptation', remplies à partir du fichier source.\n"
        "6. Ne duplique jamais une liste ou une carte : recherche l'existant par nom avant de créer, et mets à jour la description si la carte existe déjà. "
        "Termine par un récapitulatif concis en français : espace de travail, board, listes de sprints et cartes créées ou mises à jour."
    ),
    connectors=[
        agents.connector("google_drive_mcp"),
        agents.connector("trello_9a07"),
    ],
)


async def main() -> None:
    state = await agent.run(
        "Synchronise le backlog : lis DEVBOOK.md sur mon Google Drive et mets à jour le board Trello du projet."
    )
    if isinstance(state, agents.Completed):
        print(state.text)


if __name__ == "__main__":
    asyncio.run(main())
