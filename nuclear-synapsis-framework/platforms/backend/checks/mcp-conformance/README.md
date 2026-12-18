# The MCP conformance check (spec 026, T2.3)

FastMCP 2.14.7's tests, written again in Nuclear: each FastMCP test file `tests/<area>/test_<file>.py` is
`test/<area>_<file>_test.nuc`, its servers in `components/<area>/mcp/`. A test keeps the original's name, the same
input and the same expected answer, as an MCP client sees them (`mcpClient`). They run on FastMCP 3 (3.4.16) since
2026-12-17: where FastMCP 3 answers otherwise on its own terms (its error texts, its schemas, its `fastmcp` meta, a
map's JSON, a mounted resource's name), the test expects FastMCP 3's answer; what the kind promises stays. FastMCP is Apache-2.0
(`FASTMCP-LICENSE`): the tests are ported, the code is Nuclear's.

- Every test uses Nuclear's equivalent ([the rule of ports](../../../../../docs/05-standards/coding.md)): where
  Nuclear has the form but it does not work, it is fixed; where it lacks it, the user is asked.
- Not ported (in each file's head, with its reason): a test that only checks a form of Python Nuclear cannot write by
  design (a callable object, `*args`, `**kwargs`, a `classmethod`); a test with a goal beyond the form is ported by
  its goal.
- `gap`: a behaviour of FastMCP the kind does not have (tasks, transformations, `enable`/`disable`, content blocks,
  variadics, settings such as `includeFastmcpMeta`); left out by the user (2026-12-17): only what the kind implements
  is ported, the rest is written when it is built.
- A difference with FastMCP is fixed in the runtime, never in the expected answer.

`sh check.sh` builds the project with `fastapi` and runs it; `checks/fastapi-check/check.sh` runs it too.

## Progress (the `P2` rows of the inventory: 50 files, 1 293 tests)

| FastMCP file | Tests | Ported | Not ported (a form of Python, or by design) | gap (postponed) |
|---|---|---|---|---|
| `prompts/test_prompt.py` | 22 | 17 | 2 | 3 (an embedded resource in a message) |
| `prompts/test_prompt_manager.py` | 27 | 20 | 7 | 0 |
| `resources/test_function_resources.py` | 8 | 7 | 1 | 0 |
| `resources/test_resources.py` | 6 | 4 | 2 | 0 |
| `resources/test_resource_template_meta.py` | 1 | 1 | 0 | 0 |
| `resources/test_resource_manager.py` | 31 | 24 | 7 | 0 |
| `resources/test_resource_template.py` | 47 | 40 | 7 | 0 |
| `server/test_tool_annotations.py` | 10 | 8 | 0 | 2 (`task`) |
| `deprecated/test_exclude_args.py` | 5 | 4 | 1 | 0 |
| `tools/test_tool.py` | 94 | 69 | 18 | 7 (`execution`, an MCP content block answered as it is) |
| `tools/test_tool_manager.py` | 60 | 39 | 16 | 5 (`enable`/`disable`, transformations) |
| `server/test_input_validation.py` | 17 | 16 | 0 | 0 (1 to decide with the user: a model's field converted without strict validation) |
| `server/test_server.py` | 93 | 54 | 38 | 1 |
| `server/test_server_interactions.py` | 166 | 110 | 22 | 34 (24 `enable`/`disable`, 6 `includeFastmcpMeta`, 3 content blocks, 1 `**kwargs`) |
| `server/test_mount.py` | 59 | 32 | 4 | 23 (proxies, a server's own routes, `tool_names`, a transformation) |
| `server/test_context.py` | 10 | 2 | 8 (FastMCP's functions and contexts made by hand with mocks) | 0 |
| `server/test_dependencies.py` | 34 | 20 | 14 (the forms of `Depends`: async factories, context managers, a cache per request) | 0 |
| `server/test_icons.py` | 18 | 0 | 0 | 18 (icons) |
| `server/test_import_server.py` | 26 | 0 | 0 | 26 (`import_server`, a copy of a server: Nuclear mounts) |
| `server/test_server_lifespan.py` | 2 | 0 | 0 | 2 (a server's lifespan) |
| `server/test_app_state.py`, `test_log_level.py`, `test_logging.py`, `test_streamable_http_no_redirect.py`, `test_run_server.py` | 14 | 0 | 14 (FastMCP's own HTTP and stdio apps: their routes, state and log options; Nuclear's app serves `/mcp` with `nuclear run`, checked by `fastapi-check`) | 0 |
| `server/middleware/test_middleware.py` | 29 | 27 | 0 | 2 (a proxy) |
| `server/middleware/test_initialization_middleware.py` | 9 | 7 | 0 | 2 (MCP's error codes) |
| `server/middleware/test_caching.py` | 12 | 5 | 6 (FastMCP's classes; a component added at run time) | 1 (its statistics) |
| `server/middleware/test_rate_limiting.py` | 29 | 2 | 27 (FastMCP's classes 21; a middleware of its own values 6: `mcp(...)` of config.nuc is one per project) | |
| `server/middleware/test_error_handling.py` | 35 | 2 | 27 (FastMCP's classes) | 6 (its options, `RetryMiddleware`, the logs) |
| `server/middleware/test_timing.py` | 15 | 0 | 10 (FastMCP's classes) | 5 (the logs) |
| `server/middleware/test_logging.py` | 25 | 0 | 18 (FastMCP's classes) | 7 (the logs, its options) |
| `server/middleware/test_tool_injection.py` | 16 | 0 | 0 | 16 (tools a middleware adds) |
| `server/http/test_custom_routes.py`, `test_http_middleware.py` | 9 | 0 | 9 (FastMCP's own HTTP app: Nuclear's controllers and `/mcp` are one app, checked by `fastapi-check`) | 0 |
| `server/http/test_http_dependencies.py` | 6 | 0 | 0 | 6 (the HTTP request inside a tool) |
| `client/test_client.py` | 78 | 36 | 42 (37 the Python client's session, transports and authentication; 5 not in the kind: a request's `_meta`, a client's timeout) | 0 |
| `client/test_logs.py` | 7 | 2 | 5 (FastMCP's default handler writing to Python's `logging`) | 0 |
| `client/test_progress.py` | 3 | 1 | 2 (not in the kind: a handler given to one call) | 0 |
| `client/test_roots.py` | 3 | 3 | 0 | 0 |
| `client/test_sampling.py` | 23 | 2 | 21 (not in the kind: an assistant's or an image's message, the server's own handler, the tools of sampling, a result's type, `sample_step`) | 0 |
| `client/test_elicitation.py` | 46 | 16 | 30 (a scalar type or a `Literal` as the answer's type, FastMCP's schema helpers called by hand, Python's classes of an answer) | 0 |
| `client/test_notifications.py` | 10 | 0 | 0 | 10 (`enable`/`disable`) |
| `client/test_sse.py`, `test_stdio.py`, `test_streamable_http.py` | 36 | 0 | 36 (not in the kind: a client of another server over a transport, `McpRemote`) | 0 |
| `integration_tests/test_timeout_fix.py` | 1 | 0 | 1 (not in the kind: a client over HTTP) | 0 |
| `contrib/test_mcp_mixin.py` | 10 | 7 | 3 (the mixin's constructor and its own prefixes: Nuclear's is `@mount`'s) | 0 |
| `utilities/test_json_schema.py` | 39 | 13 | 26 (FastMCP's helpers on schemas written by hand) | 0 |
| `utilities/test_types.py` | 63 | 14 | 49 (FastMCP's helpers of Python types; a value made from a path of the disk) | 0 |
| **50 of 50 files** | **1 254** | **604** | **473** | **176** |

A test's count is FastMCP's tests of the file (a helper named `test_...` inside a test is not one); a ported test
covers several originals where Nuclear has one form for them (its `@test` names them).

Found while porting, fixed in the runtime: `onDuplicate` (the design's field, the runtime had `"error"` fixed); the
answers of the test client read with Nuclear's names (`mimeType`, not `mime_type`); a resource's or a prompt's `Err`
is FastMCP's `ResourceError` / `PromptError` (it was a tool's); a URI template's query (`{?format,limit}`) linked to
the method's parameters in any case, and checked by the compiler (N0315 read only `{name}` segments). Added for
`client/`, the user's decision: the test client's handlers (`onLog`, `onProgress`, `onSampling`, `onElicitation`,
`roots`). Reported to the language (`nuclearlang/docs/01-product/roadmap.md`): `bool` accepted as a type in silence. Fixed
in the language: a type used as a value (`responseType = string`) is N0106, and an enum and a member of an `any`
print the same text in every dialect.
