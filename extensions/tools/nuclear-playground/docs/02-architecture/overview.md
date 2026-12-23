---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [../../AGENTS.md, tutorial.md, ../../../../../nuclear-interpreter/docs/07-reference/console.md]
---
# How the code reaches the interpreter

```
the strip's PLAY tool / nuclear.playground.open
        ▼
PlaygroundPanel.show ──► the page: ready ──► state { code, running, folder, at, progress }
        │
   Run (Ctrl+Enter in free play, Ctrl+Shift+Enter in a lesson): { run, code }
        ▼
start(code, folder, on)            run.ts: spawn `nuc -`, the code on its standard input
        │  stdout / stderr, as they come  ──► { out, stream, text }  ──► the output, stderr in the error colour
        ▼
done { code, ms, stopped, truncated, missing }  ──► the status line
```

The tutorial (the list of lessons, **Test**, the verdicts) is in [tutorial.md](tutorial.md).

- **The code** of free play is kept in the extension's global state (`nuclear.playground.code`) at each change, so it is there
  in the next session and in another window. The first time it is the example `hello`.
- **The folder** a run starts in is the last project's root, else the first folder of the window, else the home:
  a `use "file"` reads from there. The page shows it.
- **A run belongs to the extension**, not to the page: hiding the page leaves it running, a page drawn again
  (the language changed) gets what was printed so far; closing the page stops it. One run or one judging at a time.
- **Stop** kills the process. A run that prints more than `MAX_OUTPUT` (1,000,000 characters) is stopped and the
  page says so: a loop that prints for ever does not fill the editor's memory.
- **No interpreter** (`spawn` fails with `ENOENT`): `done.missing`, and the page says to run `nuclear update`.
- **The console** (`nuclear.playground.console`, the page's button): a terminal named `nuc` in the same folder,
  with the tools' PATH, where `nuc` is typed; the one already open is shown again.

## The page

Plain HTML under a strict Content-Security-Policy (one script, by nonce). The editor is a `<textarea>` with
transparent text over a `<pre>` that holds the same text coloured by `highlight` (same font, padding and scroll), so
the caret, the selection and the undo are the browser's. Tab indents two spaces, Shift+Tab takes them back, Enter
keeps the line's indentation; Escape then Tab leaves the editor. What a program prints is appended as text nodes.

## The examples

`EXAMPLES` of `run.ts`, offered in free play: short programs, one idea each (values and functions, lists and maps,
texts, functions as values, enums and `match`, interfaces, values that may be missing, a class, errors as values,
asynchronous code). Their names and the comment the page puts above each are texts of the page, in its language (`example.<id>`,
`note.<id>` of `l10n.ts`); the code itself is English; the test runs each in
the interpreter and compares what it prints.
