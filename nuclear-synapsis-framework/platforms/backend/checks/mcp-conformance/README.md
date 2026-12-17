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

Found while porting, fixed in the runtime: `onDuplicateTools`, `onDuplicateResources`, `onDuplicatePrompts` (the
design's fields, the runtime had `"error"` fixed). Reported to the language: `bool` accepted as a type in silence
(`nuclearlang/docs/01-product/roadmap.md`).
