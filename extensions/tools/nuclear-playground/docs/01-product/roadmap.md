---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [../02-architecture/overview.md, ../../../../../nuclear-interpreter/docs/01-product/roadmap.md]
---
# Roadmap of Nuclear Playground

- Never yet opened in a live VS Code. The engine is tested (`test/playground.test.ts`, the examples by the real
  interpreter) and the page was drawn in a browser with a fake host (the code's colours over the text, a run, a
  failed run, a machine without `nuc`; the tutorial: a lesson, failed and passed tests, an error, free play, with the
  real judge's verdicts). To check in the editor: the tool in the strip and its key, the code and the progress kept
  after the editor is closed, Stop on a loop and on the tests, the language button, the console's terminal.
- The tutorial ends at the base language (27 exercises). To write: more of the standard library (dates, JSON,
  files), generics, and a path for Synapsis (a backend's kinds), which needs a project and not one file.
- An exercise's tests are calls compared as text. No test yet gives the program a standard input, and none checks
  how the code is written (that `match` was used, not `if`).
- The solved exercises are kept on the machine only: no export, no reset of the whole progress from the page.
- The editor of the page is a text area with colours: no completion, no diagnostics while writing. An error is
  seen when the code runs.
- A program that reads its standard input gets none: the code itself is given there.
- A run has no arguments and no environment of a project (`.env`).
- "Run this file in the interpreter" from a `.nuc` open in the editor.
- Android Studio / IntelliJ parity.
