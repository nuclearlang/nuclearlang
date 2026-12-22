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

- **Asynchronous calls are threads.** A call of an asynchronous function that is not awaited runs on its own
  thread, and so does a generator. It is correct and uses every core, and it does not scale to thousands of calls
  at once; two calls nobody awaits print in the order the system runs them. Phase 4 replaces it with tasks.
- **A literal passed as an argument where an exact number goes** takes its value from the `double` (its shortest
  text), exact for up to 15 significant digits. A literal in a typed variable, a typed list or an operator is the
  exact value of its text. The fix needs the type of the parameter where the argument is evaluated.
- **The rules of types are not checked before a run.** The interpreter runs what the parser accepts; an error
  that `nuclear check` reports (a name nothing defines, a target's name on a base type) appears here only when
  its line runs, with the interpreter's own message. The check of the compiler is to run first, from its crate.
- **`use` of a file** loads it; a module of a library (`use path{ a }` of a type definition) is not run.

## Untested

- macOS and Windows: only Linux x86_64 has run the tests.
- `DateTime` in a zone with a change of hour at the date tested: the programs avoid it.
- A cascade (`..member`), a static field of a base class, `super.method()` through two levels: written, and no
  program of the suites uses them.

## To decide with the user

- The name of the executable (`nuc`) and whether the `nuclear` command gets `nuclear run <file.nuc>` over it.
- Whether the interpreter in a browser (phase 8) is WebAssembly, as ADR-interpreter-0001 says: proposed, not
  confirmed in so many words.

## Pending

- Speed: variables are found by name in each scope. Resolving each name to a slot once, when the program loads,
  is the first step (`fib(27)`: 0.2 s today).
- A program's arguments (`nuc file.nuc a b`) reach nothing yet: the library has no member that reads them.
- The diagnostics of a run have no position: an uncaught error says its message, not its file and line.
