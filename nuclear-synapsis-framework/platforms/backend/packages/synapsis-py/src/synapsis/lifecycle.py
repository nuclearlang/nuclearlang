"""The connections of the configuration and the listeners, opened and started without the web app: what the app's
lifespan runs and what `python -m synapsis.mcp` runs over stdio (no FastAPI is imported here)."""

from __future__ import annotations

import asyncio
from collections.abc import AsyncIterator, Sequence
from contextlib import asynccontextmanager
from typing import Any, cast

from .config import AppConfig, ComponentConfig, Connection
from .inject import inject

__all__ = ["connection", "connections", "start", "stop", "running"]

_open: list[Connection] = []


def connections() -> list[Connection]:
    """The open connections."""
    return list(_open)


def connection[C: Connection](kind: type[C], name: str = "default") -> C:
    """The open connection of that type and name: connection(Database), connection(Redis, "cache")."""
    for c in _open:
        if isinstance(c, kind) and c.name == name:
            return c
    for c in _open:
        if isinstance(c, kind) and name == "default":
            return c
    raise LookupError(f"no {kind.__name__} connection named '{name}' in the configuration")


async def start(config: AppConfig, components: Sequence[type[ComponentConfig]] = ()) -> None:
    """Opens every connection (also used by tests and scripts without HTTP)."""
    for c in [*config.connections, *(c for comp in components for c in comp.connections)]:
        await c.open()
        _open.append(c)


async def stop() -> None:
    for c in reversed(_open):
        await c.close()
    _open.clear()


@asynccontextmanager
async def running(config: AppConfig, components: Sequence[type[ComponentConfig]] = (), listeners: Sequence[type] = ()) -> AsyncIterator[None]:
    """The connections open and the listeners receiving events while the block runs; everything closed after it."""
    await start(config, components)
    from .events import consume

    # a listener receives the events of this process once it exists; `consume` adds Kafka when it is configured
    tasks = [asyncio.create_task(consume(inject(cast(type[Any], l)))) for l in listeners]
    try:
        yield
    finally:
        for t in tasks:
            t.cancel()
        await stop()
