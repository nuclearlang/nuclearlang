---
id: plans/system
title: "Plan: a new system or app (a backend and its apps)"
budget: 2500
---
# Plan: a new system

1. **Workspace.** `workspace_show {workspace: <folder>}`; none: `workspace_create {path, name}`.
2. **Split.** One component per resource or capability. Backend first, then each app. Ask what nobody may guess
   (the fields, an API's URL, who signs in).
3. **Backend.** `project_new {folder: <workspace>, name: "<x>_api", platform: "backend", dialect: "fastapi"}`;
   database plugin and connection: `rules("backend", ["config"])`.
4. **Each resource.** `gen_resource {component, name, source: "db", fields: "name:string email:string"}` writes the
   entity, models, repository, a use case per action, the facade, the controller and its tests. Field rules
   (`@email`, `@minLength`) by hand on the `New<Name>` model: `rules("backend", ["model"])`.
5. **Own rules.** Each: a test first, the use case (`rules("backend", ["usecase"])`), then `gen_usecase {component,
   name, route: "POST users/{id}/x"}`.
6. **Verify.** `project_cmd {command: "install"}`, `check` until `[]`, `test` until green; `project_run`, then
   `http_request {method: "POST", path: "/users", body}` for each criterion.
7. **Each app.** `manual("plans/client-of-backend")`: its steps, from `project_new` to the release.
8. **Document** each project's `AGENTS.md` and `docs/` (`manual("context-docs")`). The API's documentation is
   the OpenAPI the backend serves (`GET /openapi.json`): name it in the README.
