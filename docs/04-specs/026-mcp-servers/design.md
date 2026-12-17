---
status: draft
owner: Julian Molina
updated: 2026-12-17
related: [requirements.md, fastmcp-tests.md, tasks.md, ../../../nuclear-synapsis-framework/docs/03-adr/0004-kinds-and-plugins-are-libraries.md]
---
# Spec 026: MCP servers in Synapsis — Design

## 1. How it is written

```nuclear
// components/tasks/mcp/tasks_server.nuc                 config.nuc: plugins(mcp = true)
mcp TasksServer(tasks: TasksAppComponent, @mount("admin") admin: AdminServer, timing: McpTiming)
  instructions: string = "Manage tasks."
  version: string = "1.0.0"

  // Creates a task.
  @tool(tags = ["write"], annotations = { "destructiveHint": false })
  add(title: string, ctx: McpContext) Task
    ~ctx.info("adding ${title}")
    ~tasks.create(NewTask(title = title))

  // One task as JSON.
  @resource("tasks://{id}", mimeType = "application/json")
  task(id: int) Task
    ~tasks.get(id)

  // Plans a goal.
  @prompt
  plan(goal: string) string
    "Split into tasks: ${goal}"

  @middleware
  onCallTool(ctx: McpContext, next: McpNext) any
    ~next(ctx)

  helper(x: int) int
    x * 2
```

- The doc comment is the description (FastMCP's docstring); a method without an annotation is a helper.
- A tool's input schema comes from its parameters, the output schema from its return (a `model` gives
  structured content). `McpContext` and `McpNext` never appear in a schema.
- Layout: `mcp = "components/{component}/mcp/{file}.nuc"`. A large server is several `mcp` joined with `@mount`.
- Served by the connection `McpServer(transport = "stdio" | "http" | "sse", path = "mcp")` of the project config.

## 2. FastMCP 2 → Nuclear, one to one

| FastMCP 2.14.7 | Nuclear |
|---|---|
| `FastMCP(name, instructions, version, website_url, icons, include_tags, exclude_tags, mask_error_details, strict_input_validation, on_duplicate_*)` | fields of the `mcp` in camelCase; the name defaults to the declaration's in kebab-case |
| `FastMCP(auth=, middleware=, lifespan=, tools=)` | `McpAuth` connection; `@middleware` methods and middleware dependencies; the platform's injection; `@tool` methods |
| `@mcp.tool(name, title, description, icons, tags, output_schema, annotations, exclude_args, meta, enabled, task)` | `@tool(...)`, same arguments in camelCase; bare `@tool` and `@tool("name")` too |
| `@mcp.resource(uri, name, title, description, icons, mime_type, tags, enabled, annotations, meta, task)` | `@resource("uri", ...)`; a URI parameter is a method parameter |
| `@mcp.prompt(name, title, description, icons, tags, enabled, meta, task)` | `@prompt(...)`, returns `string` or `Messages` |
| `Context`: `debug/info/warning/error/log`, `report_progress`, `read_resource`, `list_resources`, `list_prompts`, `get_prompt`, `sample`, `sample_step`, `elicit`, `list_roots`, `client_id`, `request_id`, `session_id`, `get_state/set_state`, `send_*_list_changed` | `McpContext` with the same methods in camelCase |
| `Middleware.on_*` (11 hooks) | `@middleware` on a method named after the hook in camelCase |
| `LoggingMiddleware`, `TimingMiddleware`, `RateLimitingMiddleware`, `ErrorHandlingMiddleware`, `ResponseCachingMiddleware`, `ToolInjectionMiddleware` | `McpLogging`, `McpTiming`, `McpRateLimit`, `McpErrors`, `McpCache`, `McpToolInjection` |
| `Image`, `Audio`, `File`, `ToolResult`, prompt `Message` | runtime types of the same names |
| `mount(server, prefix)`, `import_server(server, prefix)` | `@mount("prefix")`, `@import("prefix")` on a constructor parameter |
| `FastMCP.as_proxy`, `Client(...)` | `McpRemote(url | command)`: proxied by an `mcp`, called by a use case |
| `from_openapi`, `from_fastapi` | `@mount("prefix")` of a `controller`: its routes as tools |
| `@mcp.custom_route`, `http_app` | the backend's `controller`s and app |
| `Depends(...)`, `CurrentContext` | the platform's injection |
| `task=True`, Docket workers, task TTL | `task = true`: a background task of the MCP protocol |
| `enable()`/`disable()`, `add_tool_transformation`, `Tool.from_tool` | `~ctx.enable/disable`; transformations decided while porting `test_tool_transform` |
| `fastmcp run/dev/inspect/install`, `fastmcp.json` | `nuclear run`, `nuclear gen inspect`; `install` per client on the CLI's roadmap; `config.nuc` and the config |
| `Settings` (`FASTMCP_*`) | environments (`env("NAME")`, spec 021) |

## 3. The runtime of each dialect

| Dialect | Runtime | Library |
|---|---|---|
| `fastapi` | `synapsis.mcp` (`synapsis-py`) | the official `mcp` Python SDK (low-level server), the HTTP transport mounted in the FastAPI app |
| `nestjs` | `synapsis-nest/mcp` | `@modelcontextprotocol/sdk` (`McpServer`), mounted on the Nest app |

FastMCP itself is not a dependency of a generated project: it is the reference the runtime is measured against
(§6). The runtimes write one JSON of Nuclear's (ADR-synapsis-0012): the same tool names, schemas (key order, the
`$defs`), contents, error texts and notifications in both dialects.

The templates never write the annotations as decorators of the target. The kind's method template reads
`decor.tool`, `decor.resource`, `decor.prompt` and `decor.middleware` and writes the runtime's registration
under prefixed names (`mcp_tool` in Python, `McpTool` in TypeScript), so a project with `ai` and `mcp` has no two
`tool` (the `nestjs` plugin `ai` already gives a name `tool`).

## 4. Viability (read in the code, 2026-12-17)

What exists and is enough:

1. **Consumed decorators.** `[decorators] consumed` of `fastapi/dialect.toml` and `nestjs/dialect.toml`: read by the
   templates, never written to the target. The new annotations join them and the `decorators` of the backend's
   `platform.toml`.
2. **Arguments already in the target's syntax.** `decor_value` (`nuclear-transpile/src/emit.rs`) gives a template
   each argument as target code with its parts: `{{decor.tool.arg}}`, `{{decor.tool.title}}`,
   `{{#decor.tool.tags.items}}`, `{{decor.tool.annotations.destructiveHint}}` (`true` is `True` in Python). FastMCP's
   maps and lists arrive without anything new.
3. **A method template with its decorators.** `[kinds.<kind>.syntax] method`, as `tests_method.tpl` reads
   `decor.test`; the `methods` list carries each `decor` (`nuclearlang/docs/07-reference/dialects.md` §5.4).
4. **Decorators of constructor parameters.** `params_list` carries `decor`: `@mount` and `@import` are readable.
5. **The plugin gates the kind.** `[project.plugins.mcp] kinds = ["mcp"]`: N0304 without it.

What is missing, a **generic** capability (ADR-synapsis-0004 §7: asked for every kind, never for one):

- A consumed decorator is not tied to a kind today (only `[decorators.refusals]`, `nuclear-dialect/src/model.rs`):
  a `@tool` written on a `usecase` would be ignored in silence.
- **`[decorators.kinds]`** in a platform's contract: the kinds where a decorator may be written (`tool = ["mcp"]`).
  Elsewhere it is **N0314**, naming those kinds. Checked by the loader for every dialect and documented in
  `diagnostics.md`. It also lets the existing `@start`, `@next` and `@state` be tied to `graph` later.

No collision with the plugin `ai`: the kind `mcp` is new, the six annotations are free in the backend's contract,
the runtime names are prefixed, and the mobile platform's `tools` is another platform.

## 5. Risks

1. **stdout over stdio.** A generated server over stdio writes nothing but the protocol to stdout; the app's logs
   and telemetry go to stderr. A test holds it.
2. **Tool names.** FastMCP names a tool after its function (`add_task`); Nuclear's method is `addTask`. The name on
   the wire is the method's name as written (`addTask`) in both dialects, unless `@tool("name")`. The ported tests
   write their names explicitly where FastMCP's snake case matters.
3. **TypeScript gaps.** Some FastMCP functions (OAuth providers, Docket tasks, SSE) may lack a part in
   `@modelcontextprotocol/sdk`; the runtime writes it, never a dialect-only behaviour. Each is a row of
   [fastmcp-tests.md](fastmcp-tests.md).
4. **Size.** 169 test files with 3 031 tests: the port is in phases ([tasks.md](tasks.md)), the core first.
5. **Python-only behaviour.** Some tests check Python's types (pydantic, `from __future__`, `TypeAdapter`); they are
   `n/a` with the reason, never dropped in silence.

## 6. The proof

- `nuclear-synapsis-framework/platforms/backend/checks/mcp-parity/`: `reference/server.py`, a FastMCP 2.14.7 server
  that uses every function of §2 (a test oracle, not a product: root rule 13 is about products), and its twin in
  Nuclear, built with `fastapi` and `nestjs`. One MCP client calls the three the same way (initialize, the lists,
  each tool, resource and prompt, the errors, the middleware, the context's notifications) and compares the JSON
  after normalizing ids and times.
- `checks/mcp-conformance/`: a backend project with `plugins(mcp = true)`; each ported test file is
  `test/<area>_<file>.nuc` (`tests/server/test_mount.py` → `test/server_mount.nuc`), with FastMCP's `NOTICE`.
  It runs with `nuclear test` in both dialects.
- `examples/examples-backend/mcp/<name>/`: each example of FastMCP 2, with its goldens in `examples/expected/`.
