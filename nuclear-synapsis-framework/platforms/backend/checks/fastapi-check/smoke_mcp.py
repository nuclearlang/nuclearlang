"""The MCP example (examples/examples-fastapi/mcp_tools) as a client sees it: over stdio (`python -m synapsis.mcp`) and
over HTTP (`/mcp/<name>` of the running app): its tools (a mounted server's with its prefix), a tool's result, a
template linked to its parameter, a log message; and the notebook's calls back to the client: progress, sampling,
elicitation, roots. Run from the example's build/."""
import asyncio, os, subprocess, sys, time
from fastmcp import Client
from fastmcp.client.elicitation import ElicitResult
from fastmcp.client.transports import StdioTransport

PY = sys.executable

async def check(client, label):
    logs = []

    async def log(m):
        logs.append(m.data)

    client = Client(client.transport, log_handler=log)
    async with client:
        tools = sorted(t.name for t in await client.list_tools())
        r = await client.call_tool("multiply", {"first": 6, "second": 7})
        g = await client.read_resource("greeting://Ada")
        t = [t.uriTemplate for t in await client.list_resource_templates()]
        assert tools == ["add_numbers", "multiply", "units_km_to_miles"], tools
        assert r.data == 42, r
        assert g[0].text == "Hello, Ada!", g
        assert t == ["greeting://{user_name}"], t
        assert any("multiplying 6 by 7" in str(m) for m in logs), logs
        print(f"mcp over {label}: ok")


async def sample(messages, params, context):
    return "short: " + messages[0].content.text


async def elicit(message, response_type, params, context):
    return ElicitResult(action="accept", content=response_type(value="green"))


async def notebook(transport, label):
    steps = []

    async def progress(p, total, message):
        steps.append(p)

    client = Client(transport, sampling_handler=sample, elicitation_handler=elicit, roots=["file:///tmp/a", "file:///tmp/b"],
                    progress_handler=progress)
    async with client:
        assert (await client.call_tool("count_to", {"steps": 3})).data == 3
        assert steps == [1, 2, 3], steps
        assert (await client.call_tool("summarize", {"text": "a long text"})).data == "short: Summarize: a long text"
        assert (await client.call_tool("pick_color", {})).data == "green"
        assert (await client.call_tool("count_roots", {})).data == 2
        print(f"mcp notebook over {label}: progress, sampling, elicitation, roots ok")

async def main():
    await check(Client(StdioTransport(PY, ["-m", "synapsis.mcp", "CalculatorServer"], cwd=os.getcwd())), "stdio")
    await notebook(StdioTransport(PY, ["-m", "synapsis.mcp", "NotebookServer"], cwd=os.getcwd()), "stdio")
    srv = subprocess.Popen([PY, "-m", "synapsis.server", "--port", "8765"], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
    try:
        for _ in range(100):  # until uvicorn says it is ready
            line = srv.stderr.readline() if srv.stderr else ""
            if "Uvicorn running" in line or srv.poll() is not None:
                break
        time.sleep(0.2)
        await check(Client("http://127.0.0.1:8765/mcp/calculator-server"), "http")
        await notebook("http://127.0.0.1:8765/mcp/notebook-server", "http")
    finally:
        srv.terminate(); srv.wait()

asyncio.run(main())
