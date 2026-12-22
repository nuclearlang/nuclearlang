---
status: in-progress
owner: Julian Molina
updated: 2026-12-22
related: [../../03-adr/0001-a-native-interpreter-with-everything-built-in.md, ../../07-reference/features.md]
---
# Spec 001: the interpreter

1. `nuc <file.nuc> [args]` runs a program; in a project, `nuc run` runs it.
2. It runs every item of [features.md](../../07-reference/features.md), with nothing else installed.
3. A program prints what it prints built for any target: the language's program folders pass unchanged.
4. A Synapsis project that runs today starts with the interpreter without a change to its `.nuc`, and a client
   sees the same answers.
5. The design follows ADR-interpreter-0001: no garbage collector, no global lock, no `unsafe`, values that cross
   threads.
6. The installer ships `nuc`; the MCP server's manual and the website say it.
