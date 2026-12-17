---
status: draft
owner: Julian Molina
updated: 2026-12-17
related: [fastmcp-tests.md, design.md, tasks.md]
---
# Spec 026: FastMCP 2's tests — the server

`tests/server/` of fastmcp 2.14.7: 89 files, 1 441 tests. How a row is read: [fastmcp-tests.md](fastmcp-tests.md).

| FastMCP file | Tests | What it checks | State | Nuclear (or why not) | Phase |
|---|---|---|---|---|---|
| `server/auth/providers/test_auth0.py` | 11 | the OAuth provider auth0 | `port` | an `McpAuth` provider, against a local fake | P6 |
| `server/auth/providers/test_aws.py` | 10 | the OAuth provider aws | `port` | an `McpAuth` provider, against a local fake | P6 |
| `server/auth/providers/test_azure.py` | 38 | the OAuth provider azure | `port` | an `McpAuth` provider, against a local fake | P6 |
| `server/auth/providers/test_descope.py` | 14 | the OAuth provider descope | `port` | an `McpAuth` provider, against a local fake | P6 |
| `server/auth/providers/test_discord.py` | 7 | the OAuth provider discord | `port` | an `McpAuth` provider, against a local fake | P6 |
| `server/auth/providers/test_github.py` | 12 | the OAuth provider github | `port` | an `McpAuth` provider, against a local fake | P6 |
| `server/auth/providers/test_google.py` | 10 | the OAuth provider google | `port` | an `McpAuth` provider, against a local fake | P6 |
| `server/auth/providers/test_introspection.py` | 28 | the OAuth provider introspection | `port` | an `McpAuth` provider, against a local fake | P6 |
| `server/auth/providers/test_scalekit.py` | 13 | the OAuth provider scalekit | `port` | an `McpAuth` provider, against a local fake | P6 |
| `server/auth/providers/test_supabase.py` | 13 | the OAuth provider supabase | `port` | an `McpAuth` provider, against a local fake | P6 |
| `server/auth/providers/test_workos.py` | 9 | the OAuth provider workos | `port` | an `McpAuth` provider, against a local fake | P6 |
| `server/auth/test_auth_provider.py` | 3 | auth: auth provider | `port` | `McpAuth` | P6 |
| `server/auth/test_debug_verifier.py` | 12 | auth: debug verifier | `port` | `McpAuth` | P6 |
| `server/auth/test_enhanced_error_responses.py` | 12 | auth: enhanced error responses | `port` | `McpAuth` | P6 |
| `server/auth/test_jwt_issuer.py` | 12 | the JWT issuer and token encryption | `port` | `McpAuth` (OAuth proxy tokens) | P6 |
| `server/auth/test_jwt_provider.py` | 54 | auth: jwt provider | `port` | `McpAuth` | P6 |
| `server/auth/test_oauth_consent_flow.py` | 20 | auth: oauth consent flow | `port` | `McpAuth` | P6 |
| `server/auth/test_oauth_mounting.py` | 9 | auth: oauth mounting | `port` | `McpAuth` | P6 |
| `server/auth/test_oauth_proxy.py` | 40 | auth: oauth proxy | `port` | `McpAuth` | P6 |
| `server/auth/test_oauth_proxy_redirect_validation.py` | 9 | auth: oauth proxy redirect validation | `port` | `McpAuth` | P6 |
| `server/auth/test_oauth_proxy_storage.py` | 6 | auth: oauth proxy storage | `port` | `McpAuth` | P6 |
| `server/auth/test_oidc_proxy.py` | 33 | auth: oidc proxy | `port` | `McpAuth` | P6 |
| `server/auth/test_redirect_validation.py` | 13 | auth: redirect validation | `port` | `McpAuth` | P6 |
| `server/auth/test_remote_auth_provider.py` | 18 | auth: remote auth provider | `port` | `McpAuth` | P6 |
| `server/auth/test_static_token_verifier.py` | 5 | auth: static token verifier | `port` | `McpAuth` | P6 |
| `server/http/test_bearer_auth_backend.py` | 7 | the bearer token backend | `port` | `McpAuth` | P6 |
| `server/http/test_custom_routes.py` | 4 | custom routes beside the MCP endpoint | `adapt` | a `controller` in the same app | P2 |
| `server/http/test_http_auth_middleware.py` | 4 | auth middleware on the HTTP app | `port` | guards | P6 |
| `server/http/test_http_dependencies.py` | 6 | the HTTP request and headers inside a tool | `port` | `ctx.request` | P2 |
| `server/http/test_http_middleware.py` | 5 | ASGI middleware of the HTTP app | `adapt` | the backend's own middleware and telemetry | P2 |
| `server/http/test_stale_access_token.py` | 4 | a token read in a later request is the new one | `port` | `McpAuth` | P6 |
| `server/middleware/test_caching.py` | 12 | built-in middleware: response caching | `port` | `McpCache`, `McpErrors`, `McpLogging`, `McpRateLimit`, `McpTiming`, `McpToolInjection` | P2 |
| `server/middleware/test_error_handling.py` | 35 | built-in middleware: error handling and retries | `port` | `McpCache`, `McpErrors`, `McpLogging`, `McpRateLimit`, `McpTiming`, `McpToolInjection` | P2 |
| `server/middleware/test_initialization_middleware.py` | 12 | the `on_initialize` hook | `port` | `@middleware onInitialize` | P2 |
| `server/middleware/test_logging.py` | 27 | built-in middleware: request logging | `port` | `McpCache`, `McpErrors`, `McpLogging`, `McpRateLimit`, `McpTiming`, `McpToolInjection` | P2 |
| `server/middleware/test_middleware.py` | 35 | every hook, order, chains, a hook's changes | `port` | `@middleware` methods | P2 |
| `server/middleware/test_rate_limiting.py` | 29 | built-in middleware: rate limiting (token bucket, sliding window) | `port` | `McpCache`, `McpErrors`, `McpLogging`, `McpRateLimit`, `McpTiming`, `McpToolInjection` | P2 |
| `server/middleware/test_timing.py` | 17 | built-in middleware: timing | `port` | `McpCache`, `McpErrors`, `McpLogging`, `McpRateLimit`, `McpTiming`, `McpToolInjection` | P2 |
| `server/middleware/test_tool_injection.py` | 16 | built-in middleware: tools injected by middleware | `port` | `McpCache`, `McpErrors`, `McpLogging`, `McpRateLimit`, `McpTiming`, `McpToolInjection` | P2 |
| `server/openapi/test_comprehensive.py` | 12 | a server from an OpenAPI document | `adapt` | `@mount` of a `controller` (routes as tools); the document is the backend's own | P6 |
| `server/openapi/test_deepobject_style.py` | 5 | a server from an OpenAPI document | `adapt` | `@mount` of a `controller` (routes as tools); the document is the backend's own | P6 |
| `server/openapi/test_end_to_end_compatibility.py` | 4 | a server from an OpenAPI document | `adapt` | `@mount` of a `controller` (routes as tools); the document is the backend's own | P6 |
| `server/openapi/test_openapi_features.py` | 4 | a server from an OpenAPI document | `adapt` | `@mount` of a `controller` (routes as tools); the document is the backend's own | P6 |
| `server/openapi/test_openapi_performance.py` | 2 | timings of FastMCP's OpenAPI parser | `n/a` | a benchmark of FastMCP's own code, not a behaviour | — |
| `server/openapi/test_parameter_collisions.py` | 3 | a server from an OpenAPI document | `adapt` | `@mount` of a `controller` (routes as tools); the document is the backend's own | P6 |
| `server/openapi/test_performance_comparison.py` | 3 | timings of FastMCP's OpenAPI parser | `n/a` | a benchmark of FastMCP's own code, not a behaviour | — |
| `server/openapi/test_server.py` | 8 | a server from an OpenAPI document | `adapt` | `@mount` of a `controller` (routes as tools); the document is the backend's own | P6 |
| `server/proxy/test_proxy_client.py` | 16 | a proxy of another server (stateless and stateful) | `port` | `McpRemote` proxied by an `mcp` | P6 |
| `server/proxy/test_proxy_server.py` | 59 | a proxy of another server (stateless and stateful) | `port` | `McpRemote` proxied by an `mcp` | P6 |
| `server/proxy/test_stateful_proxy_client.py` | 4 | a proxy of another server (stateless and stateful) | `port` | `McpRemote` proxied by an `mcp` | P6 |
| `server/sampling/test_sampling_tool.py` | 11 | sampling with tools and a fallback handler | `port` | `ctx.sample` with tools | P5 |
| `server/tasks/test_progress_dependency.py` | 8 | background tasks: progress dependency | `port` | `task = true` | P6 |
| `server/tasks/test_server_tasks_parameter.py` | 10 | background tasks: server tasks parameter | `port` | `task = true` | P6 |
| `server/tasks/test_sync_function_task_disabled.py` | 15 | background tasks: sync function task disabled | `port` | `task = true` | P6 |
| `server/tasks/test_task_capabilities.py` | 4 | background tasks: task capabilities | `port` | `task = true` | P6 |
| `server/tasks/test_task_config_modes.py` | 23 | background tasks: task config modes | `port` | `task = true` | P6 |
| `server/tasks/test_task_dependencies.py` | 9 | background tasks: task dependencies | `port` | `task = true` | P6 |
| `server/tasks/test_task_metadata.py` | 4 | background tasks: task metadata | `port` | `task = true` | P6 |
| `server/tasks/test_task_methods.py` | 10 | background tasks: task methods | `port` | `task = true` | P6 |
| `server/tasks/test_task_mount.py` | 28 | background tasks: task mount | `port` | `task = true` | P6 |
| `server/tasks/test_task_prompts.py` | 4 | background tasks: task prompts | `port` | `task = true` | P6 |
| `server/tasks/test_task_protocol.py` | 3 | background tasks: task protocol | `port` | `task = true` | P6 |
| `server/tasks/test_task_proxy.py` | 10 | background tasks: task proxy | `port` | `task = true` | P6 |
| `server/tasks/test_task_resources.py` | 5 | background tasks: task resources | `port` | `task = true` | P6 |
| `server/tasks/test_task_return_types.py` | 16 | background tasks: task return types | `port` | `task = true` | P6 |
| `server/tasks/test_task_security.py` | 1 | background tasks: task security | `port` | `task = true` | P6 |
| `server/tasks/test_task_status_notifications.py` | 9 | background tasks: task status notifications | `port` | `task = true` | P6 |
| `server/tasks/test_task_tools.py` | 4 | background tasks: task tools | `port` | `task = true` | P6 |
| `server/tasks/test_task_ttl.py` | 3 | background tasks: task ttl | `port` | `task = true` | P6 |
| `server/test_app_state.py` | 4 | the HTTP app keeps the server in its state | `adapt` | the `mcp` mounted in the backend app | P2 |
| `server/test_auth_integration.py` | 30 | auth over HTTP: tokens, scopes, the well-known routes | `port` | `McpAuth` + guards | P6 |
| `server/test_context.py` | 10 | the Context outside and inside a request | `port` | `McpContext` | P2 |
| `server/test_dependencies.py` | 34 | Docket-style `Depends` injection (sync, async, context managers, nested) | `adapt` | the platform's injection: constructor dependencies of the `mcp` | P2 |
| `server/test_event_store.py` | 14 | the event store of streamable HTTP (resumability) | `port` | the runtime's event store | P6 |
| `server/test_file_server.py` | 6 | a server that serves files and folders as resources | `port` | an example `mcp` with `@resource` templates | P5 |
| `server/test_icons.py` | 18 | icons of the server, tools, resources, templates, prompts | `port` | `icons` field and argument | P2 |
| `server/test_import_server.py` | 26 | import_server: copied tools, resources, prompts with prefixes | `port` | `@import("prefix")` | P2 |
| `server/test_input_validation.py` | 17 | argument coercion, model arguments, validation error messages, strict mode | `port` | schemas from parameters, `strictInputValidation` | P2 |
| `server/test_log_level.py` | 4 | the log level the client sets | `port` | `logging/setLevel` | P2 |
| `server/test_logging.py` | 3 | the server's log messages to the client | `port` | `McpContext` logging | P2 |
| `server/test_mount.py` | 60 | mount: prefixes, live updates, nested, proxies mounted | `port` | `@mount("prefix")` | P2 |
| `server/test_run_server.py` | 0 | run over each transport | `adapt` | `nuclear run` with `McpServer(transport)` | P2 |
| `server/test_server.py` | 101 | the server: add/remove/list tools, resources, templates, prompts; names, duplicates, tags | `port` | `mcp` fields and annotations | P2 |
| `server/test_server_docket.py` | 8 | the Docket worker of background tasks | `adapt` | `task = true` in the runtime | P6 |
| `server/test_server_interactions.py` | 167 | calls over a client: tool results, structured output, errors, resources and templates, prompts, contents | `port` | the core of the port | P2 |
| `server/test_server_lifespan.py` | 2 | lifespan start and stop | `adapt` | the app's start and stop of the platform | P2 |
| `server/test_streamable_http_no_redirect.py` | 3 | `/mcp` and `/mcp/` answer without a redirect | `port` | the HTTP transport | P2 |
| `server/test_tool_annotations.py` | 10 | tool annotations on the wire | `port` | `@tool(annotations = ...)` | P2 |
| `server/test_tool_transformation.py` | 3 | transformations added to a server | `port` | decided with `tools/test_tool_transform.py` | P5 |
