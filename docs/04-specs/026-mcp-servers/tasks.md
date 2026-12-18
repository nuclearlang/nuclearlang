---
status: draft
priority: high
owner: Julian Molina
updated: 2026-12-17
related: [requirements.md, design.md, fastmcp-tests.md]
---
# Spec 026: MCP servers in Synapsis — Tasks

Who: **agent** (in the tree), **user** (decisions). Each phase ends green: every test set of the tree
(`nuclearlang/docs/05-standards/testing.md`), generated code with no warning of its target, both dialects equal
(root rule 16), the documents of each project it touches and the deploy (root rule 15).

## Phase 0 — Context and inventory

- [x] T0.1 user: the plugin `mcp` of the backend; one kind `mcp` with annotations valid only inside it; never
      mixed with the plugin `ai`; FastMCP 2's tests and examples ported; a FastMCP reference server (2026-12-17).
- [x] T0.2 agent: the sdist of fastmcp 2.14.7 read; the inventory of its 169 test files and 95 example files
      ([fastmcp-tests.md](fastmcp-tests.md)); the design and its viability ([design.md](design.md)); the ADR
      (ADR-backend-0006, proposed).
- [ ] T0.3 user: review this spec, the `n/a` rows and the ADR; approve or change them.

## Phase 1 — The contract and the compiler's generic capability

- [x] T1.1 agent: `[decorators.kinds]` in a platform's contract, loaded by `nuclear-dialect`, and N0314 (a decorator
      written outside the kinds of its list) with its tests and its row in `diagnostics.md`.
- [x] T1.2 agent: the backend's `platform.toml`: the kind `mcp`, the decorators `tool`, `resource`, `prompt`,
      `middleware`, `mount` tied to it (`import` when it is built), the plugin `mcp`, the layout `components/{component}/mcp/`.
- [x] T1.3 agent: the loader's tests; `[decorators] routes` and N0315 (a URI's `{name}` names a parameter, in any
      case); `[platform] plugin_kinds`; the example `examples-fastapi/mcp_tools` with its goldens and its check
      (pyright, its tests, a client over stdio and HTTP: `checks/fastapi-check/smoke_mcp.py`).

## Phase 2 — `fastapi` and the core (the `P2` rows)

- [x] T2.1 agent: `[project.plugins.mcp]`, `[kinds.mcp]` and its templates (`mcp.tpl`, `mcp_method.tpl`), the
      consumed decorators, `docs.toml`.
- [x] T2.2 agent: `synapsis.mcp` over FastMCP 2: the server, tools, resources, templates, prompts, `McpContext`,
      `@middleware`, the built-in middleware, `@mount`, stdio and HTTP, the test client `mcpClient`; names linked
      to the target's case.
- [ ] T2.2b agent: `@import`; SSE.
- [x] T2.5 agent: the validation of phases 1–2 (2026-12-17): the example `mcp_tools` covers the context (progress,
      state, sampling, elicitation, roots), `excludeTags`, `maskErrorDetails`, `McpErrors`, a `Result`'s `Err` as a
      tool error, `McpToolResult` and a prompt of several roles (10 tests; `smoke_mcp.py` over stdio and HTTP); two
      runtime bugs fixed (`McpMessage` unusable as a type, a `Result` answered as an object).
- [x] T2.6 agent: the contract lists every `mcp` (`mcp.<Server>`: name, component, path), and HTTP Connections
      inspects it in VS Code and JetBrains (what the MCP Inspector does: stdio, Streamable HTTP, SSE, tools,
      resources, prompts, sampling, elicitation, roots, history); the guides `mcp-servers.md` and
      `agents-and-graphs.md` on the website.
- [ ] T2.4 agent: the deploy of phases 1–2 (root rule 15): `nuclear-graph knowledge build`, `check` (review
      `limit:backend-not-yet`, `pitfall:a-call-without-its-await`, `playbook:fix-compiler-errors`), `ingest`, and
      `installer/install.sh --ai`. Left on 2026-12-17: the build refused to version while the installed
      `nuclear-mcp` gave `nuclear_doc` an empty description (the server's refactor in progress).
- [ ] T2.3 agent: `checks/mcp-conformance/` with the `P2` rows ported, green with `fastapi`. In progress: the
      prompts, the resources, the tool annotations, `excludeArgs`, `tools/`, the input validation, `server/` with its middleware
      (36 of 50 files: 510 tests ported, 258 not ported (forms of Python, or one set of middleware settings per project), 166 postponed by the user, 1 to decide);
      `server/test_file_server.py` (P5) waits for Nuclear's `Files`, in progress in another change; the client (it
      needs a test client with the handlers of logs, progress, sampling, elicitation and roots), `contrib/`,
      `integration_tests/` and the utilities are left; the progress
      is the check's README. Every test uses Nuclear's equivalent (docs/05-standards/coding.md); `*args`/`**kwargs`
      and the gaps (`task`, transformations, `enable`/`disable`, content blocks) left out by the user (2026-12-17).
- [x] T2.5 agent: FastMCP 3 (3.4.16) under `synapsis.mcp`, the user's decision for the advisories of FastMCP 2
      (2026-12-17): `onDuplicate`, tags by `enable`/`disable`, the state of the session (`~ctx.getState`), a
      resource's `contents`; the conformance, the parity (its reference server on FastMCP 3) and the example green.
- [x] T2.6 agent: the settings of the platform's middleware, `mcp(...)` of `config.nuc` (the user's decision,
      2026-12-17: Python only): a section only `fastapi` declares (`[project.manifest.options.mcp]`), checked by the
      compiler (N0303) and handed to `synapsis.mcp.configure` by the generated app and the tests' set-up.

## Phase 3 — `nestjs` (postponed by the user, 2026-12-17: Python first)

- [ ] T3.1 agent: the same kind, templates and `docs.toml` in `nestjs`; `synapsis-nest/mcp` over
      `@modelcontextprotocol/sdk`.
- [ ] T3.2 agent: `checks/mcp-conformance/` green with `nestjs`; `tasks_api`'s goldens of both dialects.

## Phase 4 — The reference and the parity check

- [x] T4.1 agent: `checks/mcp-parity/reference/server.py`, FastMCP 2.14.7, every function of design.md §2 the kind
      offers today (2026-12-17); what it does not offer yet is listed in `checks/mcp-parity/README.md` and joins
      the reference with the phase that builds it.
- [x] T4.2 agent (fastapi): the twin in Nuclear (`checks/mcp-parity/twin/`) and `compare.py` (one MCP client over
      stdio, 46 answers with their logs, progress, sampling, elicitation and roots), run by `fastapi-check`: 0
      differences. It found 6, fixed in the runtime: the lists in alphabetical order (now the declarations'), a
      model answered as `{"result": {...}}` with an empty schema (a `Model`'s serialization schema was `{}`: every
      model's, not only MCP's), `None` answered as `{"result": null}`, every prompt argument described as "a JSON
      string". The `nestjs` twin waits for phase 3.

## Phase 5 — The rest of the port (the `P5` rows and examples)

- [ ] T5.1 agent: tool transformations (decide their Nuclear form from `test_tool_transform.py`, then ask the user).
- [ ] T5.2 agent: files and images, sampling with tools, bulk calls, the component manager.
- [ ] T5.3 agent: the `P5` examples in `examples/examples-backend/mcp/`, with goldens and their tests.

## Phase 6 — Auth, proxy, OpenAPI, tasks (the `P6` rows)

- [ ] T6.1 agent: `McpAuth` (JWT, static tokens, introspection, OAuth proxy, OIDC proxy, remote) and each provider
      of the inventory, against local fakes.
- [ ] T6.2 agent: `McpRemote` (client and proxy), the event store, `@mount` of a `controller`.
- [ ] T6.3 agent: background tasks (`task = true`): status, results, TTL, notifications, mounts, proxies.

## Phase 7 — The tools, the documents, the release

- [ ] T7.1 agent: `nuclear gen mcp` and its MCP tool; `nuclear gen inspect` lists an `mcp`; an install per client
      on the CLI's roadmap.
- [ ] T7.2 agent: the backend's reference (`backend.md`, a section for the kind `mcp`), a guide, the website, the
      knowledge base; the ADR accepted.
- [ ] T7.3 agent: the release (`installer/release/delivery.sh`), MINOR.
