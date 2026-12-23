---
status: accepted
owner: Julian Molina
updated: 2026-12-22
related: [../../README.md, ../../../../../nuclear-interpreter/docs/07-reference/console.md]
---
# Nuclear Playground

1. Open it: the **PLAY** tool of the Nuclear workspace (`Ctrl+Alt+I`), or *Nuclear: Open Nuclear Playground*.
2. Write Nuclear on the left, or pick one of the **Examples**.
3. Press **Run** (`Ctrl+Enter`). What the code prints appears on the right; an error is shown in red, and the line
   at the bottom says how the run ended and how long it took.
4. **Stop** ends a run that does not finish. **Clear** empties the output.

Your code is kept: it is there the next time you open the page.

## The interactive console

**Console** opens `nuc` in a terminal: each line runs when you press Enter and the value of an expression is shown,
as in other languages' consoles.

```
>>> total = 20
>>> total + 1
21
>>> double(n: int) int = n * 2
>>> double(total)
40
```

A line that opens a block (a function, `if`, `for`) waits for its lines: indent them and end with an empty line.
`help` says the rest; `exit` or `Ctrl+D` leaves.

## In a terminal, without the editor

```sh
nuc                  # the console
nuc file.nuc         # run a file
echo 'print(1)' | nuc
```

## If it says the interpreter is not on this machine

`nuc` comes with NuclearLang since 0.106.0. Run `nuclear update` in a terminal, then press Run again.
