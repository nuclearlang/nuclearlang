---
status: accepted
date: 2026-12-22
deciders: Julian Molina
---
# ADR-0001: A native interpreter, its own executable, with everything built in

## Context and problem
Nuclear runs only after it is built into another technology. The user asked for a small native interpreter that
reads Nuclear and Synapsis directly, as a separate executable like Python's, in a project of its own.

## Decision
**Its own project and executable.** `nuclear-interpreter/`, the crate `nuclear-interpreter`, the binary `nuc`.

**Everything is built in.** The interpreter includes every feature Nuclear offers except the mobile platform: the
base language, the standard library, files, an HTTP server in the style of Deno's (one `serve` with a handler from
a request to a response), the databases SQLite, PostgreSQL and MySQL, and Synapsis: the backend kinds (the ORM,
repositories, use cases, controllers, events), MCP servers, agents and graphs, and the web platform. None of them
is a library or a framework the user installs: the interpreter interprets all of it. The runtime packages of the
dialects are not used.

**Rust's rules are the design.** Ownership, references, borrowing and lifetimes are mandatory for the interpreter:
no garbage collector, no global lock, no `unsafe`; a value has one owner and the evaluator borrows; the program is
parsed once and borrowed for a lifetime; what is shared is counted (`Arc`) and what is shared and changed is
locked; every value can cross threads (`Send + Sync`), so work runs on every core as Rust's threads do. These are
rules of how the interpreter is made: the `.nuc` a user writes does not change (ADR-platform-0014).

**Web in the browser** runs the same interpreter compiled to WebAssembly; the interpreter renders the views
itself, with no UI library.

## Options considered
1. Run the output of a dialect with its runtime bundled: not an interpreter, and it keeps the other technology.
2. Bind the existing frameworks from Rust: "built in" would be false and the binary would need their runtimes.
3. Make ownership and borrowing rules of the language: it breaks every existing program (ADR-platform-0014).

## Consequences
- Positive: one binary runs Nuclear on a fresh machine (root rules 14 and 18).
- Negative: every kind has a third implementation that must answer as the two runtimes do; only parity tests
  against the same examples guard it. The interpreter is about as large as the transpiler.

## References
- ADR-platform-0014 (stability and parity), ADR-platform-0018 (standalone).
