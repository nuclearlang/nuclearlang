---
id: plans/system
title: "Plan: a new system or app (a backend and its apps)"
budget: 2500
---
# Plan: a new system

1. **Workspace.** `tool_run("workspace_show", {path})`; none: `workspace_create {path, name}`.
2. **Split.** One component per resource or capability. Backend first, then each app. Ask what nobody may guess
   (the fields, an API's URL, who signs in).
3. **Backend.** `project_new {name: "<x>_api", platform: "backend", dialect: "fastapi"}`; database plugin and
   connection: `rules("backend", ["config"])`.
4. **Each resource.** `gen_resource {component, name, source: "db", fields: "name:string email:string"}` writes the
   entity, models, repository, a use case per action, the facade, the controller and its tests. Field rules
   (`@email`, `@minLength`) by hand on the `New<Name>` model: `rules("backend", ["model"])`.
5. **Own rules.** Each: a test first, the use case (`rules("backend", ["usecase"])`), then `gen_usecase {component,
   name, route: "POST users/{id}/x"}`.
6. **Verify.** `project_cmd {command: "install"}`, `check` until `[]`, `test` until green; `project_run`, then
   `http_request {method: "POST", path: "/users", body}` for each criterion.
7. **Each app.** `project_new {platform: "mobile"}` (or web); `contracts(api = "../<x>_api")` in its `config.nuc`
   and the connection `Http(connectionName = "api", baseUrl = env("API_URL", "http://127.0.0.1:8000/"))`;
   `contracts_update`: models and repositories are written. Then `manual("plans/client-of-backend")`.
8. **Document** each project's `AGENTS.md` and `docs/`.
