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
- [ ] **5. The backend platform** (features E): the project (`nuclear.toml`, `config.nuc`), the kinds read from
  `platform.toml`, the ORM over SQLite, PostgreSQL and MySQL, migrations, events, tests. Checked against the
  backend's examples: the answers a client sees built for each dialect.
- [ ] **6. MCP** (feature F), checked with the backend's MCP conformance check.
- [ ] **7. AI** (features G).
- [ ] **8. The web platform** (features H): rendering on the server, then the interpreter in WebAssembly.
- [ ] **9. The other plugins** (features I).
- [ ] **10. Delivery**: the installer ships `nuc`; the MCP server's manual, the website and the CHANGELOG say it.

What is known to be missing inside a finished phase is in the [roadmap](../../01-product/roadmap.md).
