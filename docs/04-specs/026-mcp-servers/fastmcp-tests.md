---
status: draft
owner: Julian Molina
updated: 2026-12-17
related: [design.md, tasks.md, fastmcp-tests-server.md, fastmcp-tests-components.md, fastmcp-tests-client.md]
---
# Spec 026: FastMCP 2's tests and examples — the inventory

What is ported to Nuclear to prove the framework (requirement 22). The source is the sdist of **fastmcp 2.14.7** on
PyPI (`fastmcp-2.14.7.tar.gz`, the last 2.x; the package on PyPI is at 4.x), not GitHub: it holds `tests/` and
`examples/`. FastMCP is Apache-2.0: the ported files keep its `NOTICE` and say where each came from.

## Counts (read from the sdist, 2026-12-17)

| Part | Files | Tests | Inventory |
|---|---|---|---|
| `tests/server/` (core, auth, http, middleware, openapi, proxy, sampling, tasks) | 89 | 1 441 | [fastmcp-tests-server.md](fastmcp-tests-server.md) |
| `tests/tools`, `resources`, `prompts`, `utilities`, `contrib`, `deprecated`, `test_mcp_config.py` | 39 | 1 052 | [fastmcp-tests-components.md](fastmcp-tests-components.md) |
| `tests/client`, `cli`, `integration_tests` | 41 | 533 | [fastmcp-tests-client.md](fastmcp-tests-client.md) |
| **Total tests** | **169** | **3 026** | |
| `examples/` (17 files at the root, 9 folders, 95 files in all) | 95 | — | [fastmcp-tests-client.md](fastmcp-tests-client.md) §2 |

## How each row is read

| State | Meaning |
|---|---|
| `port` | Behaviour a client sees over MCP: every test is written again in Nuclear, the same input and the same expected answer |
| `adapt` | The behaviour exists in Nuclear in its own form (a command of `nuclear`, `config.nuc`, the platform's injection): the tests are written against that form and check the same outcome |
| `n/a` | Not a behaviour of an MCP server written in Nuclear (Python's type system, FastMCP's internal classes, deprecations of FastMCP 1 and 2, timing benchmarks of FastMCP's own code). The reason is in the row |

- A ported file is `checks/mcp-conformance/test/<area>_<file>_test.nuc` (`tests/server/test_mount.py` →
  `test/server_mount_test.nuc`); a test keeps its name in camelCase, so a failure points at FastMCP's original.
- Phases (P2–P7) are those of [tasks.md](tasks.md). A row moves from `port` to `n/a` only with the user's yes.
- Tests that need a real provider or the network (GitHub, OAuth providers) run against a local fake, as FastMCP's do.

## Totals by state

| State | Files | Tests |
|---|---|---|
| `port` | 111 | 2 101 |
| `adapt` | 31 | 492 |
| `n/a` | 27 | 433 |

A test is a function `def test_` / `async def test_` at the start of a line. The totals are counted from the
three inventories; `n/a` is 14 % of the tests (27 files: Python's type system, FastMCP's internals and
deprecations, the benchmarks of its OpenAPI parser), and every one has its reason.
