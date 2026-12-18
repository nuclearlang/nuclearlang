---
id: plans/migrate-project
title: "Plan: migrate a project of another technology into Nuclear"
budget: 1500
---
# Plan: a migration

The original is the specification, never translated line by line; the transpiler reads only `.nuc`.
1. `migration_inspect {folder}`: its platform, components, routes, models, screens, dependencies (read-only).
2. A workspace and one Nuclear app per original app (`plans/system`), backend first.
3. One component at a time: the generators for each resource, own rules by hand, tests written from the original's
   behaviour (its tests, its API answers: `http_request` against both).
4. A library: a Nuclear equivalent, `install_dependency`, or say it is missing. Express is a source like any other.
