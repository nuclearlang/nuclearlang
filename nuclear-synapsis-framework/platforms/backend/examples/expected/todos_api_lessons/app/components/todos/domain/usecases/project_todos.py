from __future__ import annotations

from app.components.todos.data.entities.todo import Todo
from app.components.todos.data.repositories.todo_repository import TodoRepository
from synapsis import AppError, Ok, Result


class ProjectTodos:
    """What TodoRepository.ofProject answers, for the rest of todos."""

    def __init__(self, repository: TodoRepository) -> None:
        self.repository = repository

    async def exec(self, id: int) -> Result[AppError, list[Todo]]:
        return Ok(await self.repository.of_project(id))
