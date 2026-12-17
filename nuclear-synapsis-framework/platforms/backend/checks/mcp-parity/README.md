# The MCP parity check (spec 026, design.md §6)

Proves that an `mcp` written in Nuclear answers what the same server written with FastMCP 2.14.7 answers.

- `reference/server.py`: a FastMCP server written as FastMCP's documentation writes one, with every function of
  FastMCP 2 that the kind `mcp` offers (tools of every return, names, titles, tags, annotations, meta, optional
  arguments, a model, a whole `ToolResult`, errors, hidden tags, masked details, the context's log, progress, state,
  resources, sampling, elicitation, roots; resources, JSON, templates with a wildcard; prompts of one and two roles; a
  mounted server; the errors middleware and a middleware hook). A test oracle, not a product.
- `twin/`: the same server in Nuclear (a backend project, built with `fastapi`).
- `compare.py`: one MCP client calls both over stdio the same way (initialize, the four lists, 41 calls with their
  logs, progress, sampling, elicitation and roots) and compares every answer as JSON; a difference prints its JSON
  path. A difference is fixed in the runtime, never in the expected answers.

Run by `checks/fastapi-check/check.sh`; by hand:

```sh
cargo run -q -p nuclear-cli -- build checks/mcp-parity/twin
nuclearlang/tools/python/.venv/bin/python -W ignore checks/mcp-parity/compare.py checks/mcp-parity/twin/build
PARITY_SHOW=1 ...   # also every answer of the reference
```

Not compared yet, because the kind does not offer them (spec 026's later phases): images, audio and files,
`@import`, `McpRemote`, background tasks, auth, tool transformations, `McpToolInjection`, enabling and disabling at
run time, the list-changed notifications.
