---
id: interpreter
title: "nuc, the interpreter: run a few lines or a .nuc file with no project and no build; its interactive console"
budget: 1900
---
# `nuc`, the interpreter

`nuc` runs Nuclear directly: no project, no dialect, no `build/`. It comes with NuclearLang, beside `nuclear`.

```sh
nuc file.nuc              # run a file: its top-level lines, then its main
echo 'print(6 * 7)' | nuc # run the program of the standard input (also: nuc -)
nuc                       # in a terminal: the interactive console
```

Use it to try the language: check what an expression gives, run an algorithm, show the user a rule of the syntax
with its output. The base language and its standard library run there as they do built for a target.

**A product is not made with it.** A backend, a mobile or a web app is made, checked, tested and run with its plan
(`start_build`, `check`, `test`, `project_run`): `nuc` has no mobile platform, and it does not run the type checks
of `check` first, so an error `check` would name appears there only when its line runs.

## How a run ends

| Exit | Means |
|---|---|
| 0 | it ran |
| 1 | an error nobody caught: `Uncaught error: <message>` |
| 2 | not read: a missing file, or a line the parser refuses (`<file>:<line>: <code> <message>`) |

## The console, for the user

Each entry runs at Enter and an expression shows its value. A line that opens a block (a function, `if`, `for`)
waits for its indented lines and an empty line. What an entry declares stays for the next ones. `help`, `exit`.
It needs a terminal: an agent runs a file or the standard input instead. A release also has `nuc` alone (`nuc-<os>-<arch>`), to try with nothing installed. In VS Code, the tool **Nuclear
Playground** (`Ctrl+Alt+I`) teaches the language with exercises and tests, runs code on a page and opens the console.
