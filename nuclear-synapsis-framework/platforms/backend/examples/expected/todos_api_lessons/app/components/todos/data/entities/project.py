from __future__ import annotations

from synapsis import Entity, Mapped, column, one_to_many, primary
from typing import TYPE_CHECKING
if TYPE_CHECKING:
    from app.components.todos.data.entities.todo import Todo


class Project(Entity):
    """What a project is: a row of the table projects."""

    __tablename__ = "projects"

    id: Mapped[int] = primary(generated=True)
    name: Mapped[str] = column()
    closed: Mapped[bool] = column(default=False)
    todos: Mapped[list[Todo]] = one_to_many("Todo", "project")
