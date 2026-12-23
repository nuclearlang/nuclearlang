from __future__ import annotations

from app.components.todos.data.repositories.project_repository import ProjectRepository
from synapsis import AppError, Err, Ok, Result


class DeleteProject:
    """Removes a project; NotFound (404) when there is none."""

    def __init__(self, repository: ProjectRepository) -> None:
        self.repository = repository

    async def exec(self, id: int) -> Result[AppError, bool]:
        found_result = await self.repository.find(id)
        if found_result.is_err:
            return Err(found_result.error)
        found = found_result.value
        await self.repository.remove(found.id)
        return Ok(True)
