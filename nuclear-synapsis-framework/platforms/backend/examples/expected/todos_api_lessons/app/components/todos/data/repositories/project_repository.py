from __future__ import annotations

from app.components.todos.data.entities.project import Project
from synapsis import Page, Repository
from typing import Awaitable


class ProjectRepository(Repository[Project]):
    """The projects of the database: find, findAll, save and remove come with it."""

    def page(self, page: int, size: int = 20) -> Awaitable[Page[Project]]:
        q = self.query()
        q.order_by("id")
        return q.paginate(page, size)
