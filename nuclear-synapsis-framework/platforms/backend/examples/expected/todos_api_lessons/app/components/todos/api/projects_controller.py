from __future__ import annotations

from app.components.todos.data.entities.project import Project
from app.components.todos.data.entities.todo import Todo
from app.components.todos.domain.models.closed import Closed
from app.components.todos.domain.models.new_project import NewProject
from app.components.todos.todos_appcomponent import TodosAppComponent
from synapsis import AppError, Result, controller, delete, get, post, put


@controller("projects")
class ProjectsController:
    """The routes of projects."""

    def __init__(self, app: TodosAppComponent) -> None:
        self.app = app

    @get
    async def list(self, page: int = 1) -> Result[AppError, list[Project]]:
        return await self.app.list_projects(page)

    @get("{id}")
    async def one(self, id: int) -> Result[AppError, Project]:
        return await self.app.get_project(id)

    @post
    async def create(self, input: NewProject) -> Result[AppError, Project]:
        return await self.app.create_project(input)

    @put("{id}")
    async def update(self, id: int, input: NewProject) -> Result[AppError, Project]:
        return await self.app.update_project(id, input)

    @delete("{id}")
    async def remove(self, id: int) -> Result[AppError, bool]:
        return await self.app.delete_project(id)

    @get("{id}/todos")
    async def project_todos(self, id: int) -> Result[AppError, list[Todo]]:
        return await self.app.project_todos(id)

    @post("{id}/close")
    async def close_project(self, id: int) -> Result[AppError, Closed]:
        return await self.app.close_project(id)
