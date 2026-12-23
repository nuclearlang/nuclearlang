---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [../03-adr/0001-a-native-interpreter-with-everything-built-in.md, backend.md]
---
# The command `nuc` and its console

```sh
nuc                      # the interactive console (in a terminal)
nuc file.nuc [args]      # run a program: its top-level lines, then its `main`
nuc -                    # run the program given on the standard input
nuc run | test | migrate # a project of Synapsis (backend.md, migrations.md)
nuc --version | --help
```

`nuc` comes with NuclearLang: its installers put it on the PATH, beside `nuclear`. Every release also has it alone,
one file to run with nothing installed: `nuc-<os>-<arch>.tar.gz` (`linux`, `macos`; `x86_64`, `aarch64`) and
`nuc-windows-<arch>.zip`, each with its `.sha256`.

With no file and no terminal on its standard input (`echo 'print(1)' | nuc`), `nuc` runs what it reads there, as
`nuc -` does. A program of the standard input is named `<stdin>` in an error. A byte order mark at its start (Windows PowerShell
puts one before what it pipes) is skipped; in a file it is an error, as it is for the compiler.

A run ends with 0, with 1 when an error nobody caught ended it (`Uncaught error: <message>`), with 2 when the
program was not read (a file that is not there, a line the parser refuses: `<file>:<line>: <code> <message>`).

## The console

```
$ nuc
nuc <version> (NuclearLang)
Type help for how the console works; exit or Ctrl-D leaves it.
>>> total = 20
>>> total + 1
21
>>> double(n: int) int = n * 2
>>> double(total)
40
>>> for i in 0..2
...   print(i * total)
...
0
20
```

- **An entry is Nuclear**, with the rules of a file's top level: a line, a declaration, a `use`. It runs when
  Enter is pressed.
- **An expression shows its value**: as `print` writes it, a text between quotes. `null` shows nothing; an
  assignment and a declaration show nothing.
- **A block ends with an empty line.** A line that opens one (a function or a class with its body below, `if`,
  `for`, `while`, `try`, `match`) or that is not finished (an open bracket, an operator at its end) is followed by
  the prompt `...`: its lines are written with their indentation, and an empty line runs the entry.
- **The session keeps what its entries made**: variables, functions, classes. A declaration written again
  replaces the one before; an object made from a class keeps the class it was made from.
- **`use "file"`** loads a file from the folder the console was opened in: what it declares, and its top-level
  lines, which run.
- **An error ends the entry, not the session**: its message is shown (`<console>:<line>: <code> <message>` for
  a line the parser refuses) and the prompt comes back.

| Typed | Does |
|---|---|
| `help` | says how the console works |
| `exit`, `quit`, Ctrl-D on an empty prompt | leave, with 0 |
| Ctrl-C while writing | drops the entry |
| Ctrl-C while code runs | stops it at its next loop turn or call, with the error `interrupted`; a second one, when nothing answered the first, ends the console with 130 |
| ↑ ↓ | the entries before, also of earlier sessions |

The entries are kept in `nuc_history`, in the state folder of NuclearLang on the machine
(`$XDG_STATE_HOME/nuclearlang/`, else `~/.local/state/nuclearlang/`; `%APPDATA%\nuclearlang\` on Windows).

The console is not in the WebAssembly build: there `nuc` needs a file or a program on its standard input.
