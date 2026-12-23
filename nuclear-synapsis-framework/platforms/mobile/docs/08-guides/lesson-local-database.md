---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [../07-reference/mobile.md, lesson-form.md]
---
# Lesson 5: keep the data on the phone

By the end the list opens without network: the todos read once are on the device. You need the app of
[lesson 4](lesson-form.md).

## 1. A model with a key has a table

One decorator, in `components/todos/domain/models/todo.nuc`:

```nuclear
// Todo, as the API answers it.
Todo
  @primary
  id: int
  title: string
  completed: boolean
```

## 2. The repository keeps what it reads

`saveLocal = true`, in `data/todo_repository.nuc`: every `@get` keeps its rows and gets a twin, `allAsLocal()` and
`oneAsLocal(id)`, that answers from the device.

```nuclear
@repository(path = "todos", connection = "todos", saveLocal = true)
```

## 3. The use case decides

From the API when it answers, from the phone when it does not. `domain/usecases/list_todos.nuc`:

```nuclear
// Every todo: from the API, or the ones the phone keeps when the API does not answer.
usecase ListTodos(repository: TodoRepository)
  exec() Result<TodoError, Todo[]>
    fresh: Result<TodoError, Todo[]> = ~repository.all()
    if fresh.isOk
      return fresh
    ~repository.allAsLocal()
```

Without `~` propagating it (the variable has the `Result`'s type), the use case keeps the `Err` and answers with
the local rows.

## 4. Run it

```sh
nuclear check --json      # []
nuclear device pixel7
```

Open the list once, turn the network off and open the app again: the todos are there.

## Next

- [Lesson 6: test it and run it on a device](lesson-mobile-tests.md) proves it without a phone.
- Queries on the device (`where`, `orderBy`, `paginate`) and encryption:
  [the reference, rule 6](../07-reference/mobile.md#3-rules).
