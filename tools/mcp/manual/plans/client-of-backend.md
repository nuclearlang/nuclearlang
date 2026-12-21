---
id: plans/client-of-backend
title: "Plan: the app (mobile, web) of a Synapsis backend, step by step"
budget: 3200
---
# Plan: the app of a backend

1. **Project.** `project_new {folder: <workspace>, name: "<x>_app", platform: "mobile"}` (or web).
2. **The backend's contract.** `config.nuc`: `contracts(api = "../<x>_api")`; `config/project_config.nuc`:
   `Http(connectionName = "api", baseUrl = env("API_URL", "http://127.0.0.1:<port>/"))` (the port: `projects_list`).
   `contracts_update`: `contracts/api/` has the models with their rules, `ApiError` and a repository per controller.
   Read them; never write, copy or rename them (`ApiError` comes from the name `api`).
3. **Use cases.** One per action: `gen_usecase {component, name, calls: "UsersRepository.create"}` writes and wires
   it. One with rules of its own: `make {kind: "usecase"}`, its body (`rules(platform, ["usecase"])`), then
   `gen_usecase` without `calls`.
4. **Tests first** (`rules(platform, ["tests"])`): `@states` per manager, `@widget` per screen.
5. **Screens.** `gen_screen {component, screen, route}`: the view, its manager (it loads in its constructor) and its
   state model; `rules(platform, ["state", "screen"])` (web: `"view"`). The create and edit form is a state of
   the list's screen (`editing`), a method of the screen with `context`; a message after saving comes from an
   event (`make {kind: "event"}`) through `EventListener`; never a toast or `goBack` in a state's callback.
6. **Forms** (mobile): `rules("mobile", ["forms"])`; the rules come from the contract's model; their messages come
   translated.
7. **The app** (mobile): `rules("mobile", ["app"])`: `main.nuc`, the Material 3 theme, the splash, tabs, the
   confirmation of a delete; texts in `assets/i18n/<locale>/<component>.json`.
8. **The server's address** chosen by the user (a settings screen): `rules("mobile", ["device"])`.
9. **Verify.** `check` until `ok`, `test` until green, `project_cmd {command: "analyze"}`; fix only what they
   name, at its line.
10. **Run it.** `project_run` on the backend, then the app: `project_run {project, device}` (`devices_list`). The
    real app tested against it (`test {integration: true}`) only when the user asks.
11. **Release** (mobile): `project_cmd {command: "build", target: "apk"}`; the device's permissions and plain http:
    `rules("mobile", ["device"])`.
12. **Document** the app's `AGENTS.md` and `docs/`, and how to run both in a README.
