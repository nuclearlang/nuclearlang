---
status: accepted
owner: Julian Molina
updated: 2026-12-18
related: [tools/mcp/docs/08-guides/mcp.md]
---
# Roadmap of the MCP server

The pending work of the server. A done item is deleted.

## Half done

- **`web_search` needs SearXNG to be useful** (`NUCLEAR_SEARXNG_URL`): without it, it asks Wikipedia, which answers
  noise.
- **`mcp_inspect` lists a backend's MCP servers, not their tools**: the contract names each server and its path;
  its tools need the server running (`project_run`) and a client of it.

- **The answers of the `builder` and `teams` sets have no budget**: they are Nuclear Builder's JSON whole. On a
  machine with 12 runs `metrics()` is 57k characters (`bill` 13k, `context` 16k), `skills_list` 21k,
  `team_temperaments` 18k, `models_list` 14k. Wanted: a summary first and the detail on request.

## Untested

- Antigravity on a whole request: its quota ran out in the run of 2026-12-18 once the backend was done and checked
  end to end (`~/Documents` audit, not in the tree); the mobile app and the client of the backend are untested.
- An interactive client (Claude Code, Codex, Cursor) answering the elicitation of a change: only `claude -p`,
  OpenCode and Antigravity in print mode (the preview with a `confirm` token).

## Pending

- **The pages that clients still read from `nuclear help flutter`**: in the run of 2026-12-18 Claude read its
  sections on dialogs, translations, startup and `appConfig`, widget kinds and the state manager after
  `rules("mobile", ...)`: each gets its page in `manual/mobile/` when measured worth its size.
- **`nuclear contracts update` copies an `@pattern` as a plain string** (`"^\s*\S"`), so the client's contract
  fails with N0011 until the backend's pattern has no escape; it belongs to the command line
  ([its roadmap](../../../cli/docs/01-product/roadmap.md)).
- **`workspace_delete` removes the marker itself**: `nuclear workspace` has no `delete`; when it has one, the tool
  calls it.
- **The tool of `nuclear gen mcp`** ([spec 026](../../../../docs/04-specs/026-mcp-servers/tasks.md), phase 7), when
  the generator exists; until then `make` with the kind `mcp` writes its skeleton.
