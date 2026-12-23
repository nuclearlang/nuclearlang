from __future__ import annotations

from app.components.todos.data.entities.project import Project
from app.components.todos.data.repositories.project_repository import ProjectRepository
from app.components.todos.domain.models.new_project import NewProject
from synapsis import AppError, Ok, Result


class CreateProject:
    """Adds a project."""

    def __init__(self, repository: ProjectRepository) -> None:
        self.repository = repository

    async def exec(self, input: NewProject) -> Result[AppError, Project]:
        return Ok(await self.repository.save(Project(name=input.name)))
