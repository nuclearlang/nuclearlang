# The interpreter of NuclearLang

A native program that reads `.nuc` and runs it, as `python` runs a `.py`: the base language, its standard library
and Synapsis (backend, MCP, AI, web) are parts of one executable, `nuc`. A project needs no target language, no
framework and no package manager. The mobile platform is out.

Paths in these documents are relative to this folder (`nuclear-interpreter/`). The rules of the whole tree are in
[the root `AGENTS.md`](../AGENTS.md).

## Stack

- Rust (edition 2024), the crate `nuclear-interpreter` of the tree's workspace: a library (`src/lib.rs`) and the
  binary `nuc` (`src/main.rs`). `#![forbid(unsafe_code)]`.
- It reads programs with the language's own parser (`nuclear-syntax`) and reports with `nuclear-diag`: there is no
  second parser and no second grammar.
- What is already written in Nuclear (`../nuclearlang/library/`, the helpers of
  `../nuclear-synapsis-framework/lodash/`) is embedded and interpreted as a library.

## Commands

```sh
cargo test -p nuclear-interpreter            # the unit tests and the parity suites (tests/parity.rs)
cargo clippy -p nuclear-interpreter --all-targets
cargo run -q -p nuclear-interpreter                         # the interactive console (`nuc` alone, in a terminal)
cargo run -q -p nuclear-interpreter -- <file.nuc> [args]   # run a program: its `main`, or its top-level lines (`-`: the standard input)
cargo run -q -p nuclear-interpreter -- test <folder>        # the tests of a project of Synapsis (`run`: serve it)
cargo run -q -p nuclear-interpreter -- migrate status --project <folder>   # its migrations (make, up, down, status)
nuclear-interpreter/db-check.sh               # PostgreSQL, MySQL, MariaDB and Redis with TLS: the tests of store_api, each sslmode, a client certificate, the migrations, a refused transaction, the pool (needs Docker and openssl)
nuclear-interpreter/console-check.sh          # the console in a pseudo-terminal: values, blocks, Ctrl-C, the history (needs python3)
nuclear-interpreter/wasm-check.sh             # the same program folders with the WebAssembly build (needs node)
PARITY_REPORT=1 cargo test -p nuclear-interpreter --test parity -- --nocapture   # each program of the suites: ok or FAIL
```

## Folders

- `src/value.rs`: a value of a running program and how it prints.
- `src/program.rs`: the declarations of a program, by name.
- `src/interp.rs`: the scopes and the evaluator of statements and expressions.
- `src/lib.rs`: the embedded library written in Nuclear (`LIBRARY`).
- `src/library/`: the standard library, one file per area of `library.md`.
- `src/synapsis/`: the framework: the kinds and their instances (`mod.rs`), models (`model.rs`), entities and
  repositories (`entity.rs`), the databases (`db.rs`: SQLite, PostgreSQL, MySQL), the tables as data and their SQL (`schema.rs`), `nuc migrate`
  (`migrate.rs`), the routes and the test client (`web.rs`), the app's WebSocket (`socket.rs`), the HTTP
  repositories (`remote.rs`), the Redis cache (`cache.rs`), the project's contract and OpenAPI
  document (`contract.rs`, made by the language's crate with no dialect).
- `library/`: what the interpreter has written in Nuclear (`http.nuc`; `backend.nuc`: the errors, the conditions of
  a query, the connections and the guards of a backend; `migrations.nuc`: the steps of a migration).
- `src/main.rs`: the command `nuc`. `src/console.rs`: a session of the console (an entry parsed and run in the
  program the entries before made). `src/terminal.rs`: the console in a terminal (the line, the history, Ctrl-C).
- `tests/cli.rs`: how a run of `nuc` ends, a program on the standard input.
- `tests/backend.rs`: the backend examples of Synapsis run their own tests, and one is served over a socket
  (HTTP and its WebSocket);
  `tests/backend-pending.txt` names the tests that do not pass yet.
- `tests/database.rs`: a project's entities change and `nuc migrate` keeps the rows; two transactions that lock each
  other both end well (`NUC_DATABASE`: on a server, as `db-check.sh` runs it).
- `tests/cache.rs`: the Redis cache on the server `NUC_REDIS` names (`db-check.sh` starts one).
- `tests/parity.rs`: the language's program folders and the helpers' tests, run here against their expected output; `tests/pending.txt`
  names the programs that do not pass yet.
- `pub/`: the package `nuclearlang` of pub.dev, written in Nuclear (dialect `dart`): it downloads the released `nuc`,
  checks its SHA-256 and runs it. `pub/publish.sh <folder>` makes and checks it after a release; the job
  `pub-nuclearlang` of `release.yml` runs it and publishes.
- `docs/`: this project's documents (the table below).

## Rules

1. **Everything is built in** (ADR-interpreter-0001). No feature of the language, the library or Synapsis asks
   the user for a program, a package or a framework. A Rust crate is compiled into the binary and never seen.
2. **The same Nuclear means the same** (root rule 16). A program prints here what it prints built for every
   target: the language's program folders (`examples/stdlib`, `semantics`, `conformance`,
   `scripting`) and the helpers are this project's tests. The interpreter never adds, removes or changes a rule
   of the language; `.nuc` is not written differently for it.
3. **Rust's rules are the design** (ADR-interpreter-0001): no garbage collector, no global lock, no `unsafe`.
   A value has one owner; the evaluator borrows the program, which is parsed once and never cloned; what
   is shared is `Arc`, what is shared and changed is behind a lock; every value is `Send + Sync`.
4. **A Nuclear error is a Rust `Err`**, never a panic: `throw` is `Err(Flow::Throw)`. A panic of the interpreter
   is a bug.
5. **A kind is read from its platform's contract** (`platform.toml`); no second list of kinds or decorators.
6. **No name of a target language** in the code, the messages or the documents of this project.
7. **A part of the library that only the interpreter has** is written in Nuclear's rules and documented in
   `docs/07-reference/` here (ADR-interpreter-0002).
8. `tests/pending.txt` and `tests/backend-pending.txt` only shrink: a program that passes is removed from it (the test fails when a listed
   program passes).

## Documents

| Read | When |
|---|---|
| [docs/00-context/vision.md](docs/00-context/vision.md) | You need what the interpreter is for and what it does not do |
| [docs/01-product/roadmap.md](docs/01-product/roadmap.md) | You look for what is half done, pending or to decide |
| [docs/02-architecture/overview.md](docs/02-architecture/overview.md) | You change the evaluator: values, ownership, the environment, control flow, where a library member lives |
| [docs/03-adr/README.md](docs/03-adr/README.md) | You need why everything is built in, why Rust's rules are the design, where the interpreter goes (it is to replace the dialects) |
| [docs/07-reference/console.md](docs/07-reference/console.md) | You use or change the command `nuc`, the interactive console, a program on the standard input |
| [docs/07-reference/http.md](docs/07-reference/http.md) | You use or change `Http.serve`, `Request`, `Response`, `Server` |
| [docs/07-reference/backend.md](docs/07-reference/backend.md) | You run a backend project (`nuc run`, `nuc test`), or need what is built in and how its database is kept |
| [docs/07-reference/migrations.md](docs/07-reference/migrations.md) | You use or change `nuc migrate`, or read a migration's file |
| [docs/04-specs/001-the-interpreter/](docs/04-specs/001-the-interpreter/tasks.md) | You continue the work: the phases and their state |
| [docs/07-reference/features.md](docs/07-reference/features.md) | You need the list of what the interpreter must run |

Elsewhere: how `nuc` reaches a machine ([the installers](../installer/AGENTS.md)), the editors' tool that runs it
([Nuclear Playground](../extensions/tools/nuclear-playground/AGENTS.md)), the rules of the language ([nuclearlang](../nuclearlang/AGENTS.md)), the platforms
([Synapsis](../nuclear-synapsis-framework/AGENTS.md)).
