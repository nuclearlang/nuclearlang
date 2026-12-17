---
status: draft
owner: Julian Molina
updated: 2026-12-17
related: [fastmcp-tests.md, design.md, tasks.md]
---
# Spec 026: FastMCP 2's tests — the client, the command line, the examples

`tests/client`, `cli` and `integration_tests` of fastmcp 2.14.7: 41 files, 533 tests; then its 95 example files.
How a row is read: [fastmcp-tests.md](fastmcp-tests.md).

## 1. Tests

| FastMCP file | Tests | What it checks | State | Nuclear (or why not) | Phase |
|---|---|---|---|---|---|
| `cli/test_cli.py` | 35 | the commands and their options | `adapt` | `nuclear` commands | P7 |
| `cli/test_config.py` | 20 | `fastmcp.json` | `adapt` | `config.nuc` and the config | P7 |
| `cli/test_cursor.py` | 22 | install into Cursor (deeplink) | `adapt` | an install command per client (CLI roadmap) | P7 |
| `cli/test_install.py` | 20 | install into Claude Desktop, Claude Code, Gemini... | `adapt` | an install command per client (CLI roadmap) | P7 |
| `cli/test_mcp_server_config_integration.py` | 17 | `fastmcp.json` end to end | `adapt` | `config.nuc` and the config | P7 |
| `cli/test_mcp_server_config_schema.py` | 6 | the JSON schema of `fastmcp.json` | `n/a` | Nuclear's config is Nuclear, checked by the compiler | — |
| `cli/test_project_prepare.py` | 14 | preparing a `uv` project | `n/a` | `nuclear install` prepares a project | — |
| `cli/test_run.py` | 26 | `fastmcp run` | `adapt` | `nuclear run` | P7 |
| `cli/test_run_config.py` | 11 | run from a config file | `adapt` | `nuclear run` and `config.nuc` | P7 |
| `cli/test_server_args.py` | 4 | arguments passed to the server | `adapt` | `nuclear run -- args` | P7 |
| `cli/test_shared.py` | 4 | helpers of FastMCP's CLI | `n/a` | internal | — |
| `cli/test_tasks.py` | 5 | the CLI of the task workers | `adapt` | `nuclear run` with tasks | P7 |
| `cli/test_with_argv.py` | 6 | argv handling of FastMCP's CLI | `n/a` | internal | — |
| `client/auth/test_oauth_client.py` | 13 | the client's OAuth flow | `port` | `McpRemote` with OAuth | P6 |
| `client/sampling/handlers/test_anthropic_handler.py` | 12 | a sampling handler over Anthropic | `adapt` | a sampling fallback over a chat connection | P6 |
| `client/sampling/handlers/test_openai_handler.py` | 4 | a sampling handler over OpenAI | `adapt` | a sampling fallback over a chat connection | P6 |
| `client/tasks/test_client_prompt_tasks.py` | 5 | client side of tasks: client prompt tasks | `port` | the test client with `task = true` | P6 |
| `client/tasks/test_client_resource_tasks.py` | 6 | client side of tasks: client resource tasks | `port` | the test client with `task = true` | P6 |
| `client/tasks/test_client_task_notifications.py` | 8 | client side of tasks: client task notifications | `port` | the test client with `task = true` | P6 |
| `client/tasks/test_client_task_protocol.py` | 3 | client side of tasks: client task protocol | `port` | the test client with `task = true` | P6 |
| `client/tasks/test_client_tool_tasks.py` | 5 | client side of tasks: client tool tasks | `port` | the test client with `task = true` | P6 |
| `client/tasks/test_prompt_task_mcp_message.py` | 2 | client side of tasks: prompt task mcp message | `port` | the test client with `task = true` | P6 |
| `client/tasks/test_task_context_validation.py` | 12 | client side of tasks: task context validation | `port` | the test client with `task = true` | P6 |
| `client/tasks/test_task_result_caching.py` | 13 | client side of tasks: task result caching | `port` | the test client with `task = true` | P6 |
| `client/test_client.py` | 78 | the client: connect, list, call, read, get, errors, timeouts | `port` | `mcpClient<Server>()` and `McpRemote` | P2 |
| `client/test_elicitation.py` | 47 | elicitation: schemas, accept, decline, cancel | `port` | `ctx.ask` and the test client's handler | P2 |
| `client/test_logs.py` | 7 | log messages received | `port` | the test client's handler | P2 |
| `client/test_notifications.py` | 10 | list-changed and other notifications | `port` | the test client | P2 |
| `client/test_oauth_callback_xss.py` | 13 | the OAuth callback page escapes what it shows | `port` | `McpRemote` with OAuth | P6 |
| `client/test_openapi.py` | 13 | a client of a server built from OpenAPI | `adapt` | a mounted `controller` | P6 |
| `client/test_progress.py` | 3 | progress received | `port` | the test client's handler | P2 |
| `client/test_roots.py` | 3 | the client's roots | `port` | `ctx.roots` | P2 |
| `client/test_sampling.py` | 29 | sampling requests and results | `port` | `ctx.sample` | P2 |
| `client/test_sse.py` | 8 | the SSE transport | `port` | `McpServer(transport = "sse")` | P2 |
| `client/test_stdio.py` | 21 | the stdio transport: start, stop, env, errors | `port` | `McpServer(transport = "stdio")`, `McpRemote(command)` | P2 |
| `client/test_streamable_http.py` | 10 | the streamable HTTP transport | `port` | `McpServer(transport = "http")` | P2 |
| `client/transports/test_transports.py` | 2 | choosing a transport from a target | `port` | `McpRemote(url | command)` | P6 |
| `client/transports/test_uv_transport.py` | 2 | starting a server with `uv` | `n/a` | Python's `uv`; `McpRemote(command)` covers it | — |
| `integration_tests/auth/test_github_provider_integration.py` | 6 | the GitHub provider end to end (needs a token) | `port` | `McpAuth` (skipped without a token) | P6 |
| `integration_tests/test_github_mcp_remote.py` | 7 | GitHub's remote MCP server (needs a token) | `port` | `McpRemote` (skipped without a token, as FastMCP's) | P6 |
| `integration_tests/test_timeout_fix.py` | 1 | a slow tool does not hang the client | `port` | the test client | P2 |

## 2. Examples

Each becomes `nuclear-synapsis-framework/platforms/backend/examples/examples-backend/mcp/<name>/`, built by both
dialects with its goldens; a client script of an example becomes a `tests` file of it.

| FastMCP example | What it shows | State | Nuclear (or why not) | Phase |
|---|---|---|---|---|
| `echo.py`, `simple_echo.py` | a tool, a resource, a template and a prompt that echo | `port` | `mcp/echo` | P5 |
| `tool_result_echo.py` | `ToolResult` with content, structured content and meta | `port` | `mcp/tool_result_echo` | P5 |
| `complex_inputs.py` | model and list arguments | `port` | `mcp/complex_inputs` | P5 |
| `config_server.py` | a server that takes command line arguments | `adapt` | `mcp/config_server`: `env(...)` and `nuclear run -- args` | P5 |
| `serializer.py` | a custom serializer of tool results (YAML) | `adapt` | `mcp/serializer`: the method writes the text it returns | P5 |
| `mount_example.py` + `.fastmcp.json` | two servers mounted with prefixes | `port` | `mcp/mount_example`: `@mount` | P5 |
| `in_memory_proxy_example.py` | an in-memory proxy | `port` | `mcp/in_memory_proxy`: `McpRemote` | P6 |
| `get_file.py` | a tool that downloads a file and returns it | `port` | `mcp/get_file`: `Http` + `File` | P5 |
| `text_me.py` | a tool that sends an SMS over an HTTP API | `port` | `mcp/text_me`: `Http`, the key in `env` | P5 |
| `desktop.py`, `screenshot.py` + `.fastmcp.json` | the desktop's files and a screenshot as `Image` | `adapt` | `mcp/desktop`, `mcp/screenshot`: the `Image` of a file (no desktop library in a backend) | P5 |
| `memory.py` + `.fastmcp.json` | a memory with embeddings in PostgreSQL | `adapt` | `mcp/memory`: plugins `postgres`, `ai`, `mcp` together (the proof that they do not collide) | P5 |
| `tags_example.py` | tags of routes turned into tools | `adapt` | `mcp/tags_example`: a mounted `controller` with `tags` | P6 |
| `atproto_mcp/` | a Bluesky client: tools and resources over an HTTP API | `port` | `mcp/atproto`: an HTTP repository | P5 |
| `smart_home/` | a hub that mounts a lights server (Philips Hue) | `adapt` | `mcp/smart_home`: a fake bridge stands for the lights | P5 |
| `sampling/` (`text`, `structured_output`, `tool_use`, `server_fallback`) | sampling from a tool, structured, with tools, a fallback | `port` | `mcp/sampling` | P5 |
| `tasks/` (+ `docker-compose.yml`) | background tasks with progress and a worker | `port` | `mcp/tasks`: `task = true` | P6 |
| `testing_demo/` | testing a server with pytest | `port` | `mcp/testing_demo`: the kind `tests` with `mcpClient` | P5 |
| `fastmcp_config/`, `fastmcp_config_demo/` | `fastmcp.json`, its environment interpolation | `adapt` | `config.nuc` and `env(...)` (spec 021) | P7 |
| `auth/` (`authkit_dcr`, `aws_oauth`, `azure_oauth`, `discord_oauth`, `github_oauth`, `google_oauth`, `mounted`, `scalekit_oauth`, `workos_oauth`) | a server behind each OAuth provider, and one mounted | `port` | `mcp/auth_<provider>`: `McpAuth`, checked against a local fake | P6 |
