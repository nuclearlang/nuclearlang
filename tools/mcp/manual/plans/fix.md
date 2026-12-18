---
id: plans/fix
title: "Plan: fix something: it does not compile, a test fails, it crashes, wrong behaviour, too slow"
budget: 2000
---
# Plan: a fix

- **Does not compile:** `fix` applies every exact fix; then each error at its line, `check` after each.
- **A test fails:** read it at its `.nuc` lines (`explain` with the output); decide by the criterion whether the code
  or the test is wrong; fix that file. Never weaken or delete a test. Three rounds, then report.
- **It crashes (exception, 500):** `explain` turns the trace into the `.nuc` file and line; a test reproduces it.
- **Wrong behaviour:** the smallest failing test first; the root cause in the `.nuc` (never `build/`); fix once in the
  shared code after finding every caller; the test stays.
- **Data does not match:** `api_inspect` the real answer vs the model; fix the model (`@key`, `?`, a type) or
  `contracts_update`.
- **Slow:** `project_run {monitor: true}`, then `monitor`: the hot spots on their `.nuc` lines; one fix each.
- **The machine, not the code:** `project_cmd {command: "doctor"}`; nothing in the project changes.
- **The generated code is rejected** while `check` is clean: a value without a type in the `.nuc`, else a
  limit of Nuclear: report it, never patch `build/` or the installation.
