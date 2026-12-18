"""Synapsis for Python: the runtime of NuclearLang's fastapi dialect (spec/fastapi.md).

The optional parts are their own modules, imported only by the projects whose config.nuc enables their plugin:
`synapsis.ai` (LangChain, LangGraph), `synapsis.events` (Kafka, Redis), `synapsis.telemetry` (OpenTelemetry).
"""

from __future__ import annotations

import importlib
from typing import TYPE_CHECKING, Any

# the module `inject` shares its name with its function: the function is bound here, before any import of the module
from .inject import bind, inject, provide

if TYPE_CHECKING:
    from .app import create_app
    from .lifecycle import connection, connections
    from .config import (
        AppConfig,
        ChatModel,
        Chroma,
        ComponentConfig,
        Connection,
        Database,
        Embeddings,
        Kafka,
        Ollama,
        OpenAI,
        Redis,
        env,
    )
    from .exact import BigDouble, BigInt
    from .errors import AppError, Conflict, Forbidden, Invalid, NotFound, Unauthorized
    from .guards import Guard, NoOrigin, Token
    from .http import Http, HttpRepository
    from .models import Model
    from .orm import Entity, Mapped, column, created, many_to_many, many_to_one, one_to_many, one_to_one, primary, updated
    from .repository import (
        Page,
        Query,
        Repository,
        between,
        contains,
        gt,
        gte,
        icontains,
        ilike,
        is_null,
        like,
        lt,
        lte,
        ne,
        one_of,
        transactional,
    )
    from .result import Err, Ok, Result
    from .web import controller, delete, get, patch, post, put, status, untraced

__all__ = [
    "AppConfig", "AppError", "BigDouble", "BigInt", "ChatModel", "Chroma", "ComponentConfig", "Conflict", "Connection", "Database",
    "Embeddings", "Entity", "Err", "Forbidden", "Guard", "NoOrigin", "Token", "Http", "HttpRepository", "Invalid", "Kafka", "Mapped", "Model",
    "NotFound", "Ok", "Ollama", "OpenAI", "Page", "Query", "Redis", "Repository", "Result", "Unauthorized", "between", "bind", "column", "connection", "connections", "contains",
    "controller", "create_app", "created", "delete", "env", "get", "gt", "gte", "icontains", "ilike", "one_of", "status",
    "inject", "is_null", "like", "lt", "lte", "many_to_many", "many_to_one", "ne", "one_to_many", "one_to_one",
    "patch", "post", "primary", "provide", "put", "transactional", "untraced", "updated", ]

# each name's module: a name is imported on first use, so a process loads only what it touches (an MCP server over
# stdio starts without FastAPI, SQLAlchemy or the validators)
_MODULES = {"AppConfig": "config", "AppError": "errors", "BigDouble": "exact", "BigInt": "exact", "ChatModel": "config", "Chroma": "config", "ComponentConfig": "config", "Conflict": "errors", "Connection": "config", "Database": "config", "Embeddings": "config", "Entity": "orm", "Err": "result", "Forbidden": "errors", "Guard": "guards", "Http": "http", "HttpRepository": "http", "Invalid": "errors", "Kafka": "config", "Mapped": "orm", "Model": "models", "NoOrigin": "guards", "NotFound": "errors", "Ok": "result", "Ollama": "config", "OpenAI": "config", "Page": "repository", "Query": "repository", "Redis": "config", "Repository": "repository", "Result": "result", "Token": "guards", "Unauthorized": "errors", "between": "repository", "column": "orm", "connection": "lifecycle", "connections": "lifecycle", "contains": "repository", "controller": "web", "create_app": "app", "created": "orm", "delete": "web", "env": "config", "get": "web", "gt": "repository", "gte": "repository", "icontains": "repository", "ilike": "repository", "is_null": "repository", "like": "repository", "lt": "repository", "lte": "repository", "many_to_many": "orm", "many_to_one": "orm", "ne": "repository", "one_of": "repository", "one_to_many": "orm", "one_to_one": "orm", "patch": "web", "post": "web", "primary": "orm", "put": "web", "status": "web", "transactional": "repository", "untraced": "web", "updated": "orm"}


def __getattr__(name: str) -> Any:
    module = _MODULES.get(name)
    if module is None:
        raise AttributeError(f"module 'synapsis' has no attribute {name!r}")
    value = getattr(importlib.import_module(f".{module}", __name__), name)
    globals()[name] = value
    return value
