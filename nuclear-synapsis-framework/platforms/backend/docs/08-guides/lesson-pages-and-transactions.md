---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [../07-reference/backend.md, lesson-rules.md]
---
# Lesson 4: lists and transactions

By the end `GET /todos/page` answers one page with its totals, and `POST /projects/1/close` closes a project and
completes its todos together or not at all. You need the app of [lesson 3](lesson-rules.md).

## 1. A page

The generated repository already has the query (`page`, in `todo_repository.nuc`); give it a route:

```sh
nuclear gen usecase todos PageTodos --calls TodoRepository.page --route "GET todos/page"
```

```sh
nuclear run
curl "localhost:8000/todos/page?page=1&size=1"
# {"items":[{"id":1,"title":"Paint the door","completed":true,"projectId":1}],"page":1,"size":1,"total":1,"pages":1}
```

## 2. What closing a project changes

A project is open or closed. In `data/entities/project.nuc`, after `name`:

```nuclear
  closed: boolean = false
```

A query that changes many rows, in `data/repositories/todo_repository.nuc`:

```nuclear
  // completes the open todos of a project: how many
  completeAll(id: int) int
    where({ "projectId": id, "completed": false })
    update({ "completed": true })
```

What the route answers, `domain/models/closed.nuc` (`nuclear make model todos Closed`):

```nuclear
// What closing a project answers: how many todos it completed.
Closed
  completed: int
```

## 3. The use case, in one transaction

`components/todos/domain/usecases/close_project.nuc`:

```nuclear
// Closes a project and completes its open todos, in one transaction. NotFound (404) when there is none;
// Conflict (409) when it is already closed: nothing changes then.
usecase CloseProject(projects: ProjectRepository, todos: TodoRepository)
  @transactional
  exec(id: int) Result<Error, Closed>
    project = ~projects.find(id)
    count = ~todos.completeAll(id)
    // checked after the todos changed, on purpose: the Err takes the change back
    if project.closed
      return Err(Conflict("project ${id} is already closed"))
    project.closed = true
    ~projects.save(project)
    Ok(Closed(completed = count))
```

With `@transactional` an `Ok` keeps every change and an `Err` takes all of them back
([the reference, use case](../07-reference/backend.md#2-4-use-case)).

```sh
nuclear gen usecase todos CloseProject --route "POST projects/{id}/close"
```

## 4. Run it

`projects` has a new column: delete the development database again, and add a project and two todos as in lesson 2.

```sh
nuclear check --json      # []
rm -f build/app.sqlite
nuclear run
```

```sh
curl -X POST localhost:8000/projects/1/close
# {"completed":2}
curl -X POST localhost:8000/projects/1/close
# {"status":409,"message":"project 1 is already closed"}
curl localhost:8000/projects/1
# {"id":1,"name":"Home","closed":true}
```

## Next

- [Lesson 5: test it](lesson-backend-tests.md) proves the second close changes nothing.
- Searches, filters and the size of a page: [the reference, repository](../07-reference/backend.md#2-2-repository).
