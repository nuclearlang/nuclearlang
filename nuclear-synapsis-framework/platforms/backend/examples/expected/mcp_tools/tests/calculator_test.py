from __future__ import annotations

from app.components.calculator.mcp.calculator_server import CalculatorServer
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
