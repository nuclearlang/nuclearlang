---
status: accepted
owner: Julian Molina
updated: 2026-12-22
related: [../03-adr/0001-a-native-interpreter-with-everything-built-in.md]
---
# Architecture

```
.nuc ──nuclear-syntax::parse──▶ File (AST) ──Program::load──▶ Program ──Interp::run──▶ output
```

## Lifetimes

- The program lives as long as the process: `main.rs` parses each file once and gives it away for good
  (`Box::leak`), so every thread borrows it as `&'static`. `Program` (`src/program.rs`) holds only references
  into the files (functions, classes, enums by name). Nothing of the AST is cloned.
- A call's locals live in a `Scope`, dropped when the call returns. A lambda that outlives its call keeps the
  scopes it captured alive by count (`Arc`), as a `move` closure owns what it takes; this is why a scope's
  variables are behind a lock and the evaluator takes `&Env`.
- The embedded library (`LIBRARY` in `src/lib.rs`) is loaded before the program. Its code calls its own
  functions whatever the program declares under the same name, and never sees the program's top-level variables.

## Values (`src/value.rs`)

`Value` is an enum, `Send + Sync`, cheap to clone:

- by value: `Null`, `Bool`, `Int(i64)`, `Double(f64)`;
- shared and never changed: `Str(Arc<str>)`, functions, enum items;
- shared and changed, as the language says a list, a map, a set and an object are: `Arc<RwLock<..>>`. A lock is
  held only inside one operation of the library, never across a call into the program, so no program can
  deadlock the interpreter.

`display` is the one place that decides how a value prints (`library.md` §12).

## The evaluator (`src/interp.rs`)

- `Interp` borrows the program; `eval(&self, &'static Expr, &Env) -> Result<Value, Flow>`.
- `Flow` is what leaves a block early: `Return`, `Break`, `Continue`, `Throw`, and `Short` (a `?.` met null: the
  rest of its chain is skipped). A `throw` is an `Err`, caught by `try`; the interpreter never panics for a
  program's error.
- Calls nest up to `MAX_DEPTH`; beyond it the program gets an error it can catch. Every thread that runs the
  program reserves the stack that depth needs (`STACK`).
- A declared type that is `double` turns an `int` into a `double` where a value is bound (a typed variable, a
  parameter, a field, a returned value): the one place the static type changes a value.
- A function returning `Result` propagates an `Err` from a plain binding (`x = f()`), as the language says.

## The library (`src/library/`)

One file per area of `library.md`. A member is found by the receiver's runtime value: `property(value, name)`
for a property, `method(value, name, args)` for a call, `static_call` for an object of the library (`Math`,
`Files`). The names are Nuclear's only. The helpers and `EventEmitter` are not Rust: they are their Nuclear
sources, embedded.

## The network (`src/library/http.rs`)

`Http.serve` binds the port at once (a busy port is an error the program catches), then a task of the `tokio`
runtime accepts connections and `hyper` reads each request. The handler is the program's code: it runs with
`spawn_blocking`, on a thread with the stack the program's calls need, never on the reactor. `Request`, `Response`
and `Server` are classes written in Nuclear (`library/http.nuc`); the Rust side builds a `Request` and reads the
fields of the `Response`. A program ends when `main` has ended and every server has stopped. The module is not
built for WebAssembly.

## The framework (`src/synapsis/`)

Synapsis is a part of the evaluator, reached at five points of `src/interp.rs`: a call of a facade's alias, a
`@transactional` method, the query of a repository's method (the variable `$query` of its call), a word nothing
else defines (`inject`, `publish`, a query word) and an object just built (a model's rules). `Interp.app` holds
what an app keeps: one instance per kind, the database, the routes. The transaction of a thread and the events it
holds until its commit are that thread's own (`thread_local`), so no lock is held while the program's code runs.
What the framework has in Nuclear (errors, `Page`, `Query`, the connections) is `library/backend.nuc`.

## Threads

Every value crosses threads. `~f()` runs the call to its end on the calling thread; an asynchronous call nobody
awaits yet runs on its own thread and is a `Future` that `~` joins; a generator runs on its own thread and hands
over one value each time it is asked. The asynchronous runtime, the HTTP server and the databases (spec 001,
phases 4 and 5) replace the thread per call with tasks on every core.
