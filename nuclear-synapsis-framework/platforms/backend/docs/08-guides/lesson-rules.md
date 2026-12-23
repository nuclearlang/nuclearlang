---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [../07-reference/backend.md, lesson-relations.md]
---
# Lesson 3: a business rule in a use case

By the end the API refuses an empty title with the reason, and `POST /todos/1/complete` completes a todo once: a
second time answers 409 with your message. You need the app of [lesson 2](lesson-relations.md).

## 1. Validate what a client sends

The rules of a body are decorators on its model. In `components/todos/domain/models/new_todo.nuc`:

```nuclear
NewTodo
  @minLength(1)
  @maxLength(200)
  title: string
  completed: boolean
  projectId?: int
```

## 2. Write the use case

A use case with a rule of its own is the one file written by hand. `nuclear make usecase todos CompleteTodo` writes
its skeleton; this is `components/todos/domain/usecases/complete_todo.nuc` finished:

```nuclear
// Marks a todo as done. NotFound (404) when there is none; Conflict (409) when it is already done.
usecase CompleteTodo(repository: TodoRepository)
  exec(id: int) Result<Error, Todo>
    todo = ~repository.find(id)
    if todo.completed
      return Err(Conflict("todo ${id} is already completed"))
    todo.completed = true
    Ok(~repository.save(todo))
```

`~repository.find(id)` gives the todo, or ends `exec` with the repository's `NotFound`. An `Err` is the answer's
status: every error and its body are in [the reference, use case](../07-reference/backend.md#2-4-use-case).

## 3. Wire it

```sh
nuclear gen usecase todos CompleteTodo --route "POST todos/{id}/complete"
```

```text
   added to  components/todos/todos_appcomponent.nuc
   added to  components/todos/api/todos_controller.nuc
```

## 4. Run it

```sh
nuclear check --json      # []
nuclear run
```

```sh
curl -X POST localhost:8000/todos -H 'content-type: application/json' -d '{"title":"","completed":false}'
# {"status":400,"message":"invalid","errors":[{"field":"title","rule":"minLength","message":"title must have at least 1 characters"}]}
curl -X POST localhost:8000/todos/1/complete
# {"id":1,"title":"Paint the door","completed":true,"projectId":1}
curl -X POST localhost:8000/todos/1/complete
# {"status":409,"message":"todo 1 is already completed"}
curl -X POST localhost:8000/todos/9/complete
# {"status":404,"message":"Todo 9 not found"}
```

## Next

- [Lesson 4: lists and transactions](lesson-pages-and-transactions.md).
- Every validation and how each JSON type is read: [the reference, model](../07-reference/backend.md#2-3-model).
