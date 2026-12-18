---
id: web/tests
title: tests (web): units, states, screens, mocks
kinds: [tests]
budget: 1500
---
# tests (web)

In `test/` (no word). The app starts with its real config; requests answer what the test prepares
(`SynapsisTest.respondWith`, `respond`).

- `@mock([Repo])` on the group; `when(Repo.method).thenReturn(Ok(x))` (an async method resolves with it), `verify`.
- `@test("...")`; `@states("...", expect = [...])` the states a manager emits; `@widget("...")` renders a screen:
  `renderScreen(Screen())`, `~screen.findByText("...")`.
- Hooks: `beforeEach()`, `afterEach()`. One `@test` per acceptance criterion.
