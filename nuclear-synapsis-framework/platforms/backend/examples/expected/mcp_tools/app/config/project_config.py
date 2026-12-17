from __future__ import annotations

from synapsis import AppConfig, Connection


class ProjectConfig(AppConfig):
    """The connections of the whole app: none, an MCP server needs no database."""

    connections: list[Connection] = []
