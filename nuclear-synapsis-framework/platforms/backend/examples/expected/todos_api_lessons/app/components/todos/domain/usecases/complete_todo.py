from __future__ import annotations

from app.components.todos.data.entities.todo import Todo
from app.components.todos.data.repositories.todo_repository import TodoRepository
from synapsis import AppError, Conflict, Err, Ok, Result


class CompleteTodo:
    """Marks a todo as done. NotFound (404) when there is none; Conflict (409) when it is already done."""

    def __init__(self, repository: TodoRepository) -> None:
        self.repository = repository

    async def exec(self, id: int) -> Result[AppError, Todo]:
        todo_result = await self.repository.find(id)
        if todo_result.is_err:
            return Err(todo_result.error)
        todo = todo_result.value
        if todo.completed:
            return Err(Conflict(f"todo {id} is already completed"))
        todo.completed = True
        return Ok(await self.repository.save(todo))
