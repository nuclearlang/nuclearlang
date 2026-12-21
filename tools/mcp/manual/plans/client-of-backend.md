---
id: plans/client-of-backend
title: "Plan: the app (mobile, web) of a Synapsis backend, step by step"
budget: 3200
---
# Plan: the app of a backend

Mobile: the contract writes the models and the repository; the generators write the rest. Read the signatures each
answer lists; do not open the generated files to learn them.

1. **Project, connected.** `project_new {folder: <workspace>, name: "<x>_app", platform: "mobile", backend:
   "<x>_api"}` (absolute, or relative to `folder` or to the app): `contracts(api = ...)`, the connection `api` at the backend's port (API_URL changes it), and
   `contracts/api/` (models with their rules, `ApiError`, a repository per controller). Never write, copy or rename
   them; after the backend changes, `contracts_update`.
2. **Each resource.** `gen_resource {project, component: "users", name: "User", source: "contract", screen:
   "users"}`: a use case per route, the facade, the screen (the list, the form as its `editing` state with the
   contract's rules, the delete confirmation, a message from an event), the tests and an integration test.
3. **The server's address.** `gen_connection {project}`: the settings screen that changes it and tests it.
4. **The app.** `rules("mobile", ["app"])`: `main.nuc` (the screens' routes, tabs), the theme, the splash.
   Own rules beyond the CRUD: a test first, `make {kind: "usecase"}`, its body, `gen_usecase` without `calls`.
5. **Verify.** `check` until `ok`, `test` until green, `project_cmd {command: "analyze"}`; fix only what they name,
   at its line. With the backend running (`project_run` on it): `test {project, integration: true}`.
6. **Release.** `project_cmd {command: "build", target: "apk"}` (its error says what is missing); then `docs_update
   {project, about}` writes the README and the docs from the code.

Web (no contract generator yet): `project_new` (web), then in `config.nuc` `contracts(api = "../<x>_api")` and
`contracts_update`; one use case per action with `gen_usecase {component, name, calls: "UsersRepository.create"}`;
`gen_screen {component, screen, route}` and `rules("web", ["state", "view"])`; then steps 5 and 6.
