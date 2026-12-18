---
status: draft
priority: high
owner: Julian Molina
updated: 2026-12-17
related: [design.md, fastmcp-tests.md, tasks.md, ../../../nuclear-synapsis-framework/platforms/backend/docs/03-adr/0006-mcp-servers-are-a-plugin.md]
---
# Spec 026: MCP servers in Synapsis — Requirements

**Priority: high** (the user, 2026-12-17). A person or an agent writes an MCP server in Nuclear as fast as with
FastMCP 2 (Python): one declaration, a method per tool, resource or prompt, and the same behaviour FastMCP gives,
for every dialect of the backend platform. It comes the way LangChain and LangGraph came: kinds of the backend
behind a plugin, never a change of the parser (root rule 2).

**The reference is FastMCP 2.14.7** (PyPI, Apache-2.0): its decorators are the model of the annotations, its tests
and examples are ported to Nuclear and must pass ([fastmcp-tests.md](fastmcp-tests.md)), and a reference server
written with it gives the same answers as its twin in Nuclear. Since 2026-12-17 the runtime and the reference server
are FastMCP 3 (3.4.16), chosen by the user for the advisories of FastMCP 2; the tests are still 2.14.7's.

## Decisions of the user (2026-12-17)

| Question | Decision |
|---|---|
| Where it lives | The plugin `mcp` of the backend platform (`plugins(mcp = true)`), in `fastapi` first (`nestjs` postponed by the user, 2026-12-17) |
| How it is written | One kind, `mcp`; what each method is comes from an annotation valid only inside it: `@tool`, `@resource`, `@prompt`, `@middleware` |
| AI kinds | Never shared nor confused with the plugin `ai` (`tools`, `agent`, `state`, `graph`) |
| The proof | FastMCP 2's tests and examples ported to Nuclear and green; a FastMCP 2 reference server with the same outputs |

## 1. The server

1. WHEN a project enables `plugins(mcp = true)` THE SYSTEM SHALL accept the kind `mcp`; without the plugin the kind
   is N0304 with the line to add.
2. THE SYSTEM SHALL build an `mcp` declaration into one MCP server named after the declaration (kebab-case) or its
   field `name`, with the fields `instructions`, `version`, `websiteUrl`, `icons`, `includeTags`, `excludeTags`,
   `maskErrorDetails`, `strictInputValidation` and `onDuplicate` as FastMCP's constructor.
3. THE SYSTEM SHALL give the `mcp` its dependencies by the platform's injection (appcomponents, repositories,
   services, connections), as every kind of the backend.
4. WHEN an `mcp` names another `mcp` as a constructor parameter with `@mount("prefix")` or `@import("prefix")`
   THE SYSTEM SHALL serve the other server's tools, resources and prompts under that prefix, live or copied, as
   FastMCP's `mount` and `import_server`.

## 2. Tools, resources, prompts

5. WHEN a method of an `mcp` has `@tool` THE SYSTEM SHALL serve it as a tool: its doc comment is the description,
   its parameters the input schema (types, defaults, `@required` and the rule decorators), its return the output
   (a `model` gives an output schema and structured content; `string` text; `Image`, `Audio`, `File`, `ToolResult`
   their content).
6. THE SYSTEM SHALL accept on `@tool` the arguments of FastMCP's `tool` in camelCase: the name (positional or
   `name`), `title`, `description`, `icons`, `tags`, `outputSchema`, `annotations`, `excludeArgs`, `meta`,
   `enabled`, `task`.
7. WHEN a method has `@resource("uri")` THE SYSTEM SHALL serve a resource, or a resource template when the URI has
   parameters (`{id}`, `{path*}`), each a parameter of the method; `@resource` takes `name`, `title`,
   `description`, `icons`, `mimeType`, `tags`, `enabled`, `annotations`, `meta`, `task`.
8. WHEN a method has `@prompt` THE SYSTEM SHALL serve a prompt returning a `string` (one user message) or
   `Messages`; `@prompt` takes `name`, `title`, `description`, `icons`, `tags`, `enabled`, `meta`, `task`.
9. A method of an `mcp` without an annotation SHALL be a helper, never served.
10. WHEN `@tool`, `@resource`, `@prompt`, `@middleware`, `@mount` or `@import` is written outside an `mcp` THE
    SYSTEM SHALL refuse it with a diagnostic that names the kind where it belongs (a generic capability:
    [design.md](design.md) §4).

## 3. Context, middleware, tasks

11. WHEN a method has a parameter of type `McpContext` THE SYSTEM SHALL inject it and leave it out of the schema;
    it gives logging (`debug`, `info`, `warning`, `error`), progress, reading a resource, listing and getting
    prompts, sampling, elicitation, the client's roots, the request and session ids, per-request state and the
    list-changed notifications.
12. WHEN a method has `@middleware` and the name of a FastMCP hook in camelCase (`onMessage`, `onRequest`,
    `onNotification`, `onInitialize`, `onCallTool`, `onReadResource`, `onGetPrompt`, `onListTools`,
    `onListResources`, `onListResourceTemplates`, `onListPrompts`) THE SYSTEM SHALL run it around that operation
    with `(ctx, next)`, in the order the methods are written.
13. THE SYSTEM SHALL give FastMCP's middleware as runtime names an `mcp` receives as dependencies: `McpLogging`,
    `McpTiming`, `McpRateLimit`, `McpErrors`, `McpCache`, `McpToolInjection`.
14. WHEN an annotation has `task = true` THE SYSTEM SHALL run it as an MCP background task (status, result, TTL,
    notifications), as FastMCP does.

## 4. Transports, auth, other servers

15. THE SYSTEM SHALL serve an `mcp` over stdio, streamable HTTP or SSE, chosen by the connection `McpServer` of the
    project config; over HTTP it is mounted in the backend app beside the controllers; over stdio nothing but
    the protocol is written to stdout.
16. THE SYSTEM SHALL protect the HTTP transport with the backend's guards (ADR-synapsis-0007) and the connection
    `McpAuth` (JWT verifier, static tokens, introspection, OAuth proxy, OIDC proxy, remote provider).
17. THE SYSTEM SHALL give `McpRemote(url | command)`: a client of another MCP server, servable as a proxy by an
    `mcp` and callable by a use case.
18. WHEN an `mcp` mounts a `controller` THE SYSTEM SHALL serve its routes as tools (FastMCP's `from_openapi`).

## 5. Tests, parity, the proof

19. THE SYSTEM SHALL give the kind `tests` an in-memory client of an `mcp` (`mcpClient<Server>()`): list and call
    tools, read resources, get prompts, with the context's handlers (sampling, elicitation, logs, progress, roots).
20. THE SYSTEM SHALL give one output in every dialect: tool names, schemas, contents, errors and notifications
    equal byte for byte after normalization (ADR-synapsis-0012, root rule 16).
21. THE SYSTEM SHALL keep a reference server written with FastMCP 2.14.7 that uses every function the inventory
    names, and a check that calls it and its Nuclear twin (every dialect that brings the plugin) with one MCP client and compares the
    answers.
22. THE SYSTEM SHALL port every test file and example of FastMCP 2.14.7 that [fastmcp-tests.md](fastmcp-tests.md)
    marks `port` or `adapt` to Nuclear, run in every dialect that brings the plugin; a file marked `n/a` says why. FastMCP's license
    notice goes with them.

## 6. Tools of the platform, documents, deploy

23. `nuclear make` SHALL write an `mcp` at its place in the layout; `nuclear gen mcp` and its MCP tool come with the
    generators (rule 9 of the MCP server).
24. THE SYSTEM SHALL document every word in each dialect's `docs.toml`, every new diagnostic in
    `nuclearlang/docs/07-reference/diagnostics.md`, the kind in the backend's reference, a guide, the website and
    the MCP server's manual, and deploy it (root rule 15).
