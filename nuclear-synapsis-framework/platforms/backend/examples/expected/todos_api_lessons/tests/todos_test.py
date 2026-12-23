from __future__ import annotations

from app.components.todos.domain.models.new_todo import NewTodo
from app.components.todos.todos_appcomponent import TodosAppComponent
from synapsis import inject


class TestTodosTest:
    """The tests of todos: the database is in memory and empty in each test."""

    async def test_adds_and_finds(self) -> None:
        "adds a todo and finds it"
        app = inject(TodosAppComponent)
        made = await app.create_todo(NewTodo(title="Ana Lee", completed=True))
        assert made.is_ok
        found = await app.get_todo(made.value.id)
        assert found.is_ok

    async def test_lists(self) -> None:
        "lists the todos"
        app = inject(TodosAppComponent)
        await app.create_todo(NewTodo(title="Ana Lee", completed=True))
        await app.create_todo(NewTodo(title="Ben Cole", completed=True))
        all_ = await app.list_todos(1)
        assert all_.is_ok
        assert len(all_.value) == 2

    async def test_updates(self) -> None:
        "a todo's data can be changed"
        app = inject(TodosAppComponent)
        made = await app.create_todo(NewTodo(title="Ana Lee", completed=True))
        changed = await app.update_todo(made.value.id, NewTodo(title="Ben Cole", completed=True))
        assert changed.is_ok
        assert changed.value.title == "Ben Cole"

    async def test_removes(self) -> None:
        "a todo can be removed"
        app = inject(TodosAppComponent)
        made = await app.create_todo(NewTodo(title="Ana Lee", completed=True))
        gone = await app.delete_todo(made.value.id)
        assert gone.is_ok
        found = await app.get_todo(made.value.id)
        assert found.error.status == 404

    async def test_missing(self) -> None:
        "a missing todo is not found"
        app = inject(TodosAppComponent)
        found = await app.get_todo(999)
        assert found.error.status == 404

    async def test_completes_once(self) -> None:
        "a todo is completed once"
        app = inject(TodosAppComponent)
        made = await app.create_todo(NewTodo(title="Paint the door", completed=False))
        done = await app.complete_todo(made.value.id)
        assert done.value.completed
        again = await app.complete_todo(made.value.id)
        assert again.error.status == 409
