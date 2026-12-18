---
status: proposed
date: 2026-12-17
deciders: Julian Molina
---
# ADR-0006: An MCP server is the kind `mcp` of the plugin `mcp`, written with FastMCP's annotations and held to FastMCP 2

## Context and problem

A user wants to write an MCP server in Nuclear as fast as with FastMCP 2 (Python), for any dialect of the backend.
Nothing about MCP exists as a kind, a plugin or type definitions: Nuclear's own MCP server (`tools/mcp`) is a
`python` dialect project over the `mcp` SDK, product tooling, not something a user can write.

LangChain and LangGraph came as kinds of the backend platform behind the plugin `ai` (`tools`, `agent`, `state`,
`graph`), one implementation per dialect and one runtime module each (ADR-synapsis-0004). An MCP server is close to
`tools` (a method with a doc comment is a tool), and the user decided on 2026-12-17 that the two must never collide:
an MCP server is not an agent's tools, and a project may use both.

## Decision

1. **A plugin of the backend.** `plugins(mcp = true)` in `config.nuc` enables the kind `mcp`; every dialect of the
   backend implements it (`fastapi`: `synapsis.mcp` over FastMCP itself; `nestjs` postponed by the user, warned
   by N0305 until it brings the plugin: `[platform] plugin_kinds`). An MCP server gets what a backend already has: injection,
   guards, telemetry, environments, the HTTP app, `nuclear run` and `nuclear test`.
2. **One kind, with annotations.** A server is one declaration, `mcp Name(deps)`; what each method is comes from an
   annotation: `@tool`, `@resource("uri")`, `@prompt`, `@middleware`, and `@mount` on a constructor parameter. Their arguments are FastMCP's (`name`, `title`, `tags`, `annotations`, `meta`, `task`...) in
   camelCase, so a FastMCP server is read and written again almost line for line. Names follow the target's
   naming, as an ORM maps a column: `addTask` is the tool `add_task` in Python, and a URI's `{taskId}` is linked to
   its parameter in any case (`[decorators] routes`, N0315). A method without an annotation is
   a helper.
3. **Tied to the kind.** The annotations are valid only inside `mcp`: the platform's contract lists, for a decorator,
   the kinds where it may be written (`[decorators.kinds]`, a generic capability, N0314 elsewhere). The templates
   consume them and write the runtime's registration (`@Mcp.tool(...)`), never a bare name of the target,
   so a project with `ai` and `mcp` has no name twice.
4. **FastMCP is the rule of behaviour.** Where the protocol leaves a choice, FastMCP decides, as TypeORM decides for
   migrations (ADR-backend-0002): FastMCP 3 (3.4.16) since 2026-12-17, when the user moved to it for the advisories of
   FastMCP 2. Where FastMCP 3 dropped what the kind offers (a model as a resource's answer, one `McpMessage` as a
   prompt's, the later mounted server winning a name), the runtime keeps it. The proof: FastMCP 2.14.7's tests and
   examples ported to Nuclear and green in every dialect, and a FastMCP 3 reference server whose answers its Nuclear
   twin gives too (spec 026).

## Options considered

1. **The plugin `mcp` of the backend, one kind with annotations** (chosen).
2. Several kinds (`mcpTool`, `mcpResource`, `mcpPrompt`, `mcpMiddleware`) joined by injection: further from
   FastMCP's shape, more files for a small server.
3. Sharing the kind `tools` of the plugin `ai`: refused by the user; it would tie MCP to LangChain's dependencies.
4. A kind package `kinds/mcp/` outside the contract: its commands (`nuclear kind new`, `nuclear add` of a package)
   are not finished, and an MCP server is common enough to be the platform's.
5. A fourth platform `mcp`: a new contract, layout and generators that would repeat the backend's.

## Consequences

- Positive: a server is one short file; FastMCP's users and documentation read straight into Nuclear; the backend's
  injection, guards and tests serve it; the same Nuclear will build a TypeScript server when `nestjs` brings the plugin.
- Negative: the compiler gains `[decorators.kinds]`; the runtimes write what an SDK lacks (some of FastMCP's
  functions have no TypeScript counterpart); the port of 3 026 tests is large and goes in phases.

## References

- [Spec 026](../../../../../docs/04-specs/026-mcp-servers/requirements.md): the requirements, the design and the
  inventory of FastMCP 2's tests.
- ADR-synapsis-0004 (kinds and plugins are libraries), ADR-synapsis-0007 (guards), ADR-synapsis-0012 (one JSON for
  every dialect).
