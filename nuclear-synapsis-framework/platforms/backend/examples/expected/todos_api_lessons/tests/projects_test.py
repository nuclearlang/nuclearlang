from __future__ import annotations

from app.components.todos.domain.models.new_project import NewProject
from app.components.todos.domain.models.new_todo import NewTodo
from app.components.todos.todos_appcomponent import TodosAppComponent
from synapsis import inject


class TestProjectsTest:
    """The tests of projects: the database is in memory and empty in each test."""

    async def test_adds_and_finds(self) -> None:
        "adds a project and finds it"
        app = inject(TodosAppComponent)
        made = await app.create_project(NewProject(name="Ana Lee"))
        assert made.is_ok
        found = await app.get_project(made.value.id)
        assert found.is_ok

    async def test_lists(self) -> None:
        "lists the projects"
        app = inject(TodosAppComponent)
        await app.create_project(NewProject(name="Ana Lee"))
        await app.create_project(NewProject(name="Ben Cole"))
        all_ = await app.list_projects(1)
        assert all_.is_ok
        assert len(all_.value) == 2

    async def test_updates(self) -> None:
        "a project's data can be changed"
        app = inject(TodosAppComponent)
        made = await app.create_project(NewProject(name="Ana Lee"))
        changed = await app.update_project(made.value.id, NewProject(name="Ben Cole"))
        assert changed.is_ok
        assert changed.value.name == "Ben Cole"

    async def test_removes(self) -> None:
        "a project can be removed"
        app = inject(TodosAppComponent)
        made = await app.create_project(NewProject(name="Ana Lee"))
        gone = await app.delete_project(made.value.id)
        assert gone.is_ok
        found = await app.get_project(made.value.id)
        assert found.error.status == 404

    async def test_missing(self) -> None:
        "a missing project is not found"
        app = inject(TodosAppComponent)
        found = await app.get_project(999)
        assert found.error.status == 404

    async def test_closes(self) -> None:
        "closing a project completes its todos; closing it again changes nothing"
        app = inject(TodosAppComponent)
        project = await app.create_project(NewProject(name="Home"))
        await app.create_todo(NewTodo(title="Paint the door", completed=False, project_id=project.value.id))
        await app.create_todo(NewTodo(title="Fix the lamp", completed=False, project_id=project.value.id))
        closed = await app.close_project(project.value.id)
        assert closed.value.completed == 2
        late = await app.create_todo(NewTodo(title="Water the plants", completed=False, project_id=project.value.id))
        again = await app.close_project(project.value.id)
        assert again.error.status == 409
        still = await app.get_todo(late.value.id)
        assert not still.value.completed
