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
4. **Each resource.** `gen_resource {component, name, source: "db", fields: "name:string@minLength(2)
   email:string@email@unique"}` writes the entity (a unique column), the models with the rules, repository, a use
   case per action (a taken unique value is a Conflict, 409), the facade, the controller and its tests (each action, 409, 404, 400).
5. **Own rules.** Each: a test first, the use case (`rules("backend", ["usecase"])`), then `gen_usecase {component,
   name, route: "POST users/{id}/x"}`.
6. **Verify.** `project_cmd {command: "install"}`, `check` until `[]`, `test` until green; `project_run`, then
   `http_request {method: "POST", path: "/users", body}` for each criterion.
7. **Each app.** `manual("plans/client-of-backend")`: its steps, from `project_new` to the release.
8. **Document.** `docs_update {project, about}` for each project: its README (commands, endpoints or screens) and
   the map in its docs, and the workspace's README; decisions and specs by hand (`manual("context-docs")`).
