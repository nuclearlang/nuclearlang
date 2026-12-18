---
id: web/global
title: events, session, guards (web)
kinds: [event, component, session, guard, acl]
budget: 1500
---
# Events and access (web)

- `event Name` + fields; `Events.publish(Name(...))`; a global `component` method with `@on(Name)` runs with each
  one; a view calls `useEvent(Name)` in `build` to re-render on it.
- `SessionManager` keeps the session in the browser's storage (token, user, roles, values) and ends it after
  `timeout`; `Acl` gives role inheritance.
- `guard Name` + `(deps)` + `canActivate() boolean`; `@screen(acl = {...})`, `@acl(guards = [...])` on a use case.
