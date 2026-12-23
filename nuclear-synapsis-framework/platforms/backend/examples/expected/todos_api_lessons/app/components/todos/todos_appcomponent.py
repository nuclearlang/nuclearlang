from __future__ import annotations

from app.components.todos.data.entities.project import Project
from app.components.todos.data.entities.todo import Todo
from app.components.todos.domain.models.closed import Closed
from app.components.todos.domain.models.new_project import NewProject
from app.components.todos.domain.models.new_todo import NewTodo
from app.components.todos.domain.usecases.close_project import CloseProject
from app.components.todos.domain.usecases.complete_todo import CompleteTodo
from app.components.todos.domain.usecases.create_project import CreateProject
from app.components.todos.domain.usecases.create_todo import CreateTodo
from app.components.todos.domain.usecases.delete_project import DeleteProject
from app.components.todos.domain.usecases.delete_todo import DeleteTodo
from app.components.todos.domain.usecases.get_project import GetProject
from app.components.todos.domain.usecases.get_todo import GetTodo
from app.components.todos.domain.usecases.list_projects import ListProjects
from app.components.todos.domain.usecases.list_todos import ListTodos
from app.components.todos.domain.usecases.page_todos import PageTodos
from app.components.todos.domain.usecases.project_todos import ProjectTodos
from app.components.todos.domain.usecases.update_project import UpdateProject
from app.components.todos.domain.usecases.update_todo import UpdateTodo
from synapsis import AppError, Page, Result, inject


class TodosAppComponent:
    """What the rest of the app sees of todos: an alias for each of its use cases."""

    async def list_todos(self, page: int) -> Result[AppError, list[Todo]]:
        return await inject(ListTodos).exec(page)

    async def get_todo(self, id: int) -> Result[AppError, Todo]:
        return await inject(GetTodo).exec(id)

    async def create_todo(self, input: NewTodo) -> Result[AppError, Todo]:
        return await inject(CreateTodo).exec(input)

    async def update_todo(self, id: int, input: NewTodo) -> Result[AppError, Todo]:
        return await inject(UpdateTodo).exec(id, input)

    async def delete_todo(self, id: int) -> Result[AppError, bool]:
        return await inject(DeleteTodo).exec(id)

    async def list_projects(self, page: int) -> Result[AppError, list[Project]]:
        return await inject(ListProjects).exec(page)

    async def get_project(self, id: int) -> Result[AppError, Project]:
        return await inject(GetProject).exec(id)

    async def create_project(self, input: NewProject) -> Result[AppError, Project]:
        return await inject(CreateProject).exec(input)

    async def update_project(self, id: int, input: NewProject) -> Result[AppError, Project]:
        return await inject(UpdateProject).exec(id, input)

    async def delete_project(self, id: int) -> Result[AppError, bool]:
        return await inject(DeleteProject).exec(id)

    async def project_todos(self, id: int) -> Result[AppError, list[Todo]]:
        return await inject(ProjectTodos).exec(id)

    async def complete_todo(self, id: int) -> Result[AppError, Todo]:
        return await inject(CompleteTodo).exec(id)

    async def page_todos(self, page: int, size: int) -> Result[AppError, Page[Todo]]:
        return await inject(PageTodos).exec(page, size)

    async def close_project(self, id: int) -> Result[AppError, Closed]:
        return await inject(CloseProject).exec(id)
