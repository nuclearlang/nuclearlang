---
status: accepted
owner: Julian Molina
updated: 2026-11-26
related: [tools/mcp/docs/08-guides/mcp.md]
---
# Roadmap of the MCP server

The pending work of the server. A done item is deleted.

## Half done

- **`web_search` needs SearXNG or a Brave key to be useful**: without either it asks Wikipedia, which answers noise.

## Untested

- The server from an interactive Claude Code, Codex or Cursor (only a Python client and `claude -p` with Sonnet;
  not with Opus or Haiku): `graph_strategy`, `graph_card`, `graph_answer`, `generate_usecase` and the other generators.

## Pending

- **The tool of `nuclear gen mcp`** ([spec 026](../../../../docs/04-specs/026-mcp-servers/tasks.md), phase 7), when the generator exists (rule 9).

- **Found by the walkthrough of a backend, web and mobile over the Rick and Morty API (2026-11-26,
  [walkthrough-rick-and-morty.md](../08-guides/walkthrough-rick-and-morty.md)):** no tool runs `nuclear contracts
  update` (`PROJECT_COMMANDS` lacks `contracts`), so a client of a backend needs a terminal; `project_test` of a
  project not installed answers a runtime hint instead of "run `nuclear_project` with install".
- **Found measuring an OpenCode agent (2026-11-25):** `app_add` confirmed for three apps in parallel lost one (web
  answered "exists already" and was added again: 5 calls, 4 turns); and a product session reaches 92 tools with
  23.6 k chars of descriptions, which a client's tool search dumps (~5 k chars each time).

- **`workspace_delete` removes the marker itself**: `nuclear workspace` has no `delete`; when the CLI has one, the
  tool calls it. `testTheWorkspaceToolsAgainstTheInstalledCommand` skips until the installed `nuclear` has
  `nuclear workspace`.
- **What an agent cannot do yet through the server**:
  [mcp-coverage.md](../../../../docs/04-specs/022-workspaces-and-mcp/mcp-coverage.md).

- **The local models on standby** ([ADR-platform-0013](../../../../docs/03-adr/0013-local-models-on-standby.md)): no
  `developer_*` tool is registered (`LOCAL_MODELS = false`). Turning them on again needs `LOCAL_MODELS = true` with
  `localModels: true` in Nuclear Builder's `setup.json`, the Developer installed by the set-up again, and tests of the
  `developer_*` tools and of the local work cycle (`LOCAL`) against a running Developer.

- **`nuclear_start` measured with a real client** (spec 016, phase 5): a fresh agent in a clean machine, the release
  installed, no source tree.
