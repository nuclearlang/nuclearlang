---
status: accepted
owner: Julian Molina
updated: 2026-11-16
related: [domain.md, ../02-architecture/overview.md]
---
# Vision

## Problem
Work with AI agents should start from a spec and end in tested, reviewed code, on the developer's machine, with
every step visible. The same pipeline must be able to run on a server.

## The idea
A frontier model like Claude makes the decisions (the plan, the names, the review) and the local developer writes
each piece. A lead hands work to a junior the same way. What the junior cannot fix, Claude fixes and keeps as an
example, so the junior gets it right next time.

## The three pieces

| Piece | What it is | Project |
|---|---|---|
| Nuclear MCP server | Nuclear's manual, read on demand (what each thing is for, how it is written, every kind, tool and error, how each task is planned), and the tools: the generators, the compiler, the command line, the workspace, the specs and the teams. For Claude Code, Codex, Cursor, OpenCode or Gemini CLI | `tools/mcp/` |
| Nuclear Developer | Local agents on 3B models (archived with the local models on standby, ADR-platform-0013, in the branch `archive/smart-graph`) | — |
| Nuclear Builder | The pipeline: a spec goes through its stages, and every step shows who did it | this project |

## Users
- A developer in VS Code (`Ctrl+Alt+P`) or Android Studio / IntelliJ (`Alt+Shift+P`).
- A terminal or a CI job: `nuclear-builder`.
- A frontier model over MCP: `developer_task` runs this pipeline with the local agents and answers the journal
  ([the MCP server](../../../../../tools/mcp/AGENTS.md)).

## Who leads, and why
> **On standby** (ADR-platform-0013): the local models are off; every role is worked by an agent or an API provider
> the user chooses. What follows is how the local developer was measured, kept for the day it is switched on again.

*Claude leads, the local developer writes* is the default; *Local agents only* is the other choice.

The local developer is measured against Claude Sonnet on a bank of 45 tasks, 18 of them held out: 42 single files of
every platform and 3 features of several files. On single files the local 3B coder passes 41 or 42 of the 42
(Sonnet 36). On whole features it is behind: it passes one or two of the three by itself, while Sonnet passes all
three. That is
why Claude leads by default: it plans and fixes, the local developer writes the pieces. The method, every round and
every task are in [the Developer's README](../../../../../nuclear-agents/nuclear_developer/README.md).

## What it does not do
- It does not run in Zed.
- The shell runs nothing that is not in `.nuclear/builder.json`.
- The agent stages do not run on a server: the server checks their result with the deterministic stages.
- The acceptance step informs; it never fails a run.
