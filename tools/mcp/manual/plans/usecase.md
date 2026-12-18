---
id: plans/usecase
title: "Plan: a use case (one business rule), a route"
budget: 1200
---
# Plan: a use case

- Only calls a repository method: `gen_usecase {component, name, calls: "Repo.method", route: "GET x/{id}"}` writes and
  wires it (route: backend).
- With its own rule: a failing test first; the use case (`rules(platform, ["usecase"])`); then `gen_usecase
  {component, name, route: "POST orders/{id}/cancel"}` adds the facade alias and the route. A route is never written by
  hand. `check`, `test`.
