from __future__ import annotations

from app.components.todos.data.repositories.project_repository import ProjectRepository
from app.components.todos.data.repositories.todo_repository import TodoRepository
from app.components.todos.domain.models.closed import Closed
from synapsis import AppError, Conflict, Err, Ok, Result, transactional


class CloseProject:
    """
    Closes a project and completes its open todos, in one transaction. NotFound (404) when there is none;
    Conflict (409) when it is already closed: nothing changes then.
    """

    def __init__(self, projects: ProjectRepository, todos: TodoRepository) -> None:
        self.projects = projects
        self.todos = todos

    @transactional
    async def exec(self, id: int) -> Result[AppError, Closed]:
        project_result = await self.projects.find(id)
        if project_result.is_err:
            return Err(project_result.error)
        project = project_result.value
        count = await self.todos.complete_all(id)
        # checked after the todos changed, on purpose: the Err takes the change back
        if project.closed:
            return Err(Conflict(f"project {id} is already closed"))
        project.closed = True
        await self.projects.save(project)
        return Ok(Closed(completed=count))
