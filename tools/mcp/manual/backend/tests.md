---
id: backend/tests
title: tests (backend): tests in Nuclear, the app as a client calls it
kinds: [tests]
budget: 2500
---
# tests

In `test/*_test.nuc`: `tests Name` + `@test("what it checks")` methods. Each test runs with the project's connections
and the databases in memory, empty: create the rows a test reads first.

```nuclear
tests Tasks
  @test("a repeated title is a conflict")
  repeatedTitle() void
    tasks = inject<TasksAppComponent>()
    ~tasks.create(NewTask(title = "call mom"))
    again = ~tasks.create(NewTask(title = "call mom"))
    expect(again.error.status == 409)

  @test("the API answers 201 and the task")
  overHttp() void
    app = appClient()
    made = ~app.post("/tasks", body = { "title": "buy milk" })
    expect(made.status == 201 and made.body["title"] == "buy milk")
```

- `inject<X>()` gives an instance (only classes the project declares); `expect(condition, "why")`.
- A kept `Result`: `found.isOk`, `found.value`, `found.error` (`.status`, `.message`).
- `appClient()`: `~app.get(path, headers = {...})`, `post(path, body = ...)`, `put`, `patch`, `delete` →
  `status`, `body`; `~app.socket("/ws")` for the WebSocket. `body` and `headers` are always named.
- `FakeModel(["answer"])`: a chat model with fixed answers.
- One `@test` per acceptance criterion: the normal case, the edges, each error. Never weaken a test to pass.
