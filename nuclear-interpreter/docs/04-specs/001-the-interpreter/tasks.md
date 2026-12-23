---
status: in-progress
owner: Julian Molina
updated: 2026-12-22
related: [requirements.md, ../../07-reference/features.md, ../../01-product/roadmap.md]
---
# Spec 001: tasks

Each phase ends with its tests green, `cargo clippy` clean and its documents written.

- [x] **1. The project**: the folder, the crate, the ADR, this spec, the context files, the list of features.
- [x] **2. The base language** (features A): values, scopes, the evaluator. `examples/conformance` and
  `examples/semantics` pass.
- [x] **3. The standard library and files** (features B and C): the fourteen areas of `library.md`; the helpers
  and `EventEmitter` are the Nuclear sources, embedded. `examples/stdlib`, `examples/scripting` and the helpers'
  own tests pass.
- [x] **4. The HTTP server and WebAssembly** (feature D): `Http.serve` over `hyper` and `tokio`, each request on
  a thread (`tests/http.rs`); the interpreter builds for WASI and runs the program folders there
  (`wasm-check.sh`).
- [ ] **5. The backend platform** (features E). Done, on SQLite, PostgreSQL, MySQL and MariaDB (`db-check.sh`:
  the 18 tests of `store_api` on each, every `sslmode`, and the app served under requests in parallel): `nuc run` and `nuc test` of a project, the kinds
  by their word or their folder in `platform.toml`, injection by type, models and their rules, entities with
  relations, repositories and their queries, exact columns, use cases, `@transactional`, facades, controllers with
  guards and the one error body, listeners and `publish`, tests with `appClient()`. The examples `todos_api`,
  `rick_api` and `store_api` pass their own tests; `tasks_api` passes 7 of 9 (`tests/backend-pending.txt`).
  A pool of connections and TLS to the servers (`sslmode`), checked by `db-check.sh`. Migrations (`nuc migrate`), checked on the four databases (`tests/database.rs`). The app's WebSocket (`src/synapsis/socket.rs`). The limits of the `appConfig`, CORS (`origins`), `@key` written, HTTP repositories (`src/synapsis/remote.rs`), the Redis cache (`src/synapsis/cache.rs`), the contract and the OpenAPI document (`src/synapsis/contract.rs`). Left: `GET /openapi.json`
  ([roadmap](../../01-product/roadmap.md)).
- [ ] **6. MCP** (feature F), checked with the backend's MCP conformance check.
- [ ] **7. AI** (features G).
- [ ] **8. The web platform** (features H): rendering on the server, then the interpreter in WebAssembly.
- [ ] **9. The other plugins** (features I).
- [ ] **10. Delivery**: the installer ships `nuc`; the MCP server's manual, the website and the CHANGELOG say it.
  Done: `nuc` alone is the interactive console ([console.md](../../07-reference/console.md), `console-check.sh`),
  the installers build, link and remove it, the editors have Nuclear Playground over it, the MCP server's manual
  has its page (`interpreter`), the CHANGELOG says it. Left: the archives of the six systems built by a release,
  `nuclear run <file.nuc>`, the website's page.

What is known to be missing inside a finished phase is in the [roadmap](../../01-product/roadmap.md).
