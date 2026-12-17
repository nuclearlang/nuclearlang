from __future__ import annotations

from app.components.calculator.mcp.units_server import UnitsServer
from synapsis.mcp import Mcp, McpContext, McpMiddlewareContext, McpNext, McpTiming
from typing import Any, Callable, cast
import functools


def _public_names[_F: Callable[..., Any]](**_names: str) -> Callable[[_F], _F]:
    """Shows the parameters renamed for Python (`list_`) by their own names (`list`) to whoever reads the signature
    or passes them by name (a route, an MCP or LangChain tool, a keyword call)."""
    import inspect as _inspect

    def _wrap(_fn: _F) -> _F:
        _back = {_public: _local for _local, _public in _names.items()}

        def _locals(_kwargs: dict[str, Any]) -> dict[str, Any]:
            return {_back.get(_k, _k): _v for _k, _v in _kwargs.items()}

        @functools.wraps(_fn)
        async def _call_async(*_args: Any, **_kwargs: Any) -> Any:
            return await _fn(*_args, **_locals(_kwargs))

        @functools.wraps(_fn)
        def _call(*_args: Any, **_kwargs: Any) -> Any:
            return _fn(*_args, **_locals(_kwargs))

        _out = _call_async if _inspect.iscoroutinefunction(_fn) else _call
        _sig = _inspect.signature(_fn)
        _params = [_p.replace(name=_names.get(_p.name, _p.name)) for _p in _sig.parameters.values()]
        setattr(_out, "__signature__", _sig.replace(parameters=_params))
        _out.__annotations__ = {_names.get(_k, _k): _v for _k, _v in _fn.__annotations__.items()}
        return cast(_F, _out)

    return _wrap


class CalculatorServer(Mcp):
    """
    A calculator over MCP: tools, a resource, a template, a prompt, a middleware hook, the timing middleware and the
    units server mounted under "units".
    """

    _mount_units = "units"
    instructions: str = "Adds and multiplies numbers."
    version: str = "1.0.0"
    calls: int = 0

    def __init__(self, units: UnitsServer, timing: McpTiming) -> None:
        self.units = units
        self.timing = timing

    @Mcp.tool(tags=["math"], annotations={"readOnlyHint": True, "idempotentHint": True})
    def add_numbers(self, first: int, second: int) -> int:
        """Adds two numbers."""
        return first + second

    @Mcp.tool("multiply", title="Multiply")
    async def times(self, first: int, second: int, ctx: McpContext) -> int:
        """Multiplies two numbers and says so in the client's log."""
        await ctx.info(f"multiplying {first} by {second}")
        return first * second

    @Mcp.resource("calc://version", mime_type="text/plain")
    def version_text(self) -> str:
        """The calculator's version."""
        return "1.0.0"

    @Mcp.resource("greeting://{userName}")
    def greeting(self, user_name: str) -> str:
        """A greeting for a user, by name."""
        return f"Hello, {user_name}!"

    @Mcp.prompt()
    def explain(self, operation: str) -> str:
        """Asks to explain an operation step by step."""
        return f"Explain step by step how to compute {operation}."

    @Mcp.middleware
    @_public_names(next_="next")
    async def on_call_tool(self, context: McpMiddlewareContext, next_: McpNext) -> Any:
        """Counts the tools called."""
        self.calls += 1
        return await next_(context)
