# Nuclear Playground

[![extension-vscode](https://github.com/nuclearlang/nuclearlang/actions/workflows/extension-vscode.yml/badge.svg)](https://github.com/nuclearlang/nuclearlang/actions/workflows/extension-vscode.yml)

A place to try Nuclear: write a few lines, press Run, read what they print. No project, no build, no target
language: the code runs in the interpreter that comes with NuclearLang.

## Why

- The first minute with the language needs nothing set up: the examples run as they are.
- An idea is checked in seconds, beside the project you are working on.
- The same interpreter is in your terminal: `nuc` opens its interactive console, `nuc file.nuc` runs a file.

## Try it

```sh
nuc                       # the interactive console: each line runs as you write it
echo 'print(6 * 7)' | nuc # a program on the standard input
```

In VS Code: the **PLAY** tool of the Nuclear workspace (`Ctrl+Alt+I`), or *Nuclear: Open Nuclear Playground*.

## Read next

- [The guide](docs/08-guides/README.md) · [How it works](docs/02-architecture/overview.md)
- [Roadmap](docs/01-product/roadmap.md) · [AGENTS.md](AGENTS.md) to change it
