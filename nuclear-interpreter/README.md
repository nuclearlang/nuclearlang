# The interpreter of NuclearLang

`nuc` runs a `.nuc` file directly, as `python` runs a `.py`. The language, its standard library and Synapsis are
inside one executable: nothing else is installed.

## Why it exists

A Nuclear program is built today into the code of another technology, which then needs that technology on the
machine. The interpreter removes the step and the dependency: one binary reads the same `.nuc` and runs it. It
does not replace the transpiler, and the mobile platform is left out.

## How we made it

- Everything is built in, and the design follows Rust's rules of ownership, borrowing, lifetimes and threads
  ([ADR-interpreter-0001](docs/03-adr/0001-a-native-interpreter-with-everything-built-in.md)).
- It is written in Rust and reads programs with the language's own parser.
- It is tested with the language's own program folders: the same output as every target.

## Try it

```sh
cargo run -q -p nuclear-interpreter -- ../nuclearlang/examples/semantics/printing.nuc
# 2.0 3.0 2.0 null
# price 2.0, friend null, ok true
```

## Where to read next

What it runs: [docs/07-reference/features.md](docs/07-reference/features.md). Its state:
[docs/04-specs/001-the-interpreter/tasks.md](docs/04-specs/001-the-interpreter/tasks.md). To change it:
[AGENTS.md](AGENTS.md).
