# The MCP conformance check (spec 026, T2.3)

FastMCP 2.14.7's tests, written again in Nuclear: each FastMCP test file `tests/<area>/test_<file>.py` is
`test/<area>_<file>_test.nuc`, its servers in `components/<area>/mcp/`. A test keeps the original's name, the same
input and the same expected answer, as an MCP client sees them (`mcpClient`). FastMCP is Apache-2.0
(`FASTMCP-LICENSE`): the tests are ported, the code is Nuclear's.

- Every test uses Nuclear's equivalent ([the rule of ports](../../../../../docs/05-standards/coding.md)): where
  Nuclear has the form but it does not work, it is fixed; where it lacks it, the user is asked.
- Not ported (in each file's head, with its reason): a test that only checks a form of Python Nuclear cannot write by
  design (a callable object, `*args`, `**kwargs`, a `classmethod`); a test with a goal beyond the form is ported by
  its goal.
- `gap`: a behaviour of FastMCP whose Nuclear form is planned in spec 026 but not built (tasks, transformations,
  `enable`/`disable`); postponed by the user (2026-12-17), written when it is built.
- A difference with FastMCP is fixed in the runtime, never in the expected answer.

`sh check.sh` builds the project with `fastapi` and runs it; `checks/fastapi-check/check.sh` runs it too.

## Progress (the `P2` rows of the inventory: 50 files, 1 293 tests)

| FastMCP file | Tests | Ported | Not ported (a form of Python) | gap (postponed) |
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
| **13 of 50 files** | **421** | **303** | **99** | **18** |

A test's count is FastMCP's tests of the file (a helper named `test_...` inside a test is not one); a ported test
covers several originals where Nuclear has one form for them (its `@test` names them).

Found while porting, fixed in the runtime: `onDuplicateTools`, `onDuplicateResources`, `onDuplicatePrompts` (the
design's fields, the runtime had `"error"` fixed); the answers of the test client read with Nuclear's names
(`mimeType`, not `mime_type`); a resource's or a prompt's `Err` is FastMCP's `ResourceError` / `PromptError` (it was a
tool's); a URI template's query (`{?format,limit}`) linked to the method's parameters in any case, and checked by the
compiler (N0315 read only `{name}` segments). FastMCP 2.14.7 with the runtime's pydantic (2.14) writes the description
of its wrapper in a wrapped result's schema, which the original's snapshots lack: the ported tests expect what FastMCP
answers. Reported to the language: `bool` accepted as a type in silence
(`nuclearlang/docs/01-product/roadmap.md`).
