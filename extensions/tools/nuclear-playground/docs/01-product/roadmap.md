---
status: accepted
owner: Julian Molina
updated: 2026-12-22
related: [../02-architecture/overview.md, ../../../../../nuclear-interpreter/docs/01-product/roadmap.md]
---
# Roadmap of Nuclear Playground

- Never yet opened in a live VS Code. The engine is tested (`test/playground.test.ts`, the examples by the real
  interpreter) and the page was drawn in a browser with a fake host (the code's colours over the text, a run, a
  failed run, a machine without `nuc`). To check in the editor: the tool in the strip and its key, the code kept
  after the editor is closed, Stop on a loop, the console's terminal.
- The editor of the page is a text area with colours: no completion, no diagnostics while writing. An error is
  seen when the code runs.
- A program that reads its standard input gets none: the code itself is given there.
- A run has no arguments and no environment of a project (`.env`).
- "Run this file in the interpreter" from a `.nuc` open in the editor.
- Android Studio / IntelliJ parity.
