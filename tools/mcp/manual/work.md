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
2. **Plan.** Write the plan before any file: components, one per resource or capability, backend first; for each,
   the generator calls, then the pieces left by hand (one file, one declaration), then the tests. Missing a fact
   nobody may guess (the fields, an API's URL)? Ask.
3. **Project.** `project_new {folder: <workspace>, name, platform}` (`workspace_show {workspace}` first); never
   write a project by hand. Connections and
   plugins: `config.nuc`, `config/project_config.nuc`.
4. **Dependencies.** A target package only through `install_dependency` (it writes the typed definitions). Never edit
   `pubspec.yaml`, `package.json` or `pyproject.toml`.
5. **Generate.** `gen_resource` for each resource (database or API), `gen_usecase` to wire a use case, `make` for
   any other piece at its place. Never write by hand what a generator writes.
6. **Tests first.** One `@test` per acceptance criterion: the normal case, the edges, each error.
7. **Write what is left.** Before each kind, `rules(platform, [kinds])`; copy the shape of the generated files.
   Unsure of a word: `manual(topic)`; of a target class: `defs_show`.
8. **Verify.** `check` until `[]` (apply each `fix`; `fix` applies them all), then `test` until green. A failing
   test: decide whether the code or the test is wrong by the criterion; never weaken a test.
9. **Run it.** backend: `migrate` for a schema change, `project_run`, `http_request` end to end; mobile: its
   backend running, `test {project, integration: true, device}` (the real app), what the device must allow and the
   release build (`rules("mobile", ["device"])`); web: `project_run`.
10. **Document.** The project's `AGENTS.md` and `docs/` in the same change (`manual("context-docs")`).

Stop and say so when a tool cannot do something: it is a limit of Nuclear, reported, never patched.
