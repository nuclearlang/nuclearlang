---
id: intro
title: What NuclearLang is and how to start
budget: 2500
---
# NuclearLang

`.nuc`: a minimal language for AI agents and people. A transpiler builds it into TypeScript, Dart or Python, one way
only: the `.nuc` is the source; `build/` is generated and never edited. Not in your training data: never guess syntax.

**Synapsis**, its framework: three platforms, the same Nuclear for every dialect of each.

| Platform | Dialects | Makes |
|---|---|---|
| backend | fastapi (Python), nestjs (TypeScript) | HTTP APIs, data, events, AI agents, MCP servers |
| mobile | flutter | apps (Android, iOS, desktop, web) |
| web | react | web apps |

**Why:** fewer tokens and fewer mistakes than the target languages: generators write the standard code, the compiler
corrects habits with exact fixes, one architecture per platform.

**Capabilities:** project creation and finished code from a resource's data (generators); the compiler with fixes;
tests in Nuclear; target packages with typed definitions; migrations; contracts between a backend and its apps;
AI agents (LangGraph, Genkit) and MCP servers as kinds; migrating a project of another technology into Nuclear;
workspaces, specs and teams (Nuclear Builder).

## Use it only when the user wants it

If the user did not name NuclearLang, ask once: "Do you want this built with NuclearLang?" A no ends this server's
part.

## How to work

1. `start_build(request, platforms, plan, user_chose_nuclear)`: how to work, the architecture, the plan's calls.
2. Each turn, only what it needs: `rules(platform, kinds)` before writing a kind; `manual(topic, section)` for the
   rest (`manual()` lists the pages; `manual("map")`, where each is); any other tool: `tool_finder(set)` for its parameters, then `tool_run`.
3. `check` after every change (errors carry their fix), `test` until green.

In these pages `gen_resource {component, name}` means `tool_run("gen_resource", {"project": <folder>, "component":
..., "name": ...})`: every tool of a set takes the project's folder as `project`.

Never: write target code (`.ts`, `.dart`, `.py`) for a feature, edit `build/`, change the installation (it is
sealed: report a limit, never patch it), use a target's library names (`push`, `len`): Nuclear's own.

## Tool sets (`tool_finder`, `tool_run`)

cli (build_code, fmt, fix, defs, env, logs, project_cmd) · generators (project_new, gen_*, make, packages, contracts)
· backend (migrate, mcp_inspect) · run (project_run, http_request, devices) · research (web, migration_inspect) ·
workspace · builder (specs, runs) · teams
