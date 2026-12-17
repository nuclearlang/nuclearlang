---
status: draft
owner: Julian Molina
updated: 2026-12-17
related: [fastmcp-tests.md, design.md, tasks.md]
---
# Spec 026: FastMCP 2's tests — tools, resources, prompts and the rest

`tests/tools`, `resources`, `prompts`, `utilities`, `contrib`, `deprecated` and `test_mcp_config.py` of fastmcp 2.14.7:
39 files, 1 052 tests. How a row is read: [fastmcp-tests.md](fastmcp-tests.md).

| FastMCP file | Tests | What it checks | State | Nuclear (or why not) | Phase |
|---|---|---|---|---|---|
| `contrib/test_bulk_tool_caller.py` | 8 | calling several tools in one call | `port` | `McpBulkCaller` (contrib) | P5 |
| `contrib/test_component_manager.py` | 62 | routes that enable and disable components | `adapt` | a `controller` calling `~ctx.enable/disable` | P5 |
| `contrib/test_mcp_mixin.py` | 10 | a class whose methods register as tools | `adapt` | the kind `mcp` itself | P2 |
| `deprecated/test_deprecated.py` | 3 | warnings of deprecated FastMCP APIs | `n/a` | FastMCP's own deprecations | — |
| `deprecated/test_exclude_args.py` | 5 | `exclude_args` (deprecated in 2.14, still served) | `port` | `@tool(excludeArgs = ...)` | P2 |
| `deprecated/test_openapi_deprecations.py` | 5 | warnings of the old OpenAPI module | `n/a` | FastMCP's own deprecations | — |
| `deprecated/test_settings.py` | 15 | the old settings names | `n/a` | FastMCP's own deprecations | — |
| `prompts/test_prompt.py` | 23 | a prompt from a function: arguments, messages, errors | `port` | `@prompt` | P2 |
| `prompts/test_prompt_manager.py` | 29 | the prompt list: add, duplicates, render | `port` | `mcp` + `@prompt` | P2 |
| `resources/test_file_resources.py` | 7 | FileResource: a file read as a resource | `adapt` | `File` returned by a `@resource` | P5 |
| `resources/test_function_resources.py` | 8 | resources from functions: text, binary, models | `port` | `@resource` methods | P2 |
| `resources/test_resource_manager.py` | 31 | the resource list: add, templates, duplicates, reads | `port` | `mcp` + `@resource` | P2 |
| `resources/test_resource_template.py` | 47 | templates: `{id}`, `{path*}`, matching, conversion of parameters | `port` | `@resource("x://{id}")` | P2 |
| `resources/test_resource_template_meta.py` | 1 | a template's meta | `port` | `@resource(meta = ...)` | P2 |
| `resources/test_resources.py` | 6 | a resource: uri, mime, contents | `port` | `@resource` | P2 |
| `test_mcp_config.py` | 23 | the `mcpServers` JSON of clients (stdio, http, remote) | `adapt` | `McpRemote` and the clients' config `nuclear` writes | P6 |
| `tools/test_tool.py` | 95 | a tool from a function: schema, output, contents, errors | `port` | `@tool` methods | P2 |
| `tools/test_tool_future_annotations.py` | 8 | Python's `from __future__ import annotations` | `n/a` | Python's type system; Nuclear writes types itself | — |
| `tools/test_tool_manager.py` | 62 | the tool list: add, remove, duplicates, tags, calls | `port` | `mcp` + `@tool` | P2 |
| `tools/test_tool_transform.py` | 92 | Tool.from_tool, ArgTransform: renamed, hidden, default arguments | `port` | the Nuclear form is decided while porting | P5 |
| `utilities/openapi/test_allof_requestbody.py` | 4 | FastMCP's OpenAPI parser: allof requestbody | `n/a` | Nuclear reads its own controllers, never an OpenAPI document | — |
| `utilities/openapi/test_direct_array_schemas.py` | 10 | FastMCP's OpenAPI parser: direct array schemas | `n/a` | Nuclear reads its own controllers, never an OpenAPI document | — |
| `utilities/openapi/test_director.py` | 13 | FastMCP's OpenAPI parser: director | `n/a` | Nuclear reads its own controllers, never an OpenAPI document | — |
| `utilities/openapi/test_legacy_compatibility.py` | 5 | FastMCP's OpenAPI parser: legacy compatibility | `n/a` | Nuclear reads its own controllers, never an OpenAPI document | — |
| `utilities/openapi/test_models.py` | 24 | FastMCP's OpenAPI parser: models | `n/a` | Nuclear reads its own controllers, never an OpenAPI document | — |
| `utilities/openapi/test_nullable_fields.py` | 28 | FastMCP's OpenAPI parser: nullable fields | `n/a` | Nuclear reads its own controllers, never an OpenAPI document | — |
| `utilities/openapi/test_parser.py` | 14 | FastMCP's OpenAPI parser: parser | `n/a` | Nuclear reads its own controllers, never an OpenAPI document | — |
| `utilities/openapi/test_schemas.py` | 20 | FastMCP's OpenAPI parser: schemas | `n/a` | Nuclear reads its own controllers, never an OpenAPI document | — |
| `utilities/openapi/test_transitive_references.py` | 15 | FastMCP's OpenAPI parser: transitive references | `n/a` | Nuclear reads its own controllers, never an OpenAPI document | — |
| `utilities/test_cli.py` | 15 | building `uv run` commands | `n/a` | the `uv` environment of FastMCP's CLI | — |
| `utilities/test_components.py` | 43 | FastMCP's component base classes | `n/a` | internal classes; the behaviour is in the server tests | — |
| `utilities/test_inspect.py` | 45 | inspecting a server: its tools, resources, prompts, icons | `adapt` | `nuclear gen inspect` of an `mcp` | P7 |
| `utilities/test_json_schema.py` | 39 | the JSON schemas written: pruned, compressed, `$defs` | `port` | the schemas of the runtime | P2 |
| `utilities/test_json_schema_type.py` | 141 | Python types built from a JSON schema | `n/a` | Python's type system (Nuclear's types come from Nuclear) | — |
| `utilities/test_logging.py` | 3 | FastMCP's own logger set-up | `n/a` | internal | — |
| `utilities/test_tests.py` | 1 | FastMCP's test helpers | `n/a` | internal | — |
| `utilities/test_typeadapter.py` | 8 | pydantic's TypeAdapter | `n/a` | Python's type system | — |
| `utilities/test_types.py` | 63 | Image, Audio, File and type helpers | `adapt` | the runtime types; the Python helpers are n/a | P2 |
| `utilities/test_version_check.py` | 21 | FastMCP's check for a newer release | `n/a` | `nuclear update` does it | — |
