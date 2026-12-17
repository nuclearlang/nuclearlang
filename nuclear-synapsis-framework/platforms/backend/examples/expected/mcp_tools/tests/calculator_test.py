from __future__ import annotations

from app.components.calculator.mcp.calculator_server import CalculatorServer
from app.components.notebook.mcp.notebook_server import NotebookServer
from synapsis import inject
from synapsis.mcp import mcp_client


class TestCalculator:
    async def test_lists_tools(self) -> None:
        "lists the tools, the mounted ones with their prefix"
        client = mcp_client(inject(CalculatorServer))
        names = [t.name for t in (await client.list_tools())]
        assert "add_numbers" in names
        assert "multiply" in names
        assert "units_km_to_miles" in names

    async def test_calls_a_tool(self) -> None:
        "calls a tool and gets its structured result"
        client = mcp_client(inject(CalculatorServer))
        result = await client.call_tool("add_numbers", {"first": 2, "second": 3})
        assert result.data == 5

    async def test_counts_calls(self) -> None:
        "a middleware hook runs around every call"
        server = inject(CalculatorServer)
        client = mcp_client(server)
        before = server.calls
        await client.call_tool("multiply", {"first": 4, "second": 5})
        assert server.calls == before + 1

    async def test_reads_resources(self) -> None:
        "reads a resource and a template linked to its parameter"
        client = mcp_client(inject(CalculatorServer))
        version = await client.read_resource("calc://version")
        assert version[0].text == "1.0.0"
        hello = await client.read_resource("greeting://Ada")
        assert hello[0].text == "Hello, Ada!"

    async def test_gets_a_prompt(self) -> None:
        "gets a prompt"
        client = mcp_client(inject(CalculatorServer))
        prompt = await client.get_prompt("explain", {"operation": "2 + 2"})
        assert prompt.messages[0].content.text == "Explain step by step how to compute 2 + 2."


class TestNotebook:
    async def test_excludes_tags(self) -> None:
        "a tool of an excluded tag is not listed"
        client = mcp_client(inject(NotebookServer))
        names = [t.name for t in (await client.list_tools())]
        assert "note_card" in names
        assert not ("hidden" in names)

    async def test_keeps_state(self) -> None:
        "a tool keeps a value in the state of its call"
        client = mcp_client(inject(NotebookServer))
        result = await client.call_tool("remember", {"text": "milk"})
        assert result.data == "milk"

    async def test_gives_a_tool_result(self) -> None:
        "a whole tool result gives its text and its structured content"
        client = mcp_client(inject(NotebookServer))
        result = await client.call_tool("note_card", {"title": "milk"})
        assert result.content[0].text == "note: milk"
        assert result.structured_content["title"] == "milk"

    async def test_answers_an_err(self) -> None:
        "an Err of a tool is a tool error with its message, through the errors middleware"
        client = mcp_client(inject(NotebookServer))
        result = await client.call_tool("broken", {})
        assert result.is_error
        assert "a secret detail" in result.content[0].text

    async def test_gets_messages(self) -> None:
        "a prompt of several messages keeps their roles"
        client = mcp_client(inject(NotebookServer))
        prompt = await client.get_prompt("review", {"note": "milk"})
        assert prompt.messages[1].role == "assistant"
