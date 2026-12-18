---
id: plans/screen
title: "Plan: a screen or view (mobile, web)"
budget: 1200
---
# Plan: a screen

A resource's list: `gen_resource {..., screen: "list"}`. Any other screen: three files in order, in
`presentation/<screen>/`: the state model, the state manager, the view (`make {kind: "screen", component, name}` writes
the skeleton). `rules(platform, ["state", "screen"])` (web: `"view"`). The view calls only its manager, the manager
only the facade. A missing use case: `gen_usecase {calls}`. Tests: `@states` for the manager, `@widget` for the
view. `check`, `test`.
