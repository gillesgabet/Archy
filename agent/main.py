import asyncio
import os
from typing import Annotated, Any

import httpx
from pydantic import Field

from mistralai import agents

TRELLO_API = "https://api.trello.com/1"


def _credentials() -> tuple[str, str]:
    key = os.environ.get("TRELLO_API_KEY", "")
    token = os.environ.get("TRELLO_TOKEN", "")
    if not key or not token:
        raise agents.ToolError(
            "Trello credentials are missing. Set the workspace secrets "
            "TRELLO_API_KEY and TRELLO_TOKEN (see README)."
        )
    return key, token


async def _trello(
    method: str,
    path: str,
    params: dict[str, Any] | None = None,
    json_body: dict[str, Any] | None = None,
) -> Any:
    key, token = _credentials()
    query = {"key": key, "token": token, **(params or {})}
    async with httpx.AsyncClient(timeout=30.0) as client:
        response = await client.request(
            method, f"{TRELLO_API}{path}", params=query, json=json_body
        )
    if response.status_code >= 400:
        raise agents.ToolError(
            f"Trello API error {response.status_code} on {method} {path}: "
            f"{response.text[:300]}"
        )
    return response.json()


@agents.tool
async def trello_ensure_workspace(
    workspace_name: Annotated[str, Field(description="Name of the Trello workspace (organization) for the project.")],
) -> dict[str, Any]:
    """Get the Trello workspace (organization) with this name, creating it if it does not exist. Returns its id and name."""
    organizations = await _trello("GET", "/members/me/organizations")
    for org in organizations:
        if org.get("name", "").lower() == workspace_name.lower() or org.get(
            "displayName", ""
        ).lower() == workspace_name.lower():
            return {"id": org["id"], "name": org.get("displayName", org["name"]), "created": False}
    created = await _trello(
        "POST",
        "/organizations",
        json_body={"displayName": workspace_name, "name": workspace_name.lower().replace(" ", "-")[:16], "desc": f"Workspace Trello du projet {workspace_name}"},
    )
    return {"id": created["id"], "name": created.get("displayName", workspace_name), "created": True}


@agents.tool
async def trello_ensure_board(
    workspace_id: Annotated[str, Field(description="Id of the Trello workspace (organization).")],
    board_name: Annotated[str, Field(description="Name of the Trello board for the project.")],
    project_description: Annotated[str, Field(description="Markdown description of the project, stored in the mandatory 'Description du projet' list.")],
) -> dict[str, Any]:
    """Get the project board in the workspace, creating it if missing, and make sure it has the mandatory 'Description du projet' list holding a card with the project description. Returns board id and list ids."""
    boards = await _trello("GET", f"/organizations/{workspace_id}/boards")
    board = next(
        (b for b in boards if b.get("name", "").lower() == board_name.lower()), None
    )
    if board is None:
        board = await _trello(
            "POST",
            "/boards",
            json_body={
                "name": board_name,
                "idOrganization": workspace_id,
                "desc": project_description[:16000],
                "defaultLists": False,
            },
        )
    board_id = board["id"]
    lists = await _trello("GET", f"/boards/{board_id}/lists")
    description_list = next(
        (l for l in lists if l.get("name", "").lower() == "description du projet"), None
    )
    if description_list is None:
        description_list = await _trello(
            "POST", "/lists", json_body={"name": "Description du projet", "idBoard": board_id, "pos": "top"}
        )
    cards = await _trello("GET", f"/lists/{description_list['id']}/cards")
    target = next((c for c in cards if "projet" in c.get("name", "").lower()), None)
    if target is None:
        await _trello(
            "POST",
            "/cards",
            json_body={
                "name": f"Projet : {board_name}",
                "idList": description_list["id"],
                "desc": project_description[:16000],
            },
        )
    else:
        await _trello("PUT", f"/cards/{target['id']}", json_body={"desc": project_description[:16000]})
    return {"board_id": board_id, "board_name": board.get("name", board_name), "description_list_id": description_list["id"]}


@agents.tool
async def trello_ensure_sprint_list(
    board_id: Annotated[str, Field(description="Id of the Trello board.")],
    sprint_name: Annotated[str, Field(description="Sprint name, e.g. 'SP01'.")],
) -> dict[str, Any]:
    """Get the Trello list for this sprint on the board, creating it if it does not exist. Returns the list id."""
    lists = await _trello("GET", f"/boards/{board_id}/lists")
    sprint_list = next(
        (l for l in lists if l.get("name", "").lower() == sprint_name.lower()), None
    )
    if sprint_list is None:
        sprint_list = await _trello(
            "POST", "/lists", json_body={"name": sprint_name, "idBoard": board_id}
        )
    return {"list_id": sprint_list["id"], "list_name": sprint_list["name"], "created": sprint_list.get("id") not in {l.get("id") for l in lists}}


@agents.tool
async def trello_upsert_card(
    list_id: Annotated[str, Field(description="Id of the sprint list.")],
    card_title: Annotated[str, Field(description="Card title, typically the user story id and short label, e.g. 'SP01US01 - Login'.")],
    card_description: Annotated[str, Field(description="Full markdown description of the card with sections: Description, Objectifs, Livrable, Critères d'acceptation.")],
) -> dict[str, Any]:
    """Create the card for a user story in the sprint list, or update its description if a card with the same title already exists. Returns card id, title and whether it was created."""
    cards = await _trello("GET", f"/lists/{list_id}/cards")
    existing = next(
        (c for c in cards if c.get("name", "").strip().lower() == card_title.strip().lower()),
        None,
    )
    if existing is None:
        card = await _trello(
            "POST",
            "/cards",
            json_body={
                "name": card_title,
                "idList": list_id,
                "desc": card_description[:16000],
            },
        )
        return {"card_id": card["id"], "card_name": card["name"], "created": True}
    await _trello(
        "PUT", f"/cards/{existing['id']}", json_body={"desc": card_description[:16000]}
    )
    return {"card_id": existing["id"], "card_name": existing["name"], "created": False}


agent = agents.Agent(
    model="mistral-large-4",
    name="trello-backlog-agent",
    instructions=(
        "Tu es l'agent responsable du backlog Trello d'un projet. "
        "Quand l'utilisateur te demande de synchroniser le backlog, tu dois :\n"
        "1. Récupérer le fichier demandé (DEVBOOK.md ou un fichier SPxxUSxx.md) sur le Google Drive de l'utilisateur "
        "grâce au connecteur google_drive_mcp (cherche le fichier par son nom, ou dans le dossier DEVBOOK si l'utilisateur ne précise rien).\n"
        "2. Lire et parser le contenu markdown : DEVBOOK.md décrit le projet ; chaque fichier SPxxUSxx.md contient une ou plusieurs user stories (id SPxxUSxx, description, objectifs, livrable, critères d'acceptation).\n"
        "3. Créer (si inexistant) l'espace de travail Trello du projet avec trello_ensure_workspace, puis le board du projet avec sa liste obligatoire 'Description du projet' via trello_ensure_board (la description du projet vient de DEVBOOK.md).\n"
        "4. Pour chaque sprint trouvé (SPxx), créer/retrouver la liste du sprint avec trello_ensure_sprint_list.\n"
        "5. Pour chaque user story, créer ou mettre à jour une carte avec trello_upsert_card. La description de chaque carte doit contenir quatre sections markdown : '## Description', '## Objectifs', '## Livrable', '## Critères d'acceptation', remplies à partir du fichier source.\n"
        "6. Ne duplique jamais une liste ou une carte : les outils vérifient l'existant par nom avant de créer. "
        "Termine par un récapitulatif concis en français : espace de travail, board, listes de sprints et cartes créées ou mises à jour."
    ),
    connectors=[agents.connector("google_drive_mcp")],
    tools=[
        trello_ensure_workspace,
        trello_ensure_board,
        trello_ensure_sprint_list,
        trello_upsert_card,
    ],
    secrets={
        "TRELLO_API_KEY": agents.MistralSecret.workspace("TRELLO_API_KEY", worker_env=True),
        "TRELLO_TOKEN": agents.MistralSecret.workspace("TRELLO_TOKEN", worker_env=True),
    },
)


async def main() -> None:
    state = await agent.run(
        "Synchronise le backlog : lis DEVBOOK.md sur mon Google Drive et mets à jour le board Trello du projet."
    )
    if isinstance(state, agents.Completed):
        print(state.text)


if __name__ == "__main__":
    asyncio.run(main())
