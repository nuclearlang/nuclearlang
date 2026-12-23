from __future__ import annotations

from synapsis import Entity, Mapped, column, many_to_one, primary
from typing import TYPE_CHECKING
if TYPE_CHECKING:
    from app.components.todos.data.entities.project import Project


class Todo(Entity):
    """What a todo is: a row of the table todos."""

    __tablename__ = "todos"

    id: Mapped[int] = primary(generated=True)
    title: Mapped[str] = column()
    completed: Mapped[bool] = column()
    project: Mapped[Project | None] = many_to_one("Todo", "project_id", "projects.id", inverse="todos", on_delete="cascade")
    project_id: Mapped[int | None] = column(nullable=True)
