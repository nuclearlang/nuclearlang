from __future__ import annotations

from app.components.todos.data.entities.project import Project
from app.components.todos.data.repositories.project_repository import ProjectRepository
from synapsis import AppError, Result


class GetProject:
    """One project by its id; NotFound (404) when there is none."""

    def __init__(self, repository: ProjectRepository) -> None:
        self.repository = repository

    async def exec(self, id: int) -> Result[AppError, Project]:
        return await self.repository.find(id)
