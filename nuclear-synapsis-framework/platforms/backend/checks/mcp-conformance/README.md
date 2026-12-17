# The MCP conformance check (spec 026, T2.3)

FastMCP 2.14.7's tests, written again in Nuclear: each FastMCP test file `tests/<area>/test_<file>.py` is
`test/<area>_<file>_test.nuc`, its servers in `components/<area>/mcp/`. A test keeps the original's name, the same
input and the same expected answer, as an MCP client sees them (`mcpClient`). FastMCP is Apache-2.0
(`FASTMCP-LICENSE`): the tests are ported, the code is Nuclear's.

- `n/a` (in each file's head, with its reason): a test of a Python form Nuclear does not have (a callable object, a
  function's `*args`, `Annotated`, a decorator of Python). They wait for the user's yes (spec 026's inventory).
- `gap`: a behaviour the kind `mcp` does not offer yet; the test is written when it does (the phase is named).
- A difference with FastMCP is fixed in the runtime, never in the expected answer.

`sh check.sh` builds the project with `fastapi` and runs it; `checks/fastapi-check/check.sh` runs it too.

## Progress (the `P2` rows of the inventory: 50 files, 1 293 tests)

| FastMCP file | Tests | Ported | n/a | gap |
|---|---|---|---|---|
| `prompts/test_prompt.py` | 23 | 15 | 3 | 5 (an embedded resource in a message, P5; a parameter's own description) |
| `prompts/test_prompt_manager.py` | 29 | 19 | 7 | 0 (outcome checked where the original reads the log) |
| `resources/test_function_resources.py` | 8 | 6 | 2 | 0 |
| `resources/test_resources.py` | 6 | 4 | 2 | 0 |
| `resources/test_resource_template_meta.py` | 1 | 1 | 0 | 0 |
| `resources/test_resource_manager.py` | 31 | 24 | 7 | 0 (a FileResource is a method's resource with its content: FileResource itself is P5) |
| `resources/test_resource_template.py` | 47 | 39 | 8 | 0 (a template's `matches` read through the server; `{unknown}` refused by the compiler, N0315) |
| `server/test_tool_annotations.py` | 10 | 8 | 0 | 2 (`task`, a tool run as a background task) |
| `deprecated/test_exclude_args.py` | 5 | 4 | 1 | 0 |
| `tools/test_tool.py` | 94 (the inventory's 95 counted a fixture's `def test_tool`) | 61 | 23 | 10 (`serializer`, an MCP content block answered as it is, a tool's `execution`) |
| `tools/test_tool_manager.py` | 60 (the inventory's 62 counted two helpers) | 32 | 20 | 8 (a tool removed at run time, a tool's transformation, `serializer`) |

Found while porting, fixed in the runtime: `onDuplicateTools`, `onDuplicateResources`, `onDuplicatePrompts` (the
design's fields, the runtime had `"error"` fixed); the answers of the test client read with Nuclear's names
(`mimeType`, not `mime_type`); a resource's or a prompt's `Err` is FastMCP's `ResourceError` / `PromptError` (it was a
tool's); a URI template's query (`{?format,limit}`) linked to the method's parameters in any case, and checked by the
compiler (N0315 read only `{name}` segments). FastMCP 2.14.7 with the runtime's pydantic (2.14) writes the description
of its wrapper in a wrapped result's schema, which the original's snapshots lack: the ported tests expect what FastMCP
answers. Reported to the language: `bool` accepted as a type in silence
(`nuclearlang/docs/01-product/roadmap.md`).
