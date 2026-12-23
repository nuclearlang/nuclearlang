from __future__ import annotations

from annotated_types import MaxLen, MinLen
from synapsis import Model
from typing import Annotated


class NewTodo(Model):
    """What it takes to add or change a todo."""

    title: Annotated[str, MinLen(1), MaxLen(200)]
    completed: bool
    project_id: int | None = None
