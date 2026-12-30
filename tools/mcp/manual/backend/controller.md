---
id: backend/controller
title: controller (backend): HTTP routes
kinds: [controller]
budget: 2000
---
# controller

In `api/`. Never written by hand for a new route: `gen_usecase` with `route: "POST orders/{id}/cancel"` adds it.
It calls only the facade.

```nuclear
@controller("tasks")
controller TasksController(tasks: TasksAppComponent)
  @get()
  all(done?: boolean) Result<Error, Task[]>
    ~tasks.list(done)

  @get("{id}")
  one(id: int) Result<Error, Task>
    ~tasks.task(id)

  @post("{id}/copies", status = 201)
  copy(id: int, input: NewTask) Result<Error, Task>
    ~tasks.copy(id, input)
```

- Paths are segments, no leading slash; `{id}` binds the parameter `id`; a model parameter is the body; any other
  is a query parameter, also of a `@post` (optional when `T?` or defaulted).
- `@post` answers 201, the rest 200; another status goes in the decorator (`status = 201`), never in the body.
- A `Result` answers its value or its error's status.
- `@controller("x", guards = [Token(value = env("OWNER_TOKEN"))])`: its own guards after the app's.
