---
status: accepted
owner: Julian Molina
updated: 2026-12-18
related: [tools/mcp/components/server/mcp/nuclear_server.nuc, tools/mcp/manual/intro.md, docs/03-adr/0019-the-mcp-server-is-the-manual.md]
---
# The MCP server: overview

`nuclear-mcp` is a Synapsis backend (dialect `fastapi`) whose only face is MCP over stdio
([ADR-mcp-0002](../03-adr/0002-a-synapsis-backend-with-sets-of-tools.md)). It is Nuclear's manual, read on demand,
and the tools that make a product with it ([ADR-platform-0019](../../../../docs/03-adr/0019-the-mcp-server-is-the-manual.md)).

## The components

```
server ──► manual      (Pages: the manual's pages, start_build's answer, rules)
   │   ──► toolchain   (Commands: `nuclear` run, a piece of code checked or built)
   │   ──► research    (Web: search, a page, an API's shape, a request to this machine)
   │   ──► migration   (Originals: the inventory of a project of another technology)
   ▼
 NuclearServer ──tool_run──► CliTools · GeneratorTools · BackendTools · RunTools · ResearchTools
                             WorkspaceTools · BuilderTools · TeamTools
```

Every server is an `mcp` of the component `server` (an `mcp` of another component is private, N0302), and calls the
other components only through their app components (N0301). The shared helpers are free functions of
`answers.nuc` (`compact`, `ranText`, `runIn`, `projectOf`, `refused`...) and `confirm.nuc` (`confirmed`).

## What a client sees

- **The instructions** (`INSTRUCTIONS`, ≤ 1.5k characters, in every turn): what Nuclear is, ask the user before using
  it, `start_build` first, `rules` before each kind, `check` and `test`, the sets through `tool_finder` and
  `tool_run`, `manual("map")`, nothing about Nuclear read outside the server, never target code, never the
  installation.
- **Eight tools**, each with `outputSchema = null` (no schema and no duplicated `structuredContent`): the listing is
  about 3.3k characters. `nuclear://intro` is the same text as `nuclear_intro`.
- **The sets**: `tool_finder` reads each set's listing (in memory, once per process: `catalog`) and answers a line
  per tool (its signature from the input schema and the first sentence of its comment).

## `tool_run` and the plan

1. One of the eight tools named in it (`manual`, `rules`, `check`, `test`, `tool_finder`) answers as if called
   directly (`coreCall`; `nuclear_intro` and `start_build` are refused: they are called directly). Else it finds the
   set that has the tool (`no tool '<name>'` otherwise).
2. Under `--informs` it runs only `INFORM_TOOLS`.
3. A tool of `WRITERS` (it writes a project) refuses until the session has a plan and the user approved its
   inventory: `start_build` stores the plan with `ctx.setState("plan", ...)`; called again with `inventory` (the
   checklist of `manual("inventory")`), it asks the user through `confirmed` (elicitation, else a preview with a
   `confirm` token) and on the yes stores `approved`. `tool_run` reads both with `ctx.getState`. `start_build`
   refuses until `user_chose_nuclear` is true.
4. It calls the set with `mcpClient(set, onElicitation = forward)`: the set's tool validates its arguments, and its
   question to the user goes to the real client (`ctx.elicit`). An accept answers `{}`, a decline or a cancel
   their action; when the client cannot ask, `forward` answers `cancel`, and the tool falls back to its preview.
   A call the set refuses (a wrong argument) answers `error: ...` and `its parameters: <signature>`.

## The confirmation (`confirmed`)

Every tool that changes the user's work (a workspace, an app, a spec, a run, a team, a database) calls
`confirmed(ctx, tool, args, change, confirm)` before it does anything: the client asks the user; a yes goes on, a
no answers `declined`; a client that cannot ask gets `{preview, confirm}`, a token bound to the tool and its exact
arguments, kept in the process for 5 minutes and used once (`PENDING`).

## The manual

- `manual/<id>.md`, each with a front matter: `id` (its path), `title` (what the index shows: the index is how an
  agent finds a page; a small model reading it found the right page in 100% of 90 requests, a BM25 or FTS5 search
  in 62% and 60%: there is no search), `kinds`, optional `platforms` (a page of `client/` serves `mobile` and `web`),
  `budget` and `allow` (the diagnostic codes its examples may show).
- `Pages` reads the folder `NUCLEAR_MCP_MANUAL`, else the packaged `app/manual`, once. `manual(id)` answers a page;
  a page's name alone (`repository`) answers the page with it, or which pages have it; otherwise the topic of
  `nuclear help` (a long one answers its sections first, `docPart`).
- `start_build` joins `work`, `arch/<platform>` of each platform, `plans/<plan>` and `inventory`, then the signatures of the
  tools the plan writes as code (`` `gen_resource ``), so the agent starts with no `tool_finder`; `rules` joins the pages of the
  kinds asked (by their `kinds`, or their name: `forms`, `global`).
- `manual-sources.toml` (outside the package, root rule 14) names the documents each page is made from, with their
  SHA-256; the manual's test fails when one changes.

## The answers

A command's output goes through `compact`: no colours, no progress lines, a repeated line once with its count, at
most 3k characters (two fifths of its head, three fifths of its tail). `check` answers `line:column code message —
fix` per error; `test` answers the counts and only the failures, on their `.nuc` lines.

## Settings

| Variable | What it changes |
|---|---|
| `NUCLEAR_MCP_MANUAL` | the folder of the manual (the tests point it at `manual/`) |
| `NUCLEAR_SEARXNG_URL` | the SearXNG `web_search` asks; without it, Wikipedia |

## Installed

The AI archive (`installer/release/ai-runtime.sh`) puts `build/app` and the manual in `ai/nuclear-mcp/app`, beside
Nuclear's own Python with `synapsis-py[mcp]`; its launcher `nuclear-mcp` serves `NuclearServer`. From a working tree
the set-up installs the project editable with uv (the runtime from the tree, `[tool.uv.sources]`). It starts in
about 0.4 s.

## Tests (`test/`; `nuclear build . && .venv/bin/python -m pytest`)

`server_test.nuc`: the budgets of the instructions, the listing and the intro; `start_build`'s refusal and the plan
gate; every set in `tool_finder`; `tool_run`; the confirmation (a yes asked through the client, a no, the token once,
with the real `nuclear workspace`); `--informs`; `rules`, `manual` and `check`; every tool named in the guide.
`manual_test.nuc`: each page's id, title and budget; every `manual("...")` and `rules(...)` a page names; every
block of Nuclear compiled for its platform's dialects; the sources' SHA-256.
