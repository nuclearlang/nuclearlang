---
status: accepted
owner: Julian Molina
updated: 2026-12-22
related: [../04-specs/001-the-interpreter/tasks.md]
---
# What the interpreter runs

The list approved by the user on 2026-12-22. The rules of each item are its own reference's; this file only names
them. What already runs is said by `tests/parity.rs` and by the spec's `tasks.md`, not here.

## A. The base language (`nuclearlang/docs/07-reference/nuclear-base.md`)

- Indented blocks; functions (one line, a block, default and named arguments); the last line as the value.
- Modules with the constructor in the header, fields, inheritance, interfaces, enums, `$name`.
- The types: `string int double number boolean void`, `bigint bigdouble`, lists, maps, sets, `T?`, unions,
  function types, generics.
- `if` and `match` as values, the ternary, `for`, `while`, ranges, `break`, `continue`, `try`/`catch`/`finally`,
  `throw`.
- `Result<E, T>`: `Ok`, `Err`, propagation, `.ok()`, `.error()`.
- `~` (await), waiting for several, generators.
- Lambdas, block arguments, destructuring, spread, `?.`, `??`, `!`, `in`, interpolation, raw and multi-line
  strings, every operator, equality by value.
- `use`, projects of several files, `nuclear.toml`, `config.nuc`, tests.

## B. The standard library (`nuclearlang/docs/07-reference/library.md`)

Its fourteen sections: `string`, lists, maps, sets, numbers and the exact numbers, `boolean`, `Json`, `Regex`,
`DateTime` and `Duration`, asynchrony, `Bytes`, output and errors, the helpers, and the terminal, files, the
program and events.

## C. Files

The whole of `Files`, in its one form.

## D. The HTTP server

One `serve` with a handler from a request to a response; the controllers of a backend are routes over it.

## E. The backend platform (`nuclear-synapsis-framework/platforms/backend/platform.toml`)

Every kind and decorator of the contract: the project and its configuration, controllers, models and their
validation, use cases, services, aggregates, entities and their relations, repositories, transactions,
migrations, listeners and events, tests. Databases: `sqlite`, `postgres`, `mysql`, `mariadb`.

## F. MCP

The `mcp` kind and its annotations, over the standard input and over HTTP.

## G. AI

`tools`, `agent`, `state`, `graph`; the providers `openai` and `ollama`.

## H. The web platform (`nuclear-synapsis-framework/platforms/web/platform.toml`)

Every kind and decorator of the contract, rendered by the interpreter; in the browser, the interpreter compiled to
WebAssembly.

## I. The other plugins of the backend

`redis`, `kafka`, `websocket`, `events`, `chroma`, `telemetry`.

## Out

The mobile platform; code of a dialect's type definitions.
