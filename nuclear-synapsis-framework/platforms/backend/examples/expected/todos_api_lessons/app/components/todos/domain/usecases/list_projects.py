from __future__ import annotations

from app.components.todos.data.entities.project import Project
from app.components.todos.data.repositories.project_repository import ProjectRepository
from synapsis import AppError, Ok, Result


class ListProjects:
    """One page of projects."""

    def __init__(self, repository: ProjectRepository) -> None:
        self.repository = repository

    async def exec(self, page: int) -> Result[AppError, list[Project]]:
        found = await self.repository.page(page, 20)
        return Ok(found.items)
