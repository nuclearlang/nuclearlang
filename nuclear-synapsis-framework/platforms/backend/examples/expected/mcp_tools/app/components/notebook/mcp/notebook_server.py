from __future__ import annotations

from synapsis import AppError, Err, Result
from synapsis.mcp import Mcp, McpContext, McpErrors, McpMessage, McpToolResult
from typing import Any


class NotebookServer(Mcp):
    """
    A notebook over MCP: the call's context (progress, state, the client's model, a question to the user, the roots),
    a prompt of several messages, a whole tool result, a tool left out by its tag and the errors middleware.
    """

    instructions: str = "Keeps notes and asks the client's model and user."
    exclude_tags: list[str] = ["internal"]
    mask_error_details: bool = True

    def __init__(self, errors: McpErrors) -> None:
        self.errors = errors

    @Mcp.tool()
    async def count_to(self, steps: int, ctx: McpContext) -> int:
        """Counts to a number, reporting the progress of each step."""
        for step in range(1, steps + 1):
            await ctx.report_progress(step, steps, f"step {step}")
        return steps

    @Mcp.tool()
    async def remember(self, text: str, ctx: McpContext) -> str:
        """Keeps a value in the state of this session and reads it back."""
        await ctx.set_state("note", text)
        return await ctx.get_state("note")

    @Mcp.tool()
    async def summarize(self, text: str, ctx: McpContext) -> str:
        """Asks the client's model to summarize a text."""
        reply = await ctx.sample(f"Summarize: {text}", max_tokens=50)
        return reply.text if reply.text is not None else ""

    @Mcp.tool()
    async def pick_color(self, ctx: McpContext) -> str:
        """Asks the user to choose a color."""
        answer = await ctx.elicit("Pick a color", response_type=["red", "green"])
        if answer.action == "accept":
            return answer.data
        return answer.action

    @Mcp.tool()
    async def count_roots(self, ctx: McpContext) -> int:
        """How many roots the client shares."""
        roots: list[Any] = await ctx.list_roots()
        return len(roots)

    @Mcp.tool()
    def note_card(self, title: str) -> McpToolResult:
        """A text and its structured form at once."""
        return McpToolResult(content=f"note: {title}", structured_content={"title": title})

    @Mcp.tool()
    def broken(self) -> Result[AppError, str]:
        """Fails on purpose: the client gets a tool error with the message."""
        return Err(AppError("a secret detail"))

    @Mcp.tool(tags=["internal"])
    def hidden(self) -> str:
        """Left out of the list by `excludeTags`."""
        return "hidden"

    @Mcp.prompt()
    def review(self, note: str) -> list[McpMessage]:
        """A conversation that starts a review of a note."""
        return [
            McpMessage(f"Review this note: {note}"),
            McpMessage("I will review it.", role="assistant"),
        ]
