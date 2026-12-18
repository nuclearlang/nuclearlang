---
id: backend/usecase
title: usecase, service, aggregate, appcomponent (backend)
kinds: [usecase, service, aggregate, appcomponent]
budget: 2500
---
# usecase

In `domain/usecases/`. Exactly one method, `exec`, returning `Result<Error, T>` (a second operation is a second use
case: N0215). Errors: `NotFound` 404, `Invalid` 400, `Unauthorized` 401, `Forbidden` 403, `Conflict` 409.

```nuclear
// Creates a task; a repeated title is a conflict.
usecase CreateTask(tasks: TaskRepository)
  exec(input: NewTask) Result<Error, Task>
    taken = ~tasks.where({ "title": input.title }).exists()
    if taken
      return Err(Conflict("there is already a task '${input.title}'"))
    task = ~tasks.save(Task(title = input.title, priority = input.priority))
    ~publish("tasks.created", { "id": task.id })
    Ok(task)
```

- `x = ~repo.find(id)` unwraps the `Ok` and returns the `Err` by itself.
- `@transactional` above `exec`: one transaction; an `Err` rolls it back; events go after the commit.
- What the database refuses (unique, foreign key...) answers 409; check first for a better message.
- Wire it with `gen_usecase` (its alias and, with `route`, its route). One that only calls a repository method:
  `gen_usecase` with `calls: "Repo.method"` writes it whole.

# appcomponent

`components/<c>/<c>_appcomponent.nuc`: only aliases, no bodies, no signatures (N0221), no constructor.

```nuclear
appcomponent TasksAppComponent
  list() = ListTasks.exec
  create() = CreateTask.exec
```

# service, aggregate

`service Name(deps)`: rules several use cases share (an external API, a calculation). `aggregate Name(deps)`:
several repositories or services for one use case. Plain classes with injected headers; called only from use cases.
