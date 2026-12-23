from __future__ import annotations

from app.components.todos.data.entities.todo import Todo
from app.components.todos.data.repositories.todo_repository import TodoRepository
from synapsis import AppError, Ok, Page, Result


class PageTodos:
    """What TodoRepository.page answers, for the rest of todos."""

    def __init__(self, repository: TodoRepository) -> None:
        self.repository = repository

    async def exec(self, page: int, size: int) -> Result[AppError, Page[Todo]]:
        return Ok(await self.repository.page(page, size))
