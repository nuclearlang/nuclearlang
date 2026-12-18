---
id: plans/refactor
title: "Plan: refactor without changing behaviour; architecture errors (N03xx)"
budget: 1000
---
# Plan: a refactor

Tests green first. Small steps, `check` after each, tests before and after; no test deleted. An architecture
error (N03xx) is fixed the same way almost always: the alias into the facade (`gen_usecase`) and the caller calls the
facade. Where to cut (move, split) is a decision: say it before doing it.
