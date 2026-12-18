---
status: accepted
date: 2026-12-18
deciders: Julian Molina
---
# ADR-0002: The MCP server is a Synapsis backend whose tools are in sets

## Context and problem
ADR-platform-0019 makes the server Nuclear's manual, with a few tools always listed and the others found by name.
The server was a project of the `python` dialect that imported the Smart Graph's package (ADR-mcp-0001), and the
graph is archived. Synapsis has a kind for MCP servers (`mcp`, FastMCP 3), and a product is made with the platform
(ADR-platform-0004).

## Decision
1. The server is a Synapsis backend (`tools/mcp`, dialect `fastapi`): its tools are methods of `mcp` servers in the
   component `server`; what they use is in components of their own (`manual`, `toolchain`, `research`, `migration`),
   reached through their app components.
2. `NuclearServer` lists eight tools. Each other set is a server of its own; `tool_run` calls it in memory
   (`mcpClient`), so a tool of a set validates its arguments and asks the user exactly as a listed one, and the
   client's elicitation is forwarded to the set.
3. `nuclear-mcp` is the runtime's `synapsis.mcp:main`, which serves the one server no other server uses.
4. The manual is packaged with the server (`app/manual`); the documents each page is made from are recorded outside
   the package, with their SHA-256, and a test fails when one changes.
5. `--informs` limits `tool_run` to what reads and teaches; there is no `--skip` and no `nuclear-mcp tools`: the
   sets are not listed, so a second server beside it adds no tool twice.

## Options considered
1. Keep the `python` dialect project: hand-made what the `mcp` kind gives (the schemas, the elicitation, the state).
2. One server with every tool, hidden by a filter: a client would still validate and list them all.
3. A Synapsis backend with a server per set, called in memory.

## Consequences
- Positive: the server is written as any Synapsis MCP server, tested with `mcpClient`; a set is added as a file.
- Negative: FastMCP 3 starts in about 0.4 s, as the server it replaces; a tool of a set is one call deeper.

## References
- Replaces ADR-mcp-0001. Follows ADR-platform-0019.
