"""The parity check of spec 026 (design.md §6): one MCP client calls FastMCP's reference server (reference/server.py)
and its twin in Nuclear (twin/, built with fastapi) the same way, over stdio, and compares every answer as JSON:
initialize, the four lists, every tool (also its errors, its logs, progress, sampling, elicitation and roots), every
resource and template, every prompt, ping. A difference is fixed in the runtime, never in this file.

Run: python compare.py <twin's build folder>; exit 1 on a difference."""
import asyncio
import json
import os
import sys
from typing import Any

from fastmcp import Client
from fastmcp.client.elicitation import ElicitResult
from fastmcp.client.transports import StdioTransport
from mcp.types import Root

HERE = os.path.dirname(os.path.abspath(__file__))
PY = sys.executable

# (operation, arguments): the calls made to both servers, in order
CALLS: list[tuple[str, Any]] = [
    ("tools/call", ("add", {"first": 2, "second": 3})),
    ("tools/call", ("add", {"first": "two", "second": 3})),
    ("tools/call", ("add", {"first": 2})),
    ("tools/call", ("divide", {"dividend": 9})),
    ("tools/call", ("divide", {"dividend": 9, "divisor": 2})),
    ("tools/call", ("divide", {"dividend": 1, "divisor": 0})),
    ("tools/call", ("shout", {"text": "hey"})),
    ("tools/call", ("loud", {"text": "hey"})),
    ("tools/call", ("greet", {"name": "Ada"})),
    ("tools/call", ("greet", {"name": "Ada", "title": "Dr."})),
    ("tools/call", ("words", {"text": "a b c"})),
    ("tools/call", ("person", {"name": "Ada", "age": 36})),
    ("tools/call", ("counts", {"text": "a b"})),
    ("tools/call", ("nothing", {})),
    ("tools/call", ("card", {"title": "x"})),
    ("tools/call", ("refuse", {"reason": "not today"})),
    ("tools/call", ("secret", {})),
    ("tools/call", ("missing", {})),
    ("tools/call", ("chatty", {})),
    ("tools/call", ("count_to", {"steps": 3})),
    ("tools/call", ("remember", {"text": "milk"})),
    ("tools/call", ("read_own", {})),
    ("tools/call", ("summarize", {"text": "a long text"})),
    ("tools/call", ("pick", {})),
    ("tools/call", ("pick", {})),
    ("tools/call", ("count_roots", {})),
    ("tools/call", ("extras_hello", {"name": "Ada"})),
    ("tools/call", ("calls_made", {})),
    ("resources/read", "parity://version"),
    ("resources/read", "parity://config"),
    ("resources/read", "users://7/profile"),
    ("resources/read", "users://seven/profile"),
    ("resources/read", "files://a/b/c.txt"),
    ("resources/read", "extras://extras/version"),
    ("resources/read", "nowhere://x"),
    ("prompts/get", ("explain", {"topic": "MCP"})),
    ("prompts/get", ("explain", {})),
    ("prompts/get", ("review", {"code": "x = 1"})),
    ("prompts/get", ("review", {"code": "x = 1", "language": "python"})),
    ("prompts/get", ("extras_short", {"topic": "tests"})),
    ("ping", None),
]


def dump(value: Any) -> Any:
    if hasattr(value, "model_dump"):
        return value.model_dump(mode="json", by_alias=True, exclude_none=True)
    if isinstance(value, list):
        return [dump(v) for v in value]
    return value


async def run(transport: StdioTransport) -> dict[str, Any]:
    events: list[Any] = []
    elicited = iter(["accept", "decline"])

    async def log(m: Any) -> None:
        events.append(["log", m.level, m.data])

    async def progress(p: float, t: float | None, msg: str | None) -> None:
        events.append(["progress", p, t, msg])

    async def sample(messages: Any, params: Any, context: Any) -> str:
        events.append(["sampling", dump(messages), params.maxTokens])
        return "short"

    async def elicit(message: str, response_type: Any, params: Any, context: Any) -> ElicitResult[Any]:
        events.append(["elicitation", message, dump(params.requestedSchema)])
        action = next(elicited)
        return ElicitResult(action="accept", content=response_type(value="green")) if action == "accept" else ElicitResult(action=action)

    client = Client(transport, log_handler=log, progress_handler=progress, sampling_handler=sample,
                    elicitation_handler=elicit, roots=[Root(uri="file:///a"), Root(uri="file:///b")])  # type: ignore[arg-type]
    out: dict[str, Any] = {}
    async with client:
        init = client.initialize_result
        out["initialize"] = dump(init)
        out["tools/list"] = dump((await client.list_tools_mcp()).tools)
        out["resources/list"] = dump((await client.list_resources_mcp()).resources)
        out["resources/templates/list"] = dump((await client.list_resource_templates_mcp()).resourceTemplates)
        out["prompts/list"] = dump((await client.list_prompts_mcp()).prompts)
        for i, (op, args) in enumerate(CALLS):
            events.clear()
            try:
                if op == "tools/call":
                    answer = dump(await client.call_tool_mcp(args[0], args[1]))
                elif op == "resources/read":
                    answer = dump((await client.read_resource_mcp(args)).contents)
                elif op == "prompts/get":
                    answer = dump(await client.get_prompt_mcp(args[0], args[1]))
                else:
                    answer = await client.ping()
            except Exception as e:  # an MCP error: its message is the answer
                answer = {"error": type(e).__name__, "message": str(e)}
            out[f"{i:02} {op} {json.dumps(args)}"] = {"answer": answer, "events": list(events)}
    return out


def diff(x: Any, y: Any, path: str = "") -> list[tuple[str, Any, Any]]:
    """Where two answers differ, as JSON paths (`[3].outputSchema.properties`)."""
    if isinstance(x, dict) and isinstance(y, dict):
        return [d for k in sorted(set(x) | set(y)) for d in diff(x.get(k), y.get(k), f"{path}.{k}")]
    if isinstance(x, list) and isinstance(y, list) and len(x) == len(y):
        return [d for i, (p, q) in enumerate(zip(x, y)) for d in diff(p, q, f"{path}[{i}]")]
    return [] if x == y else [(path or ".", x, y)]


def main() -> None:
    twin = sys.argv[1]
    reference = StdioTransport(PY, ["-W", "ignore", os.path.join(HERE, "reference", "server.py")])
    nuclear = StdioTransport(PY, ["-W", "ignore", "-m", "synapsis.mcp", "ParityServer"], cwd=twin)
    a = asyncio.run(run(reference))
    b = asyncio.run(run(nuclear))
    differences = 0
    for key in a:
        if a[key] != b.get(key):
            differences += 1
            print(f"✗ {key}")
            for path, x, y in diff(a[key], b.get(key)):
                print(f"    {path}: reference {json.dumps(x)} · nuclear {json.dumps(y)}")
    if os.environ.get("PARITY_SHOW"):
        print(json.dumps(a, indent=1, sort_keys=True))
    print(f"mcp parity: {len(a)} answers compared, {differences} different")
    sys.exit(1 if differences else 0)


if __name__ == "__main__":
    main()
