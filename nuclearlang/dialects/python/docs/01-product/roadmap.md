---
status: accepted
owner: Julian Molina
updated: 2026-12-17
related: [../02-architecture/fastapi.md, ../05-standards/testing.md]
---
# Roadmap of the `python` dialect

The pending work of `python` and of its framework dialect `fastapi`: only what is about how the output is written
in Python. A done item is deleted. What is pending of the backend platform itself (its kinds, its runtime
package, its commands) is in that platform's roadmap.

## Dates

- **A local date and one in UTC inside a list, a map or a set** (`[a] == [b]`, `a in dates`, a key) are compared by
  Python itself, for which a date without a zone is never equal to one with it. Alone they are the same instant
  (`a == b`, `difference`, `isBefore`, `isAfter`: `_at`, `_same_moment`).

## Half done

- **The library for scripts** (library.md §14): `docs/07-reference/python.md` has no equivalences of `Console`, `Files`,
  `Program` and `EventEmitter`. An asynchronous listener of an `EventEmitter` is never awaited, so it does not run.

## Untested

- **`fastapi` against real services.** Not run: Postgres (asyncpg), MySQL (aiomysql), Redis, Kafka (`listener` /
  `publish` need a broker), OpenAI, the `Chroma` connection.
- **Python 3.12 and 3.13.** Only 3.14 is installed; the generated code targets 3.12+.

## Pending

- **The plugin `mcp` in `fastapi`** ([spec 026](../../../../../docs/04-specs/026-mcp-servers/tasks.md)): `@import`, SSE, and the
  ported FastMCP tests (phase 2 rows).

- **`throw Error("...")` does not raise in `fastapi`.** `Error` is the runtime's `AppError`, a value for `Err`, not
  a Python exception: a `throw` fails with "exceptions must derive from BaseException". The user decided on
  2026-12-17 that code returns an `Err` (a tool, a hook, a use case); wanted: N-code for a `throw` of `Error` in
  `fastapi`, or `AppError` raised with its status.
- **`fastapi` has no `[toolchain] analyze`.** `nuclear analyze` in a fastapi project answers "the fastapi dialect
  has no toolchain.analyze" (found in the Nuclear Developer, archived in the branch `archive/smart-graph`). The `AGENTS.md` that
  `nuclear agent init` writes tells every agent to run it after `nuclear check`.
- **A map field of a graph's state gets no default.** `frameworks/fastapi/templates/state_field.tpl` gives one to
  lists, texts, numbers and booleans; the emitter's `tinfo` has no `map` flag. `strategy: <string, string>` in the
  Developer's `PieceState` (archived: `components/developer/ai/states/piece_state.nuc`) is
  written with `= {}` by hand. Generic fix: `tinfo.map` in `nuclearlang/crates/nuclear-transpile/src/emit.rs` and
  the template, for both backend dialects.
- **Found writing Nuclear Chat's service (spec 013, 2026-11-18):**
  - a controller method named like a route decorator (`post`, `get`) hides the decorator in the class body: the
    module fails to import (`TypeError: post() missing 3 required positional arguments`) and `nuclear check` says
    nothing. Wanted: N-code, or the decorators imported under names no method takes.
- **A member of the library on a value typed `any` is written wrong** (found 2026-11-19 and 20): `.length` stays `.length` (`file.content.length` of an httpx answer failed: `'bytes' object has no attribute 'length'`), and `.join()` on a field `worker:
  any` holding a `Thread` became `"".join(map(str, self.worker))` and failed at run time;
  `nuclear check` said nothing. Typing the field (`worker: Thread?`) gives `worker.join()`. Wanted: a member of the
  library is not assumed on `any` (the call is left as written), or an N-code.
- **A lambda inside a `map` captures the item late** (found 2026-11-24, spec 025): `(0..24).map((n) =>
  Thread(target = () => mark("c${n}")))` is written as `[Thread(target=lambda: mark(f"c{n}")) for n in range(0, 24)]`,
  and every lambda sees the last `n` (Python's comprehension binds late); in TypeScript and Dart each call has its own
  `n`. `nuclear check` says nothing. Wanted: the item bound per call (`lambda n=n:` or a helper function), and a case
  in `examples/semantics`.
- **Logs with call sites for Python.** `fastapi` has no `[call_site]` section (the `flutter` and `react` dialects
  have `[call_site.Log]`).
