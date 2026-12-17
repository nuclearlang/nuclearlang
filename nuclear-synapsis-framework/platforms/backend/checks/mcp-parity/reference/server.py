"""The parity oracle of spec 026 (design.md §6): a FastMCP 2.14.7 server written as FastMCP's documentation writes one,
with every function of FastMCP 2 that Nuclear's `mcp` offers. Its twin in Nuclear is ../twin; compare.py calls both
over stdio and compares their answers. A test oracle, not a product (root rule 13 is about products).

Run: python server.py (stdio)."""
from typing import Any

from fastmcp import Context, FastMCP
from fastmcp.exceptions import ToolError
from fastmcp.prompts.prompt import Message
from fastmcp.server.middleware import Middleware
from fastmcp.server.middleware.error_handling import ErrorHandlingMiddleware
from fastmcp.tools.tool import ToolResult
from pydantic import BaseModel


class Person(BaseModel):
    """A person, the structured answer of a tool."""

    name: str
    age: int


extras = FastMCP("extras-server", instructions="Extras.")


@extras.tool
def hello(name: str) -> str:
    """Says hello."""
    return f"Hello, {name}!"


@extras.resource("extras://version")
def extras_version() -> str:
    """The extras' version."""
    return "2"


@extras.prompt
def short(topic: str) -> str:
    """A short prompt."""
    return f"Be short about {topic}."


mcp = FastMCP(
    "parity-server",
    instructions="The parity server.",
    version="1.2.3",
    website_url="https://example.com",
    exclude_tags={"hidden"},
    mask_error_details=True,
    on_duplicate_tools="error",
    on_duplicate_resources="error",
    on_duplicate_prompts="error",
)
mcp.add_middleware(ErrorHandlingMiddleware())
calls = 0


class Counter(Middleware):
    """Counts every tool called."""

    async def on_call_tool(self, context: Any, call_next: Any) -> Any:
        global calls
        calls += 1
        return await call_next(context)


mcp.add_middleware(Counter())


@mcp.tool
def add(first: int, second: int) -> int:
    """Adds two numbers."""
    return first + second


@mcp.tool(title="Divide", tags={"math"}, annotations={"readOnlyHint": True, "idempotentHint": True}, meta={"unit": "none"})
def divide(dividend: float, divisor: float = 1.0) -> float:
    """Divides, with a title, tags, annotations and meta."""
    return dividend / divisor


@mcp.tool(name="shout")
def loud(text: str) -> str:
    """A tool with another name."""
    return text.upper()


@mcp.tool
def greet(name: str, title: str | None = None) -> str:
    """A greeting with an optional title."""
    if title is None:
        return f"Hi {name}"
    return f"Hi {title} {name}"


@mcp.tool
def words(text: str) -> list[str]:
    """A list of words."""
    return text.split(" ")


@mcp.tool
def person(name: str, age: int) -> Person:
    """A person, as structured content."""
    return Person(name=name, age=age)


@mcp.tool
def counts(text: str) -> dict[str, int]:
    """A map."""
    return {"chars": len(text), "words": len(text.split(" "))}


@mcp.tool
def nothing() -> None:
    """Nothing back."""
    return


@mcp.tool
def card(title: str) -> ToolResult:
    """A whole tool result."""
    return ToolResult(content=f"Card: {title}", structured_content={"title": title})


@mcp.tool
def refuse(reason: str) -> str:
    """Fails with an Err: the client reads its message."""
    raise ToolError(reason)


@mcp.tool(tags={"hidden"})
def secret() -> str:
    """Hidden by its tag."""
    return "never listed"


@mcp.tool
async def chatty(ctx: Context) -> str:
    """Writes to the client's log at every level."""
    await ctx.debug("a debug line")
    await ctx.info("an info line")
    await ctx.warning("a warning line")
    await ctx.error("an error line")
    return "logged"


@mcp.tool
async def count_to(steps: int, ctx: Context) -> int:
    """Reports its progress."""
    for step in range(1, steps + 1):
        await ctx.report_progress(step, steps, f"step {step}")
    return steps


@mcp.tool
def remember(text: str, ctx: Context) -> str:
    """Keeps a value in the call's state."""
    ctx.set_state("note", text)
    return ctx.get_state("note")


@mcp.tool
async def read_own(ctx: Context) -> str:
    """Reads one of its own resources."""
    contents = await ctx.read_resource("parity://version")
    return str(contents[0].content)


@mcp.tool
async def summarize(text: str, ctx: Context) -> str:
    """Asks the client's model."""
    reply = await ctx.sample(f"Summarize: {text}", max_tokens=50)
    return reply.text or ""


@mcp.tool
async def pick(ctx: Context) -> str:
    """Asks the user to choose."""
    answer = await ctx.elicit("Pick a color", response_type=["red", "green"])
    if answer.action == "accept":
        return answer.data
    return answer.action


@mcp.tool
async def count_roots(ctx: Context) -> int:
    """How many roots the client shares."""
    return len(await ctx.list_roots())


@mcp.resource("parity://version", mime_type="text/plain", tags={"info"})
def version_text() -> str:
    """The server's version, as text."""
    return "1.2.3"


@mcp.resource("parity://config", mime_type="application/json")
def config() -> dict[str, Any]:
    """A JSON resource."""
    return {"debug": False, "level": 3}


@mcp.resource("users://{user_id}/profile")
def profile(user_id: int) -> dict[str, Any]:
    """A user by id: a template."""
    return {"id": user_id, "name": f"user {user_id}"}


@mcp.resource("files://{path*}")
def file(path: str) -> str:
    """A path: a template with a wildcard."""
    return f"file at {path}"


@mcp.prompt
def explain(topic: str) -> str:
    """Explains a topic."""
    return f"Explain {topic}."


@mcp.prompt(title="Review", tags={"review"})
def review(code: str, language: str = "nuclear") -> list[Message]:
    """A conversation of two roles, with an optional argument."""
    return [Message(f"Review this {language} code: {code}"), Message("I will review it.", role="assistant")]


@mcp.tool
def calls_made() -> int:
    """How many tools were called before this one (counted by the middleware)."""
    return calls


mcp.mount(extras, prefix="extras")

if __name__ == "__main__":
    mcp.run(show_banner=False)
