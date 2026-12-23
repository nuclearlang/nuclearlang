---
status: accepted
owner: Julian Molina
updated: 2026-12-22
related: [../04-specs/001-the-interpreter/tasks.md]
---
# Roadmap

The phases and their state are in [spec 001](../04-specs/001-the-interpreter/tasks.md). This file holds what is
known inside and around them.

## Half done

- **A thread per call nobody awaits and per generator** (ADR-interpreter-0002): it uses every core and does not
  scale to thousands of calls waiting at once; a pool of threads for them is the next step.
- **`Http`** gives a program the server only. The client that the HTTP repositories call with (HTTP and HTTPS, the
  public authorities compiled in) has no member of `Http` yet (`Http.fetch`): its form is to decide with the AI
  providers. A server over HTTPS, HTTP/2 and bodies read in parts are not there; the WebSocket is the app's only. A request's body is at most 16 MB.
- **WebAssembly** is a WASI module (`wasm32-wasip1`) run under Node's WASI by `wasm-check.sh`. In a browser it
  needs a WASI layer and the page that loads it (phase 8). Without threads, two calls awaited together run one
  after the other (`tests/wasm-pending.txt`) and a generator that never ends does not return.
- **A literal passed as an argument where an exact number goes** takes its value from the `double` (its shortest
  text), exact for up to 15 significant digits. A literal in a typed variable, a typed list or an operator is the
  exact value of its text. The fix needs the type of the parameter where the argument is evaluated.
- **The rules of types are not checked before a run.** The interpreter runs what the parser accepts; an error
  that `nuclear check` reports (a name nothing defines, a target's name on a base type) appears here only when
  its line runs, with the interpreter's own message. The check of the compiler is to run first, from its crate.
- **The backend platform** ([backend.md](../07-reference/backend.md)). Left of phase 5:
  - Kafka and telemetry. The cache has one connection to its Redis: the calls of an app wait for each other there.
    `NUC_REDIS` is not set by `cargo test`: the cache is checked only by `db-check.sh`.
  - `tools`, `agent`, `graph`, `state` and `mcp` are phases 6 and 7.
  - A call nobody awaits inside `@transactional` runs on another thread and waits for the transaction to end.
- **The console** ([console.md](../07-reference/console.md)). An entry that declares makes the program again and
  the one before is never freed: a session of thousands of declarations grows. An entry has no completion of names
  and no colours. Ctrl-C stops code at a loop turn or a call: a call that waits (`delay`, a socket) ends first.
  An entry that starts with a class's name and a bracket (`Point(1, 2).sum()`) is a declaration by the language's
  rule, as in a file: its value is asked with a variable or `print`.
- **`use` of a file** loads it; a module of a library (`use path{ a }` of a type definition) is not run.

## Untested

- macOS and Windows: only Linux x86_64 has run the tests and the console (`console-check.sh`). The workflow
  `interpreter` builds `nuc` for the six systems of a release; on five (Linux x86_64 and ARM64, macOS Intel and
  Apple silicon, Windows x64) it runs a program and `store_api`'s tests. The console's keys on Windows and macOS
  have not been tried.
- `DateTime` in a zone with a change of hour at the date tested: the programs avoid it.
- The backend: `@oneToOne`, a key that is a generated `string`, `@updated`, `between`, `oneOf`, `like` and a
  second level of `relations` on `@manyToOne` are written and no example uses them. The checks of the platform that
  compare the targets (`database-check`, `app-check`) have not run against the interpreter.
  `sslmode=verify-full` with the public authorities (a server on the internet) has only been seen to refuse.
- A cascade (`..member`), a static field of a base class, `super.method()` through two levels: written, and no
  program of the suites uses them.

## To decide with the user

- Nothing open.

## Pending

- `nuclear run <file.nuc>` over `nuc` (decided, ADR-interpreter-0002): the installer ships the executable; the
  command of the CLI is left.
- `Http` in the language's reference (`library.md`) and in the dialects, or only here until they are replaced.

- Speed: variables are found by name in each scope. Resolving each name to a slot once, when the program loads,
  is the first step (`fib(27)`: 0.2 s today).
- A program's arguments (`nuc file.nuc a b`) reach nothing yet: the library has no member that reads them.
- The diagnostics of a run have no position: an uncaught error says its message, not its file and line.
