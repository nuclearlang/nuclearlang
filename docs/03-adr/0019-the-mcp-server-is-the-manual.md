---
status: accepted
date: 2026-12-18
deciders: Julian Molina
---
# ADR-0019: The MCP server is Nuclear's manual, read on demand; the Smart Graph and the Nuclear Developer are archived

## Context and problem
A backend or a mobile app made with NuclearLang cost about four times the tokens of the same app written directly
in FastAPI, NestJS or Flutter (measured with Claude Code, OpenCode and Antigravity on one request, 2026-12-18). The
cost came from the MCP server: large answers given early and read again at every step (the start text, the briefs,
whole sections of the help), a catalogue of 92 tools, searches of the Smart Graph that missed, and output with
terminal colours. The Smart Graph (ADR-platform-0003) also cost every machine an embeddings model, a vector store,
a service at login and a port, and the Nuclear Developer, on standby since ADR-platform-0013, depended on it.

## Decision
1. **The Smart Graph and the Nuclear Developer are archived** in the branch `archive/smart-graph` of the
   repository, with their data, and taken out of everything else: the installers, the set-up, the editors, the
   documents and the rules. An update takes an older version's services, launchers and ports away (the set-up's
   step `retired`); the graph's data stays on the machine and the set-up says where.
2. **The MCP server is Nuclear's manual.** Short, compact files packaged with the server (an index, the work cycle,
   the architecture of each platform, the rules of each kind, what each dialect changes) are read on demand, only
   the part a step needs. Each file names the documents it comes from; a check fails when a source changed, a link
   is missing or a file passes its size.
3. **A few tools are always visible**: the index of capabilities, the start of a build (a plan, the architecture and
   the exact calls of each step), the manual, the rules of the kinds a step writes, the check and the tests. Every
   other tool (the generators, the command line, the dependencies, the workspace, the specs, the teams...) is found
   with `tool_finder` and run with `tool_run`.
4. **The agent asks first.** When the user did not ask for Nuclear, the agent asks whether to use it; the tools that
   write refuse until a plan exists.
5. **Search is added only when it is measured better** than the index of flat files (recall on a set of real
   requests); otherwise the manual is flat files only.

## Options considered
1. Keep the Smart Graph and shrink the answers: the model, the store and the service stay on every machine, and its
   retrieval kept missing.
2. A tool per capability, all visible: the catalogue itself is a large part of every turn.
3. A manual of flat files read on demand, a small core of tools and the rest found by name.

## Consequences
- Positive: nothing runs at login for the agents but Nuclear Chat; no model and no vector store to download; the
  AI archive builds for an Intel Mac; an agent reads only what its step needs.
- Measured (point 5): on 90 real requests a small model reading the manual's index found the right page in the
  first three every time; a BM25 index 62%, SQLite FTS5 60%. The manual is flat files only.
- Negative: what the graph searched by meaning is now found by the index and the terms of the manual; the local
  agents come back only with the Developer brought back from the archive.

## References
- Amends: ADR-platform-0003 (points 1 and 3 and the rules about the graph), ADR-platform-0013 (the Smart Graph
  does not stay), ADR-platform-0014 (the knowledge base's rows become the manual), ADR-platform-0018 (no model).
- Replaces: ADR-installer-0004.
