---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [../../README.md, ../../../../../nuclear-interpreter/docs/07-reference/console.md]
---
# Nuclear Playground

Open it: the **PLAY** tool of the Nuclear workspace (`Ctrl+Alt+I`), or *Nuclear: Open Nuclear Playground*.

## The tutorial

The first time, the page opens the first exercise. The list on the left is the whole course, in order: variables,
functions, conditions, loops, texts, lists, maps, classes, enums, errors as values, asynchronous code, and three
challenges at the end.

1. Read the lesson on the right: it explains one rule of Nuclear and says what to do.
2. Change the code in the middle. It starts as code that is not right yet.
3. Press **Test** (`Ctrl+Enter`). Each test shows what it calls (**Input**), what it expects (**Expected**) and
   what your code gave (**Your result**); what your code printed and an error are shown too. A hidden test only
   says whether it passed.
4. When every test passes the exercise gets its mark in the list: press **Next exercise**.

- **Hint** shows a clue. **Solution** puts a solution in the editor, and **Start again** the code the exercise began
  with: `Ctrl+Z` brings your code back after either.
- **Run** (`Ctrl+Shift+Enter`) runs your code as it is and shows what it prints in **Output**, with no test: add a
  `print` to look at a value.
- A test that takes more than 5 seconds is stopped: look for a loop that never ends.
- You can open any exercise, in any order. Your code of each one and what you solved are kept.

## Free play

**Free play**, at the top of the list: any code, with no exercise.

1. Write Nuclear, or pick one of the **Examples**.
2. Press **Run** (`Ctrl+Enter`). What the code prints appears on the right; an error is shown in red, and the line
   at the bottom says how the run ended and how long it took.
3. **Stop** ends a run that does not finish. **Clear** empties the output.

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

`nuc` comes with NuclearLang since 0.106.0. Run `nuclear update` in a terminal, then try again.
