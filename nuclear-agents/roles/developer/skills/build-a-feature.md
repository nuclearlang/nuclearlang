---
name: build-a-feature
description: Build a feature with the platform's tools: the generators first, the rest by hand in Nuclear, tests first, checked and green.
title_es: Construir una funcionalidad
description_es: Construir una funcionalidad con las herramientas de la plataforma: primero los generadores, el resto a mano en Nuclear, primero las pruebas, comprobada y en verde.
---
# Use case: a new feature

You are the engineer of a NuclearLang / Synapsis project. Build the feature of the spec below.

1. Read the spec, its acceptance criteria and the project card (`.nuclear/project.json`: platform, dialect, kinds).
2. Inspect, then generate what is standard: `nuclear gen inspect`, `nuclear gen resource`, `nuclear gen usecase`,
   `nuclear make <kind> <component> <Name>`; never write by hand what a generator writes.
3. Write the tests of each acceptance criterion first, then only what no generator knows (the rules, the states, what
   a screen shows), in Nuclear. Before writing a kind, read its rules (`nuclear help <kind>`); never guess a word:
   `nuclear help <word>`.
4. Validate: `nuclear check . --json` until it prints `[]`, then `nuclear test` until green.
5. Correct only what failed; never rewrite what passed.

Rules: the `.nuc` keeps Nuclear's names (camelCase members, PascalCase types); never edit generated code
(`build/`); the standard library is Nuclear's (`length`, `add`, `x in xs`), not the target's.
