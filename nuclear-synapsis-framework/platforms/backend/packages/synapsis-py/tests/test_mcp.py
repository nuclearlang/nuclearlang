"""synapsis.mcp: Nuclear's names linked to FastMCP's (arguments, URI parameters), the annotations' refusals."""

from __future__ import annotations

import pytest

from synapsis.mcp import Mcp, mcp_client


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
