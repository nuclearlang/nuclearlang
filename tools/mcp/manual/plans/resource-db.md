---
id: plans/resource-db
title: "Plan: a resource stored in the database (backend CRUD)"
budget: 1500
---
# Plan: a stored resource

1. `gen_inspect`: what the project has; the component exists or `gen_component`.
2. `gen_resource {component, name, source: "db", fields: "title:string done:boolean", actions:
   "list,get,create,update,delete"}`: entity, `New<Name>` model, paged repository, use cases, facade, controller,
   tests. No `search`: which column is searched is a decision, a repository query + `gen_usecase {calls}`.
3. Field rules after the type: `email:string@email@maxLength(255)@unique` (the model validates, the column is
   unique, create and update answer 409). By hand only: relations (`rules("backend", ["entity"])`), own use cases.
4. A database that exists: `migrate {action: "make", message: "add <name>"}`, read it, `migrate {action: "up"}`.
5. `check`, `test`; `project_run` + `http_request`.
