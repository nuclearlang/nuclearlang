---
status: accepted
owner: Julian Molina
updated: 2026-12-22
related: [../03-adr/0001-a-native-interpreter-with-everything-built-in.md, ../03-adr/0002-the-interpreter-is-to-replace-the-dialects.md]
---
# Vision

**The problem.** To run Nuclear, a machine needs the technology a dialect writes for and its packages. An agent or
a person who only wants to run a script, an API or an MCP server pays for a build and for another runtime.

**What the interpreter is.** One executable, `nuc`, that reads `.nuc` and runs it. The base language, the standard
library and Synapsis (controllers, entities, repositories, use cases, events, MCP servers, agents and graphs, web
apps) are its own parts.

**Where it goes.** In the future the interpreter replaces the dialects: Nuclear stops being a transpiler and is a
language of its own, with no dependency (ADR-interpreter-0002).

**Its users.** Whoever writes Nuclear: agents and the people who work with them.

**What it does not do.**

- It does not change the language: a `.nuc` is the same for the interpreter and for every dialect.
- It does not run the mobile platform.
- It does not run code of a dialect's type definitions (a library of another language).
- It does not replace the transpiler yet: until it runs everything a dialect builds, both live together and the
  same `.nuc` means the same in both.
