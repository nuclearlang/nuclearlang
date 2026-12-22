---
status: accepted
owner: Julian Molina
updated: 2026-12-22
related: []
---
# Decisions of the interpreter

Cited `ADR-interpreter-NNNN`.

| ADR | Decision |
|---|---|
| [0001](0001-a-native-interpreter-with-everything-built-in.md) | A native interpreter, its own executable, with everything built in; Rust's rules are its design |
| [0002](0002-the-interpreter-is-to-replace-the-dialects.md) | The interpreter is to replace the dialects; it may add to the library first (`Http`, in the style of Deno's); threads on every core, no event loop and no global lock; it builds for WebAssembly |
