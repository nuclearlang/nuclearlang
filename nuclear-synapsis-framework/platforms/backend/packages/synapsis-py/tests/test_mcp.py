"""synapsis.mcp: Nuclear's names linked to FastMCP's (arguments, URI parameters), the annotations' refusals."""

from __future__ import annotations

import pytest
from annotated_types import Ge
from pydantic import Field
from typing import Annotated

from synapsis import AppError, Err, Model, Ok, Result
from synapsis.mcp import Mcp, McpContext, McpElicitResult, McpMessage, mcp_client


class Notes(Mcp):
    instructions = "Notes."
    include_tags = ["public"]

    @Mcp.tool(title="Add", outputSchema=None, tags=["public"])
    def add_note(self, text: str) -> str:
        """Adds a note."""
        return text

    @Mcp.tool(tags=["private"])
    def hidden(self) -> str:
        """Left out by include_tags."""
        return ""

    @Mcp.resource("notes://{noteId}/{restOfPath*}", mimeType="text/plain", tags=["public"])
    def note(self, note_id: int, rest_of_path: str) -> str:
        """A note by its id."""
        return f"{note_id}:{rest_of_path}"


async def test_arguments_and_uri_parameters_are_linked_in_any_case() -> None:
    client = mcp_client(Notes())
    tools = await client.list_tools()
    assert [t.name for t in tools] == ["add_note"]
    assert tools[0].title == "Add"
    templates = await client.list_resource_templates()
    assert templates[0].uriTemplate == "notes://{note_id}/{rest_of_path*}"
    assert templates[0].mimeType == "text/plain"
    read = await client.read_resource("notes://7/a/b")
    assert read[0].text == "7:a/b"
    assert read[0].uri == "notes://7/a/b"  # a URL is its text, as Nuclear compares it
    info = await client.initialize()
    assert info.serverInfo.name == "notes"


def test_a_middleware_hook_has_a_hooks_name() -> None:
    with pytest.raises(TypeError, match="a hook is one of"):

        class Wrong(Mcp):  # pyright: ignore[reportUnusedClass]
            @Mcp.middleware
            async def on_everything(self, context: object, next_: object) -> None: ...


def test_two_tools_of_one_name_are_refused() -> None:
    class Twice(Mcp):
        @Mcp.tool("same")
        def first(self) -> str:
            """One."""
            return ""

        @Mcp.tool("same")
        def second(self) -> str:
            """Two."""
            return ""

    with pytest.raises(ValueError, match="already exists"):
        Twice().mcp_server()


class Results(Mcp):
    mask_error_details = True

    @Mcp.tool()
    async def found(self, n: int) -> Result[AppError, int]:
        """Ok gives its value."""
        return Ok(n * 2)

    @Mcp.tool()
    def missing(self) -> Result[AppError, int]:
        """Err gives a tool error with its message."""
        return Err(AppError("no such note"))

    @Mcp.tool()
    def crash(self) -> str:
        """An unexpected failure is masked."""
        raise RuntimeError("a secret detail")

    @Mcp.prompt()
    def chat(self) -> list[McpMessage]:
        """Two messages."""
        return [McpMessage("hi"), McpMessage("hello", role="assistant")]


async def test_a_result_is_unwrapped_and_its_err_is_a_tool_error() -> None:
    client = mcp_client(Results())
    tools = {t.name: t for t in await client.list_tools()}
    assert (tools["found"].outputSchema or {})["properties"] == {"result": {"type": "integer"}}
    assert (await client.call_tool("found", {"n": 4})).data == 8
    err = await client.call_tool("missing")
    assert err.is_error and err.content[0].text == "no such note"  # pyright: ignore[reportAttributeAccessIssue]
    crash = await client.call_tool("crash")
    assert crash.is_error and "secret" not in crash.content[0].text  # pyright: ignore[reportAttributeAccessIssue]


async def test_a_prompt_returns_messages_with_their_roles() -> None:
    prompt = await mcp_client(Results()).get_prompt("chat")
    assert [m.role for m in prompt.messages] == ["user", "assistant"]
    assert prompt.messages[1].content.text == "hello"  # pyright: ignore[reportAttributeAccessIssue]


class Person(Model):
    name: str
    age: int


class Typed(Mcp):
    """The answers as FastMCP reads them from a module's functions (the generated code's annotations are texts)."""

    @Mcp.tool()
    def person(self, name: str) -> Person:
        """A model: its own schema, not a wrapped `{}`."""
        return Person(name=name, age=1)

    @Mcp.tool()
    def nothing(self) -> None:
        """No answer: no output schema."""

    @Mcp.prompt()
    def explain(self, topic: str) -> str:
        """A text argument: no "Provide as a JSON string"."""
        return topic

    @Mcp.tool()
    def zeta(self) -> int:
        """Declared last: listed last."""
        return 0


async def test_types_are_resolved_and_the_order_is_the_declarations() -> None:
    client = mcp_client(Typed())
    tools = {t.name: t for t in await client.list_tools()}
    assert list(tools) == ["person", "nothing", "zeta"]
    assert tools["person"].outputSchema["properties"].keys() == {"name", "age"}
    assert tools["nothing"].outputSchema is None
    assert (await client.call_tool("person", {"name": "Ada"})).structured_content == {"name": "Ada", "age": 1}
    prompt = (await client.list_prompts())[0]
    assert prompt.arguments[0].description is None


class Queries(Mcp):
    @Mcp.resource("items://{categoryName}{?pageSize,sort}")
    def items(self, category_name: str, page_size: int = 10, sort: str = "id") -> str:
        """Items of a category."""
        return f"{category_name}:{page_size}:{sort}"

    @Mcp.resource("broken://resource")
    def broken(self) -> Result[Exception, str]:
        """Fails with an Err."""
        return Err(Exception("no such resource"))


async def test_a_query_is_linked_and_a_resources_err_is_a_resource_error() -> None:
    client = mcp_client(Queries())
    templates = await client.list_resource_templates()
    assert templates[0].uriTemplate == "items://{category_name}{?page_size,sort}"
    assert (await client.read_resource("items://books"))[0].text == "books:10:id"
    assert (await client.read_resource("items://books?page_size=5&sort=name"))[0].text == "books:5:name"
    with pytest.raises(Exception, match="no such resource"):
        await client.read_resource("broken://resource")


class Rules(Mcp):
    @Mcp.tool()
    def bounded(self, count: Annotated[int, Ge(1), Field(description="how many")]) -> int:
        """A parameter with a rule and a description."""
        return count


async def test_a_parameters_rules_are_its_schemas_and_checked() -> None:
    client = mcp_client(Rules())
    tools = await client.list_tools()
    assert tools[0].inputSchema["properties"]["count"] == {"description": "how many", "minimum": 1, "type": "integer"}
    assert (await client.call_tool("bounded", {"count": 2})).data == 2
    refused = await client.call_tool("bounded", {"count": 0})
    assert refused.is_error  # pyright: ignore[reportAttributeAccessIssue]


def test_a_hook_reads_and_writes_mcp_with_nuclear_names() -> None:
    from mcp.types import ToolAnnotations

    from synapsis.mcp import _unview, hook_view

    annotations = ToolAnnotations(readOnlyHint=False)
    view = hook_view(annotations)
    view.read_only_hint = True
    assert annotations.readOnlyHint is True
    arguments = {"a": 1}
    assert hook_view(arguments) is arguments  # a map is changed in place
    assert _unview([view]) == [annotations]


def test_the_settings_of_config_nuc_reach_the_middleware(monkeypatch: pytest.MonkeyPatch) -> None:
    from synapsis import mcp

    monkeypatch.setattr(mcp, "_settings", {})
    assert mcp.McpRateLimit().max_requests_per_second == 10.0  # FastMCP's default
    mcp.configure(rate_limit=5, rate_limit_burst=7, errors_traceback=True, cache_ttl=30)
    limit = mcp.McpRateLimit()
    assert (limit.max_requests_per_second, limit.burst_capacity) == (5, 7)
    assert mcp.McpErrors().include_traceback is True
    assert mcp.McpCache()._call_tool_settings == {"ttl": 30}


class Asking(Mcp):
    @Mcp.tool()
    async def ask(self, ctx: McpContext) -> str:
        """Logs, reports progress, samples, elicits and counts the roots."""
        await ctx.info("hello?")
        await ctx.report_progress(1, 2, "half")
        reply = await ctx.sample("Hi")
        answer = await ctx.elicit("Name?", response_type=str)
        roots = await ctx.list_roots()
        return f"{getattr(reply, 'text', '')}|{answer.action}|{len(roots)}"


async def test_the_test_client_answers_what_the_server_asks() -> None:
    seen: list[object] = []
    client = mcp_client(
        Asking(),
        on_log=lambda m: seen.append(m.data["msg"]),
        on_progress=lambda p, t, m: seen.append((p, t, m)),
        on_sampling=lambda messages, params: f"re: {messages[0].content.text}",
        on_elicitation=lambda message, params: McpElicitResult(action="decline"),
        roots=["file:///a", "file:///b"],
    )
    result = await client.call_tool("ask", {})
    assert result.data == "re: Hi|decline|2"
    assert seen == ["hello?", (1, 2, "half")]


def test_an_mcp_over_stdio_starts_without_the_web_app() -> None:
    # what `python -m synapsis.mcp` loads before it answers: a client waits for it (FastMCP's own imports are its floor)
    import subprocess
    import sys

    code = "import sys, synapsis.mcp, synapsis.lifecycle; from synapsis import Result, AppError, inject; print(sorted(m for m in ('fastapi', 'sqlalchemy', 'synapsis.app', 'synapsis.orm') if m in sys.modules)); print(callable(inject))"
    out = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, check=True).stdout.split()
    assert out == ["[]", "True"], out


class _SetServer(Mcp):
    pass


class _RootServer(Mcp):
    def __init__(self, tools: _SetServer) -> None:
        self.tools = tools


def test_without_a_name_stdio_serves_the_server_no_other_takes_as_a_dependency() -> None:
    from synapsis.mcp import _roots

    assert _roots([_SetServer, _RootServer]) == [_RootServer]
    assert _roots([_SetServer]) == [_SetServer]


def test_an_option_of_the_server_is_never_taken_for_its_name(monkeypatch) -> None:
    import synapsis.mcp as mcp

    named: list[str | None] = []

    async def stdio(name: str | None) -> None:
        named.append(name)

    monkeypatch.setattr(mcp, "_stdio", stdio)
    mcp.main(["--informs"])
    mcp.main(["--informs", "Notebook"])
    assert named == [None, "Notebook"]


async def test_the_handshake_gives_the_apps_version(monkeypatch) -> None:
    from synapsis import mcp

    monkeypatch.setitem(mcp._settings, "app_version", "1.2.3")

    class Versioned(Mcp):
        pass

    assert (await mcp_client(Versioned()).initialize()).serverInfo.version == "1.2.3"


class Remembers(Mcp):
    @Mcp.tool(outputSchema=None)
    async def keep(self, value: str, ctx: McpContext) -> str:
        """Keeps value in the session and answers the one kept before."""
        before = await ctx.get_state("value")
        await ctx.set_state("value", value)
        return str(before)


async def test_a_kept_session_remembers_its_state_and_a_call_alone_does_not() -> None:
    kept = mcp_client(Remembers(), session=True)
    await kept.call_tool("keep", {"value": "a"})
    assert (await kept.call_tool("keep", {"value": "b"})).content[0].text == "a"
    await kept.close()
    alone = mcp_client(Remembers())
    await alone.call_tool("keep", {"value": "a"})
    assert (await alone.call_tool("keep", {"value": "b"})).content[0].text == "None"


def test_the_apps_guards_check_the_mcp_endpoint() -> None:
    """`/mcp` is a route of the app: without the token 401, from a web page 403, with the one error body; with the
    token the server answers."""
    from fastapi.testclient import TestClient

    from synapsis import AppConfig, NoOrigin, Token, create_app

    class Guarded(AppConfig):
        guards = [NoOrigin(), Token(value="s3cret")]

    hello = {
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "0"}},
    }
    accept = {"Accept": "application/json, text/event-stream"}
    token = {**accept, "Authorization": "Bearer s3cret"}
    with TestClient(create_app(Guarded(), mcp=[Notes])) as c:
        refused = c.post("/mcp", json=hello, headers=accept)
        assert refused.status_code == 401
        assert refused.json() == {"status": 401, "message": "a valid token in the header 'Authorization' is required"}
        assert c.post("/mcp", json=hello, headers={**token, "Origin": "https://evil.example"}).status_code == 403
        assert c.post("/mcp", json=hello, headers=token).status_code == 200
    with TestClient(create_app(AppConfig(), mcp=[Notes])) as c:
        assert c.post("/mcp", json=hello, headers=accept).status_code == 200
