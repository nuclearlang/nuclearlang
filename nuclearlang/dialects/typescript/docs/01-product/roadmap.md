---
status: accepted
owner: Julian Molina
updated: 2026-12-21
related: [../02-architecture/nestjs.md, ../02-architecture/react.md, ../05-standards/testing.md]
---
# Roadmap of the `typescript` dialect

The pending work of `typescript` and of its framework dialects `nestjs` and `react`: only what is about how the
output is written in TypeScript. A done item is deleted. What is pending of the backend and web platforms
themselves (their kinds, their runtime packages, their commands) is in each platform's roadmap.

## Half done

- **The library for scripts** (library.md §14): `docs/07-reference/typescript.md` has no equivalences of `Console`,
  `Files`, `Program` and `EventEmitter`. With `react` the first three build and fail in the browser, with no diagnostic.

- **Dates.** A `Date` that a library or a type definition gives is not a `Dates.Local`, so its parts are read in
  UTC until `toLocal()` (`structuredClone` and `postMessage` give a plain `Date` too). `now()`, a function of this
  dialect only, gives a date read in UTC, where the library's `DateTime.now()` is local. A date as a key or in a
  list or a set (`d in dates`, `dates.indexOf(d)`, `Set<DateTime>`) is compared as an object, not as an instant.

## Untested

- **`nestjs` with OpenAI.** Only Ollama ran.
- **The `nestjs` `ilike`.** It is Sequelize's `Op.iLike`, which is PostgreSQL only: with MySQL, MariaDB or SQLite
  it is not case-insensitive everywhere. Only SQLite ran, with `like`.

## Pending

- **A parameter nothing reads is TS6133 under `--noUnusedParameters`** (the flag of `stdlib-check.sh`; no generated
  project sets it): `ignore(a: int, b: int) int = a`, a lambda's `(text) => count += 1`. A lambda's is written `_`.

- **The plugin `mcp` in `nestjs`** ([spec 026](../../../../../docs/04-specs/026-mcp-servers/tasks.md), phase 3, postponed by the user on 2026-12-17; the dialect warns N0305 until then): the same kind and annotations as `fastapi`,
  `synapsis-nest/mcp` over `@modelcontextprotocol/sdk`.

- `tools/defs/typescript/generate.sh` regenerates every package of the dialect and changes ten third-party ones (a `defaults` key appears): `defs/synapsis-nest/0.1.0/` is regenerated alone, by running its `gen.js` line by hand (2026-11-23, which replaced the hand edit of the same day). Wanted: the script writes one package alone, or the `defaults` churn understood and accepted.
- **Each `nuclear migrate` command of a nestjs project prints three `npm notice run` lines** (`npx` in
  `[toolchain]`), found by the backend's app check (2026-11-23).

- **Found building Nuclear Chat's UI (spec 013, 2026-11-18)**, each worked around in `nuclear-chat/ui/` with a
  `shortcut:` comment or a different form:
  - a model declared with its fields in the header (`Texts(lang: string = "en")` plus methods) loses the fields
    (`this.lang` does not exist); written with the field in the body;

- **Telemetry in `nestjs`** (spec 012 of the tree): `[project.plugins.telemetry]`, the OpenTelemetry SDK started
  before Nest is imported, `@traced` on each use case's `exec` from a template like `fastapi`'s
  `usecase_method.tpl`, `@untraced` routes out of the traces (today it is only consumed), `Metric` with named
  attributes (they arrive as one object).
- **The base dialect lists no type definitions.** `dialect.toml` has no `defs` line (python's has
  `defs = ["python@3.14"]`), so `nuclear defs list --dialect typescript` prints nothing and a plain `typescript`
  file gets no automatic imports from TypeScript's library; `typescript@5.9.3` arrives only through `react` and
  `nestjs`. Adding it changes the goldens of `typescript`: a change of its own, with its diff reviewed.
- **Vector stores (Chroma) for LangChain.js**, like the `Chroma` connection of the `fastapi` dialect.
  TODO(human): `frameworks/nestjs/dialect.toml` already has the plugin `chroma` (`chromadb`) and imports `Chroma`
  and `vectorStore` from `synapsis-nest/ai`. What is still missing, or can this item be deleted?
- **Every `nuclear migrate` of a nestjs project compiles the whole project again** (`npx tsc -p tsconfig.json` in
  each `migrate*` line of `[toolchain]`): the database check's 87 migrations take 9–10 minutes per database with
  nestjs, 5–7 with fastapi (2026-11-24). Wanted: `tsc --incremental` (a `.tsbuildinfo` in `build/`), with every
  test set run first (root rule 16).
