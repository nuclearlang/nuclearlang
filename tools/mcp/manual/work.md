---
id: work
title: How to build with Nuclear (the skill of start_build)
budget: 3000
---
# Build with Nuclear

Everything is in this server (`manual("map")`): a tool, a page, `rules`, `defs_show` for a target class. Never read
the installation, `build/` or a runtime's sources to learn Nuclear; a missing fact is reported, not searched for.

1. **Size it.** Count files and lines it would change and whether it adds a feature. Small (≤ 3 files, ≤ 100 lines)
   or medium (≤ 10, ≤ 400, no new feature): do it. Large or several specs: propose Nuclear Builder (`builder` set),
   the user decides.
2. **Plan.** Write the plan before any file: components, one per resource or capability, backend first;
   for each, the generator calls, then the pieces left by hand, then the tests. Missing a fact nobody may guess (the
   fields, an API's URL)? Ask. Then the inventory, your checklist (`manual("inventory")`): show it and go on;
   the user's yes to Nuclear covers the whole session, so ask for no other permission.
3. **Project.** `project_new {folder: <workspace>, name, platform}` (`workspace_show {workspace}` first); never
   write a project by hand. Connections and
   plugins: `config.nuc`, `config/project_config.nuc`.
4. **Dependencies.** A target package only through `install_dependency` (it writes the typed definitions). Never edit
   `pubspec.yaml`, `package.json` or `pyproject.toml`.
5. **Generate.** `gen_resource` for each resource (database, API or a backend's contract), `gen_usecase` to wire a
   use case, `make` for any other piece at its place. Never write by hand what a generator writes; its answer lists
   the signatures it wrote: do not open the files to learn them.
6. **Tests first.** One `@test` per acceptance criterion: the normal case, the edges, each error.
7. **Write what is left.** Before each kind, `rules(platform, [kinds])`; copy the shape of the generated files.
   Unsure of a word: `manual(topic)`; of a target class: `defs_show`.
8. **Verify.** `check` until `ok`, then `test` until green: they find the errors. Fix only what they name, at the
   line they give (`check`'s fix; `test`'s `failed_tests`: Expected, Actual); never rewrite a file that passes,
   never run the target's tools on `build/`. A failing test: by the criterion, is the code or the test wrong? Never
   weaken a test.
9. **Run it.** backend: `migrate` for a schema change, `project_run`, one `http_request` per route; mobile: what the
   device must allow and the release build (`rules("mobile", ["device"])`); web: `project_run`. Integration tests
   only when the user asks for them.
10. **Document.** `docs_update` writes the README and the map from the code; what only people know (decisions,
    specs) by hand (`manual("context-docs")`).
11. **Close.** The inventory, each item marked with its evidence.

Stop and say so when a tool cannot do something: it is a limit of Nuclear, reported, never patched.
