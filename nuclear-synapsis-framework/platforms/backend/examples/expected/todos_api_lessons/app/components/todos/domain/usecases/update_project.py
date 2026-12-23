from __future__ import annotations

from app.components.todos.data.entities.project import Project
from app.components.todos.data.repositories.project_repository import ProjectRepository
from app.components.todos.domain.models.new_project import NewProject
from synapsis import AppError, Err, Ok, Result


class UpdateProject:
    """Changes a project; NotFound (404) when there is none."""

    def __init__(self, repository: ProjectRepository) -> None:
        self.repository = repository

    async def exec(self, id: int, input: NewProject) -> Result[AppError, Project]:
        found_result = await self.repository.find(id)
        if found_result.is_err:
            return Err(found_result.error)
        found = found_result.value
        found.name = input.name
        return Ok(await self.repository.save(found))
