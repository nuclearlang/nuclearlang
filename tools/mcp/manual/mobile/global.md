---
id: mobile/global
title: events, global components, session, guards (mobile)
kinds: [event, component, global, session, guard, acl]
budget: 2000
---
# Events

`event Name` + fields in `shared/events/`; `Events.publish(Name(...))`. A `component` in `shared/components/`
with `@on(Name)` on a method receives it; views: `EventBuilder<Name>`, `EventListener<Name>`.

```nuclear
// A character was saved.
event CharacterSaved
  id: int
```

# Session

`SessionManager`: `~session.start(auth, roles = ["fan"])`, `session.get<Auth>()`, `~session.destroy()`.
`GlobalEvents<Auth>(sessionStarted = (auth) => ..., sessionEnded = (e) => ...)` in a view. Ending the session clears
the HTTP cache.

# Access

```nuclear
// Only fans of the show enter.
guard FanGuard
  (session: SessionManager)

  canActivate() boolean
    session.value<boolean>("fan") != false
```

In `shared/guards/`; on a screen: `@screen(acl = { roles: ["fan"], guards: [FanGuard], forward: DeniedScreen })`;
on a use case: `@acl(roles = ["admin"])`.
