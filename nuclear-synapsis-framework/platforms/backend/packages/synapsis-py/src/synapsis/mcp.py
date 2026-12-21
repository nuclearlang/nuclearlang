"""MCP servers (the kind `mcp` of the plugin `mcp`, ADR-backend-0006) over FastMCP 3.

A declaration `mcp Name(deps)` is a class of `Mcp`; each method is a tool, a resource, a prompt or a middleware hook by
its annotation (`@tool`, `@resource("uri")`, `@prompt`, `@middleware`), which the template writes as `mcp_tool(...)`,
`mcp_resource(...)`, `mcp_prompt(...)` and `mcp_middleware`. Their arguments are FastMCP's, written in Nuclear's
camelCase (`outputSchema`, `mimeType`): they are linked to FastMCP's names here, as an ORM links a field to its column.
A `{taskId}` of a resource's URI is the method's parameter `task_id` the same way.

    python -m synapsis.mcp [Name]     # serves the project's MCP server over stdio (an MCP client starts it)

Over HTTP the app serves every MCP server at `/mcp` (`/mcp/<name>` when it has several)."""

from __future__ import annotations

import asyncio
import contextlib
import functools
import inspect
import re
import sys
import typing
from collections.abc import AsyncGenerator, Awaitable, Callable, Sequence
from typing import Any, ClassVar, cast

from fastmcp import Client, Context, FastMCP
from fastmcp.client.elicitation import ElicitResult
from fastmcp.exceptions import PromptError, ResourceError, ToolError
from fastmcp.prompts import Message
from fastmcp.resources import ResourceContent, ResourceResult
from fastmcp.server.middleware import CallNext, Middleware, MiddlewareContext
from fastmcp.server.middleware.caching import ResponseCachingMiddleware
from fastmcp.server.middleware.error_handling import ErrorHandlingMiddleware
from fastmcp.server.middleware.logging import LoggingMiddleware
from fastmcp.server.middleware.rate_limiting import RateLimitingMiddleware
from fastmcp.server.middleware.timing import TimingMiddleware
from fastmcp.tools import ToolResult
from fastmcp.utilities.types import Audio, File, Image
from mcp import McpError
from mcp.types import INTERNAL_ERROR, ErrorData
from pydantic import AnyUrl, BaseModel

from .errors import AppError
from .result import Result

__all__ = [
    "Mcp", "mcp_tool", "mcp_resource", "mcp_prompt", "mcp_middleware", "mcp_client", "McpClient",
    "McpContext", "McpMiddlewareContext", "McpNext", "McpMessage", "McpTiming", "McpLogging", "McpRateLimit",
    "McpErrors", "McpCache", "McpElicitResult", "McpImage", "McpAudio", "McpFile", "McpToolResult", "serving", "McpRoutes", "configure",
]

McpContext = Context
"""The context of a call (FastMCP's `Context`): logging, progress, resources, sampling, elicitation, state."""
McpMiddlewareContext = MiddlewareContext
"""What a middleware hook receives (FastMCP's `MiddlewareContext`): the message, its method, the call's context."""
McpNext = CallNext
"""The rest of the chain a middleware hook calls (`~next(ctx)`)."""


McpMessage = Message
"""A message of a prompt: `McpMessage(text)` is the user's, `McpMessage(text, role = "assistant")` the model's."""


_settings: dict[str, Any] = {}


def configure(**options: Any) -> None:
    """`mcp(...)` of config.nuc, the settings of the platform's middleware: written by the templates in app/main.py
    and tests/conftest.py, before a middleware is created."""
    _settings.update(options)


McpTiming = TimingMiddleware


class McpLogging(LoggingMiddleware):
    """FastMCP's `LoggingMiddleware`: `mcp(loggingPayloads, loggingMaxPayloadLength)`."""

    def __init__(self) -> None:
        super().__init__(
            include_payloads=_settings.get("logging_payloads", False),
            max_payload_length=_settings.get("logging_max_payload_length", 1000),
        )


class McpRateLimit(RateLimitingMiddleware):
    """FastMCP's `RateLimitingMiddleware`: `mcp(rateLimit, rateLimitBurst, rateLimitGlobal)`."""

    def __init__(self) -> None:
        super().__init__(
            max_requests_per_second=_settings.get("rate_limit", 10.0),
            burst_capacity=_settings.get("rate_limit_burst"),
            global_limit=_settings.get("rate_limit_global", False),
        )


class McpErrors(ErrorHandlingMiddleware):
    """FastMCP's `ErrorHandlingMiddleware`: `mcp(errorsTraceback, errorsTransform)`."""

    def __init__(self) -> None:
        super().__init__(
            include_traceback=_settings.get("errors_traceback", False),
            transform_errors=_settings.get("errors_transform", True),
        )


class McpCache(ResponseCachingMiddleware):
    """FastMCP's `ResponseCachingMiddleware`: `mcp(cacheTtl, cacheMaxItemSize)`; the ttl is every operation's."""

    def __init__(self) -> None:
        ttl = _settings.get("cache_ttl")
        each: Any = {"ttl": ttl} if ttl is not None else None
        super().__init__(
            list_tools_settings=each, list_resources_settings=each, list_prompts_settings=each,
            read_resource_settings=each, get_prompt_settings=each, call_tool_settings=each,
            max_item_size=_settings.get("cache_max_item_size", 1024 * 1024),
        )
McpImage = Image
"""An image a tool returns (`McpImage(path = ...)` or `McpImage(data = ..., format = "png")`)."""
McpAudio = Audio
McpFile = File
McpToolResult = ToolResult
"""A tool's whole answer: its content, structured content and meta."""

_MARK = "__synapsis_mcp__"
_HOOKS = {
    "on_message", "on_request", "on_notification", "on_initialize", "on_call_tool", "on_read_resource",
    "on_get_prompt", "on_list_tools", "on_list_resources", "on_list_resource_templates", "on_list_prompts",
}


def _snake(name: str) -> str:
    return re.sub(r"(?<=[a-z0-9])([A-Z])", r"_\1", name).lower()


def _fold(name: str) -> str:
    return name.replace("_", "").lower()


def _options(kwargs: dict[str, Any]) -> dict[str, Any]:
    """FastMCP's keyword arguments from Nuclear's (`outputSchema` → `output_schema`); `tags` is a set for FastMCP."""
    out = {_snake(k): v for k, v in kwargs.items()}
    if out.get("tags") is not None:
        out["tags"] = set(cast(Sequence[str], out["tags"]))
    return out


def _mark[F: Callable[..., Any]](what: str, name: str | None, kwargs: dict[str, Any]) -> Callable[[F], F]:
    def wrap(fn: F) -> F:
        options = _options(kwargs)
        if name is not None:
            options["name"] = name
        setattr(fn, _MARK, (what, options))
        return fn

    return wrap


def mcp_tool[F: Callable[..., Any]](name: str | None = None, **kwargs: Any) -> Callable[[F], F]:
    """`@tool(...)`: the method is a tool; the arguments are FastMCP's `tool` ones."""
    return _mark("tool", name, kwargs)


def mcp_resource[F: Callable[..., Any]](uri: str, **kwargs: Any) -> Callable[[F], F]:
    """`@resource("uri", ...)`: the method is a resource, or a template when the URI has parameters."""
    return _mark("resource", None, {**kwargs, "uri": uri})


def mcp_prompt[F: Callable[..., Any]](name: str | None = None, **kwargs: Any) -> Callable[[F], F]:
    """`@prompt(...)`: the method is a prompt; it returns a text (one user message) or messages."""
    return _mark("prompt", name, kwargs)


def mcp_middleware[F: Callable[..., Any]](fn: F) -> F:
    """`@middleware`: the method is a FastMCP hook (`onCallTool` → `on_call_tool`) run around that operation."""
    if fn.__name__ not in _HOOKS:
        raise TypeError(f"@middleware {fn.__name__}: a hook is one of {', '.join(sorted(_HOOKS))}")
    setattr(fn, _MARK, ("middleware", {}))
    return fn


def _linked_uri(uri: str, fn: Callable[..., Any]) -> str:
    """The URI with each name of each expression written as the method's parameter it names in any case: `{taskId}`
    → `{task_id}`, `{?pageSize,sort}` → `{?page_size,sort}` (RFC 6570's expressions: an operator, names, `*`)."""
    params = [p for p in inspect.signature(fn).parameters if p != "self"]

    def name(var: str) -> str:
        bare = var.rstrip("*")
        found = next((p for p in params if p == bare or _fold(p) == _fold(bare)), bare)
        return found + var[len(bare):]

    def link(m: re.Match[str]) -> str:
        return "{" + m.group(1) + ",".join(name(v.strip()) for v in m.group(2).split(",")) + "}"

    return re.sub(r"\{([+#./;?&]?)([^}]+)\}", link, uri)


class Mcp:
    """The kind `mcp`: an MCP server. Its fields are FastMCP's (`instructions`, `version`, `include_tags`...); the
    name is the declaration's in kebab-case unless `name` says another. `mcp_server()` builds the FastMCP server once."""

    # FastMCP's settings a declaration may give as fields (read by name, so a field keeps the type it is written with)
    _SETTINGS: ClassVar[tuple[str, ...]] = (
        "instructions", "version", "website_url", "mask_error_details", "strict_input_validation", "on_duplicate",
    )
    # the settings of one kind of function each that FastMCP 3 made one (`on_duplicate`): refused with its new name
    _REPLACED: ClassVar[tuple[str, ...]] = ("on_duplicate_tools", "on_duplicate_resources", "on_duplicate_prompts")
    # `@mount("prefix")` on a constructor parameter is written `_mount_<parameter> = "prefix"` by the template
    _MOUNT: ClassVar[str] = "_mount_"
    _server: FastMCP[Any] | None = None

    # the annotations, as the template writes them inside the class (`@Mcp.tool(...)`): no import of their own
    tool = staticmethod(mcp_tool)
    resource = staticmethod(mcp_resource)
    prompt = staticmethod(mcp_prompt)
    middleware = staticmethod(mcp_middleware)

    def mcp_name(self) -> str:
        return getattr(self, "name", "") or re.sub(r"(?<=[a-z0-9])([A-Z])", r"-\1", type(self).__name__).lower()

    def _dependency(self, name: str) -> Any:
        for key, value in vars(self).items():
            if key == name or _fold(key) == _fold(name):
                return value
        raise AttributeError(f"{type(self).__name__} has no dependency {name}")

    def mcp_server(self) -> FastMCP[Any]:
        if self._server is not None:
            return self._server
        for k in self._REPLACED:
            if getattr(self, k, None) is not None:
                raise TypeError(f"{type(self).__name__}: {_camel(k)} is onDuplicate now, one for tools, resources and prompts")
        settings: dict[str, Any] = {k: getattr(self, k) for k in self._SETTINGS if getattr(self, k, None) is not None}
        # two functions with one name are an error unless the declaration says otherwise (FastMCP warns)
        settings.setdefault("on_duplicate", "error")
        # the handshake's serverInfo.version: the server's own `version`, else the app's (`app(version)` of config.nuc)
        if _settings.get("app_version"):
            settings.setdefault("version", _settings["app_version"])
        server: FastMCP[Any] = FastMCP(self.mcp_name(), **settings)
        # `includeTags` keeps only what has one of them (none: nothing), `excludeTags` hides what has one; the
        # exclusion wins, as it is applied later
        include, exclude = getattr(self, "include_tags", None), getattr(self, "exclude_tags", None)
        if include is not None:
            server.enable(tags=set(include) or None, only=True)
        if exclude:
            server.disable(tags=set(exclude))
        # the middleware the server receives (McpTiming...), in the order of the constructor
        for value in vars(self).values():
            if isinstance(value, Middleware):
                server.add_middleware(value)
        hooks = Middleware()
        has_hooks = False
        # in the order they are declared, as FastMCP lists the functions of a module
        for attr in _declared(type(self)):
            fn = getattr(type(self), attr, None)
            mark = getattr(fn, _MARK, None)
            if mark is None:
                continue
            what, marked = cast(tuple[str, dict[str, Any]], mark)
            options = dict(marked)
            bound = getattr(self, attr)
            if what == "tool":
                server.tool(_resolved(bound, ToolError), **options)
            elif what == "resource":
                uri = _linked_uri(options.pop("uri"), bound)
                server.resource(uri, **options)(_resolved(bound, ResourceError))
            elif what == "prompt":
                server.prompt(_resolved(bound, PromptError), **options)
            else:
                setattr(hooks, attr, _hook(bound, _HOOK_FAILURES.get(attr, McpError)))
                has_hooks = True
        if has_hooks:
            server.add_middleware(hooks)
        # a server mounted later in the constructor wins a name both have: FastMCP tries the mounted servers in the
        # order they are mounted, so the last one is mounted first
        for attr in reversed(_declared(type(self))):
            if not attr.startswith(self._MOUNT):
                continue
            name, prefix = attr.removeprefix(self._MOUNT), cast(str | None, getattr(self, attr))
            other = self._dependency(name)
            if not isinstance(other, Mcp):
                raise TypeError(f"@mount {name}: {type(other).__name__} is not an mcp")
            server.mount(other.mcp_server(), namespace=prefix or None)
        self._server = server
        return server


def _declared(cls: type) -> list[str]:
    """The names of a class and its bases, in the order they are written (a base's first)."""
    names: list[str] = []
    for klass in reversed(cls.__mro__):
        for name in vars(klass):
            if name not in names:
                names.append(name)
    return names


def _resolved(fn: Callable[..., Any], failure: type[Exception]) -> Callable[..., Any]:
    """The method as FastMCP reads a function of a module: its signature with the types resolved (the generated
    code's annotations are texts, `from __future__ import annotations`, so `Person`, `None` or `str` would reach
    FastMCP unresolved and change the schemas). A tool that answers a `Result` answers its `Ok` value (and its
    schema), its `Err` the error of its kind (a tool's, a resource's, a prompt's) whose message the client reads, as a
    controller answers an `Err`."""
    hints = typing.get_type_hints(fn, include_extras=True)  # a parameter's rules (`Annotated`) are its schema's
    answer = hints.get("return", inspect.Signature.empty)
    if answer is type(None):
        answer = None  # get_type_hints gives NoneType; FastMCP knows a tool that answers nothing by `None`
    result = typing.get_origin(answer) is Result

    def unwrap(value: Any) -> Any:
        if result:
            r = cast(Result[Any, Any], value)
            if r.is_err:
                e = r.error
                raise failure(e.message if isinstance(e, AppError) else str(e))
            value = r.value
        if failure is ResourceError:
            return _resource_text(value)
        if failure is PromptError and isinstance(value, Message):
            return [value]  # one message: a prompt of one
        return value

    @functools.wraps(fn)
    async def awaited(*args: Any, **kwargs: Any) -> Any:
        return unwrap(await fn(*args, **kwargs))

    @functools.wraps(fn)
    def called(*args: Any, **kwargs: Any) -> Any:
        return unwrap(fn(*args, **kwargs))

    method: Callable[..., Any] = awaited if inspect.iscoroutinefunction(fn) else called

    sig = inspect.signature(fn)
    params = [p.replace(annotation=hints.get(p.name, p.annotation)) for p in sig.parameters.values()]
    method.__signature__ = sig.replace(  # type: ignore[attr-defined]
        parameters=params, return_annotation=typing.get_args(answer)[1] if result else answer)
    method.__annotations__ = {**{p.name: p.annotation for p in params}, "return": method.__signature__.return_annotation}  # type: ignore[attr-defined]
    del method.__wrapped__  # FastMCP reads the signature above, not the method's
    return method


def _resource_text(value: Any) -> Any:
    """A resource's answer as FastMCP 3 takes it: what it writes itself (a text, bytes, a map, a number, its own
    contents) as it is; what Nuclear answers and it refuses (a model, a list) as JSON content."""
    if isinstance(value, (str, bytes, dict, tuple, int, float, bool, ResourceResult)) or value is None:
        return value
    if isinstance(value, list) and value and all(isinstance(v, ResourceContent) for v in cast(list[Any], value)):
        return value
    return [ResourceContent(value)]


# the error a hook's `Err` is, by the operation it runs around; any other is MCP's own
_HOOK_FAILURES: dict[str, type[Exception]] = {
    "on_call_tool": ToolError, "on_read_resource": ResourceError, "on_get_prompt": PromptError,
}


def _hook(fn: Callable[[Any, Any], Awaitable[Any]], failure: type[Exception]) -> Callable[..., Awaitable[Any]]:
    # FastMCP passes `call_next` by name; the method's parameter may have any name. The hook reads and writes MCP's
    # messages and results with Nuclear's names (`McpHookView`); FastMCP gets them back as they are. A hook that
    # answers an `Err` refuses the operation with its message, as a tool does.
    async def hook(context: MiddlewareContext[Any], call_next: CallNext[Any, Any]) -> Any:
        async def next_(c: Any) -> Any:
            return hook_view(await call_next(_unview(c)))

        answer = await fn(hook_view(context), next_)
        if isinstance(answer, Result):
            r = cast(Result[Any, Any], answer)
            if r.is_err:
                e = r.error
                message = e.message if isinstance(e, AppError) else str(e)
                raise McpError(ErrorData(code=INTERNAL_ERROR, message=message)) if failure is McpError else failure(message)
            answer = r.value
        return _unview(answer)

    return hook


class McpView:
    """An answer of the MCP client read with the target's names, as Nuclear writes them (`mime_type` is MCP's
    `mimeType`, `uri_template` its `uriTemplate`): a model's fields, a list's items and a map's values, at any depth.
    Compared and printed as the answer itself."""

    __slots__ = ("_value",)

    def __init__(self, value: Any) -> None:
        self._value = value

    def __getattr__(self, name: str) -> Any:
        value = self._value
        if hasattr(value, name):
            return mcp_view(getattr(value, name))
        camel = re.sub(r"_([a-z0-9])", lambda m: m.group(1).upper(), name)
        return mcp_view(getattr(value, camel))

    def __getitem__(self, key: Any) -> Any:
        # a model's field by its key too (`annotations["Cache-Control"]`): a name that is no identifier
        if isinstance(self._value, BaseModel) and isinstance(key, str):
            return mcp_view(getattr(self._value, key))
        return mcp_view(cast(Any, self._value)[key])

    def __eq__(self, other: object) -> bool:
        return self._value == (other._value if isinstance(other, McpView) else other)

    def __hash__(self) -> int:
        return hash(self._value)

    def __str__(self) -> str:
        return str(self._value)

    def __repr__(self) -> str:
        return repr(self._value)


class McpHookView(McpView):
    """What a `@middleware` hook receives and gets from `next`: read and written with Nuclear's names
    (`message.params.client_info`, `annotations.read_only_hint = True`). A map is the map itself, so a hook changes a
    call's `arguments` in place."""

    __slots__ = ()

    def __getattr__(self, name: str) -> Any:
        value = self._value
        return hook_view(getattr(value, name if hasattr(value, name) else _camel(name)))

    def __setattr__(self, name: str, value: Any) -> None:
        if name == "_value":
            object.__setattr__(self, name, value)
            return
        target = self._value
        setattr(target, name if hasattr(target, name) else _camel(name), _unview(value))

    def __getitem__(self, key: Any) -> Any:
        if isinstance(self._value, BaseModel) and isinstance(key, str):
            return hook_view(getattr(self._value, key))
        return hook_view(cast(Any, self._value)[key])


def _camel(name: str) -> str:
    return re.sub(r"_([a-z0-9])", lambda m: m.group(1).upper(), name)


def hook_view(value: Any) -> Any:
    """`value` as a hook reads it: an object in an `McpHookView`, a list's items one by one; a map, a text, a number,
    a boolean or `None` as they are."""
    if isinstance(value, list):
        return [hook_view(v) for v in cast(list[Any], value)]
    if value is None or isinstance(value, (str, int, float, bool, bytes, dict, set, McpView)):
        return value
    return McpHookView(value)


def _unview(value: Any) -> Any:
    """What a hook answers, as FastMCP takes it: the objects out of their views, at any depth."""
    if isinstance(value, McpView):
        return value._value
    if isinstance(value, list):
        return [_unview(v) for v in cast(list[Any], value)]
    if isinstance(value, dict):
        return {k: _unview(v) for k, v in cast(dict[Any, Any], value).items()}
    return value


def mcp_view(value: Any) -> Any:
    """`value` as Nuclear reads it: a model or a result in an `McpView`, a list's items one by one, a map's values;
    a URL as its text; a text, a number, a boolean or `None` as they are."""
    if isinstance(value, list):
        return [mcp_view(v) for v in cast(list[Any], value)]
    if isinstance(value, dict):
        return {k: mcp_view(v) for k, v in cast(dict[Any, Any], value).items()}
    if value is None or isinstance(value, (str, int, float, bool, bytes, McpView)):
        return value
    if isinstance(value, AnyUrl):  # a resource's `uri`: a text, as Nuclear compares it
        return str(value)
    return McpView(value)


McpElicitResult = ElicitResult
"""What a test client's `onElicitation` answers to decline or cancel: `McpElicitResult(action = "decline")`."""


def _handler(fn: Callable[..., Any], view: Callable[..., tuple[Any, ...]]) -> Callable[..., Awaitable[Any]]:
    """A function of Nuclear (a lambda, a method) as a handler of FastMCP's client: it receives the arguments `view`
    gives (with Nuclear's names) and may answer a value or an awaitable one."""

    async def handle(*args: Any) -> Any:
        result = fn(*view(*args))
        return _unview(await result if inspect.isawaitable(result) else result)

    return handle


class McpClient:
    """A client of an `mcp` in the same process, for tests (`mcpClient(inject<Server>())`): each call opens a session;
    with `session = true` every call goes through one session, as a real client's do, so what a tool keeps in the
    session (`ctx.setState`) is there for the next call. Its answers are read with Nuclear's names (`McpView`). The handlers answer what the server asks the client:
    `onLog(message)` (`level`, `data`, `logger`), `onProgress(progress, total, message)`, `onSampling(messages,
    params)` (a text), `onElicitation(message, params)` (the content, or `McpElicitResult(action = "decline")`) and
    `roots` (the client's roots, URIs)."""

    def __init__(
        self,
        server: Mcp,
        on_log: Callable[..., Any] | None = None,
        on_progress: Callable[..., Any] | None = None,
        on_sampling: Callable[..., Any] | None = None,
        on_elicitation: Callable[..., Any] | None = None,
        roots: list[str] | None = None,
        session: bool = False,
    ) -> None:
        self._server = server.mcp_server()
        self._keep = session
        self._kept: Client[Any] | None = None
        self._stack = contextlib.AsyncExitStack()
        handlers: dict[str, Any] = {}
        if on_log is not None:
            handlers["log_handler"] = _handler(on_log, lambda message: (mcp_view(message),))
        if on_progress is not None:
            handlers["progress_handler"] = _handler(on_progress, lambda progress, total, message: (progress, total, message))
        if on_sampling is not None:
            handlers["sampling_handler"] = _handler(
                on_sampling, lambda messages, params, _context: (mcp_view(list(messages)), mcp_view(params))
            )
        if on_elicitation is not None:
            handlers["elicitation_handler"] = _handler(
                on_elicitation, lambda message, _type, params, _context: (message, mcp_view(params))
            )
        if roots is not None:
            handlers["roots"] = list(roots)
        self._handlers = handlers

    @contextlib.asynccontextmanager
    async def _session(self) -> AsyncGenerator[Client[Any]]:
        if not self._keep:
            async with Client(self._server, **self._handlers) as client:
                yield client
            return
        if self._kept is None:
            self._kept = await self._stack.enter_async_context(Client(self._server, **self._handlers))
        yield self._kept

    async def close(self) -> None:
        """Ends the session `session = true` keeps open."""
        self._kept = None
        await self._stack.aclose()

    async def initialize(self) -> Any:
        """The server's answer to the handshake: its `serverInfo` (`name`, `version`), `instructions` and
        `capabilities`."""
        async with self._session() as c:
            return mcp_view(c.initialize_result)

    async def list_tools(self) -> list[Any]:
        async with self._session() as c:
            return mcp_view(list(await c.list_tools()))

    async def call_tool(self, name: str, arguments: dict[str, Any] | None = None) -> Any:
        async with self._session() as c:
            return mcp_view(await c.call_tool(name, arguments or {}, raise_on_error=False))

    async def list_resources(self) -> list[Any]:
        async with self._session() as c:
            return mcp_view(list(await c.list_resources()))

    async def list_resource_templates(self) -> list[Any]:
        async with self._session() as c:
            return mcp_view(list(await c.list_resource_templates()))

    async def read_resource(self, uri: str) -> list[Any]:
        async with self._session() as c:
            return mcp_view(list(await c.read_resource(uri)))

    async def list_prompts(self) -> list[Any]:
        async with self._session() as c:
            return mcp_view(list(await c.list_prompts()))

    async def get_prompt(self, name: str, arguments: dict[str, Any] | None = None) -> Any:
        async with self._session() as c:
            return mcp_view(await c.get_prompt(name, arguments or {}))


def mcp_client(server: Mcp, **handlers: Any) -> McpClient:
    """A test client of an `mcp` (in memory, no transport), with the handlers of `McpClient`."""
    return McpClient(server, **handlers)


def _path(count: int, server: Mcp) -> str:
    return "/mcp" if count == 1 else f"/mcp/{server.mcp_name()}"


@contextlib.asynccontextmanager
async def serving(servers: Sequence[type], apps: dict[str, Any]) -> AsyncGenerator[None]:
    """Builds the app's MCP servers when it starts (after its connections) and their HTTP apps into `apps`, which
    `McpRoutes` serves: `/mcp`, or `/mcp/<name>` for several."""
    from .inject import inject

    async with contextlib.AsyncExitStack() as stack:
        for cls in servers:
            server = cast(Mcp, inject(cls))
            path = _path(len(servers), server)
            http = server.mcp_server().http_app(path=path)
            await stack.enter_async_context(http.router.lifespan_context(http))
            apps[path] = http
        try:
            yield
        finally:
            apps.clear()


class McpRoutes:
    """The ASGI middleware that sends `/mcp` (and `/mcp/<name>`) to the MCP servers' HTTP apps, after the app's
    guards: they check this endpoint as they check every route (ADR-synapsis-0007)."""

    def __init__(self, app: Any, apps: dict[str, Any], guards: Any = ()) -> None:
        self.app = app
        self.apps = apps
        self.guards = guards

    async def __call__(self, scope: Any, receive: Any, send: Any) -> None:
        if scope["type"] == "http":
            path: str = scope["path"]
            for prefix, http in self.apps.items():
                if path == prefix or path == prefix + "/":
                    from starlette.datastructures import Headers
                    from starlette.responses import JSONResponse

                    from .errors import error_body
                    from .guards import refusal

                    e = refusal(self.guards, Headers(scope=scope))
                    if e is not None:
                        await JSONResponse(status_code=e.status, content=error_body(e.status, e.message))(scope, receive, send)
                        return
                    await http(scope, receive, send)
                    return
        await self.app(scope, receive, send)


def _roots(servers: list[type]) -> list[type]:
    """The servers no other server of the project takes as a dependency: without a name, the one to serve."""
    import typing

    used: set[type] = set()
    for server in servers:
        hints = typing.get_type_hints(server.__init__) if "__init__" in vars(server) else {}
        used.update(t for t in hints.values() if t in servers)
    return [s for s in servers if s not in used]


async def _stdio(name: str | None) -> None:
    import importlib

    from .inject import inject
    from .lifecycle import running

    # the built project's MCP servers (app/mcp_servers.py), imported from the folder the command runs in: no web app,
    # so a client waits only for what the server uses
    try:
        project = importlib.import_module("app.mcp_servers")
    except ModuleNotFoundError as e:
        if e.name not in ("app", "app.mcp_servers"):
            raise
        sys.exit("python -m synapsis.mcp: run it in a built project that declares an mcp (app/mcp_servers.py)")
    every: list[type] = list(project.SERVERS)
    servers = [s for s in every if s.__name__ == name] if name is not None else _roots(every)
    if len(servers) != 1:
        names = ", ".join(s.__name__ for s in every)
        sys.exit(f"python -m synapsis.mcp <Name>: one of {names}")
    # the connections and listeners start as for HTTP; stdout carries only the protocol
    async with running(project.CONFIG(), project.COMPONENTS, project.LISTENERS):
        await cast(Mcp, inject(servers[0])).mcp_server().run_stdio_async(show_banner=False)


def main(argv: list[str] | None = None) -> None:
    args = sys.argv[1:] if argv is None else argv
    # what starts with a dash is the server's own option (it reads sys.argv), never its name
    names = [a for a in args if not a.startswith("-")]
    asyncio.run(_stdio(names[0] if names else None))


if __name__ == "__main__":
    main()
