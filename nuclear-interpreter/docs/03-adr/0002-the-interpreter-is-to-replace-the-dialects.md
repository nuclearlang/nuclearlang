---
status: accepted
date: 2026-12-22
deciders: Julian Molina
---
# ADR-0002: The interpreter is to replace the dialects; its model of execution is Rust's

## Context and problem
Nuclear is a transpiler today: every feature exists because a dialect writes it for another technology. The user
decided where the interpreter goes, and asked which model runs a program: an event loop, a lock around the
interpreter, or Rust's.

## Decision
**The goal.** In the future the interpreter replaces the dialects: Nuclear goes from a transpiler to a language of
its own, free of any dependency. Until then both live together and the same `.nuc` means the same in both
(ADR-platform-0014).

**The interpreter may go first.** A part of the library the interpreter needs and no dialect has is added here,
in Nuclear's rules (one name per operation, named arguments with `=`, properties for cheap queries), and
documented in this project's reference until the language's reference takes it. The first one is `Http`.

**The HTTP server follows Deno's**: one function, `Http.serve`, that takes a handler from a `Request` to a
`Response`; the server underneath is Rust's (`hyper` over `tokio`), as Deno's is. `Request`, `Response` and
`Server` are written in Nuclear (`library/http.nuc`).

**Rust's model of execution.** No event loop of one thread and no lock around the interpreter. The program's code
runs on real threads, on every core; values are `Send + Sync`, what is shared is counted, what is shared and
changed has its own lock. `~f()` runs on the calling thread; a call nobody awaits yet is a thread that `~` joins.
The network is read by an asynchronous reactor, and each request is handed to a thread that runs the handler.

**WebAssembly.** The same interpreter builds for WebAssembly (WASI), so that it can run in a browser later.
There are no threads there: a call nobody awaits runs at once and a generator runs to its end; the network is not
built.

**The command.** The executable is `nuc`; `nuclear run <file.nuc>` runs it once the installer ships it.

## Options considered
1. An event loop of one thread: one core, and a second model beside Rust's.
2. A lock around the interpreter: threads that never run at the same time.
3. Every evaluation as an asynchronous task: the evaluator becomes a tree of boxed futures; slower in every line
   to help only programs with thousands of calls waiting at once.

## Consequences
- Positive: handlers run in parallel; the evaluator stays a plain recursive function.
- Negative: the requests answered at the same time are as many as the threads of the pool, not tens of thousands.
  A program that shares a variable between two calls running together sees them in the order the system runs
  them.

## References
- ADR-interpreter-0001.
