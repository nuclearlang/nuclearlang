---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [../07-reference/backend.md, onboarding-backend.md]
---
# Lesson 2: a second entity and a relation

By the end the todos of [lesson 1](onboarding-backend.md) belong to projects, and `GET /projects/1/todos` answers
the todos of one. You need the `todos_api` of lesson 1.

## 1. Generate the second resource

```sh
nuclear gen resource todos Project --fields "id:int name:string"
```

The same files as for `Todo`, in the same component: the entity, its repository, five use cases, their aliases in
`todos_appcomponent.nuc`, `api/projects_controller.nuc` and `test/projects_test.nuc`.

## 2. Relate the two entities

A project has many todos, a todo points to one project. In `components/todos/data/entities/`:

```nuclear
@entity("projects")
Project()
  @primary(generated = true)
  id: int
  name: string
  @oneToMany(inverse = "project")
  todos?: Todo[]
```

```nuclear
@entity("todos")
Todo()
  @primary(generated = true)
  id: int
  title: string
  completed: boolean
  @manyToOne(inverse = "todos", onDelete = "cascade")
  project?: Project
  projectId?: int
```

`projectId` is the column; `project` is there only when a query loads it. Every relation and its rules:
[the reference, relations](../07-reference/backend.md#relations-adr-backend-0001).

## 3. Let a client say the project

Add the field to `domain/models/new_todo.nuc`, and pass it in the two use cases that write a todo:

```nuclear
NewTodo
  title: string
  completed: boolean
  projectId?: int
```

```nuclear
// create_todo.nuc
    Ok(~repository.save(Todo(title = input.title, completed = input.completed, projectId = input.projectId)))
// update_todo.nuc, after found.completed
    found.projectId = input.projectId
```

## 4. The todos of a project

A query is a method of the repository. Add it to `data/repositories/todo_repository.nuc`:

```nuclear
  ofProject(id: int) Todo[]
    where({ "projectId": id })
    orderBy("id")
    getMany()
```

A use case that only calls a repository is written and wired by the generator:

```sh
nuclear gen usecase todos ProjectTodos --calls TodoRepository.ofProject --route "GET projects/{id}/todos"
```

```text
    created  components/todos/domain/usecases/project_todos.nuc
   added to  components/todos/todos_appcomponent.nuc
   added to  components/todos/api/projects_controller.nuc
```

## 5. Run it

The development database makes the tables it does not have and never changes one that is there: delete it, so
`todos` gets its new column ([lesson 7](lesson-migrations.md) changes a database that keeps its data).

```sh
nuclear check --json      # []
rm -f build/app.sqlite
nuclear test              # 11 passed
nuclear run
```

```sh
curl -X POST localhost:8000/projects -H 'content-type: application/json' -d '{"name":"Home"}'
# {"id":1,"name":"Home"}
curl -X POST localhost:8000/todos -H 'content-type: application/json' -d '{"title":"Paint the door","completed":false,"projectId":1}'
# {"id":1,"title":"Paint the door","completed":false,"projectId":1}
curl localhost:8000/projects/1/todos
# [{"id":1,"title":"Paint the door","completed":false,"projectId":1}]
```

A todo of a project that does not exist (`"projectId":99`) answers `{"status":409,"message":"conflict"}`: the
database refuses it.

## Next

- [Lesson 3: a business rule in a use case](lesson-rules.md).
- Every query word (`where`, `orderBy`, `relations`, `getOne`...): [the reference, repository](../07-reference/backend.md#2-2-repository).
