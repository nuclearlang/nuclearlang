---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [../07-reference/backend.md, lesson-pages-and-transactions.md]
---
# Lesson 5: test it

By the end `nuclear test` proves the two rules of the app: a todo is completed once, and closing a closed project
changes nothing. You need the app of [lesson 4](lesson-pages-and-transactions.md).

## 1. Read a generated test

`nuclear gen resource` wrote `test/todos_test.nuc` and `test/projects_test.nuc`. A test asks for the component's
facade and calls it as a controller does; the database is in memory and empty in each test:

```nuclear
tests TodosTest
  @test("adds a todo and finds it")
  addsAndFinds() void
    app = inject<TodosAppComponent>()
    made = ~app.createTodo(NewTodo(title = "Ana Lee", completed = true))
    expect(made.isOk)
    found = ~app.getTodo(made.value.id)
    expect(found.isOk)
```

## 2. Test the rule of lesson 3

Add to `tests TodosTest`:

```nuclear
  @test("a todo is completed once")
  completesOnce() void
    app = inject<TodosAppComponent>()
    made = ~app.createTodo(NewTodo(title = "Paint the door", completed = false))
    done = ~app.completeTodo(made.value.id)
    expect(done.value.completed)
    again = ~app.completeTodo(made.value.id)
    expect(again.error.status == 409)
```

## 3. Test the transaction of lesson 4

Add to `tests ProjectsTest`. The todo added after the first close is the proof: the second close would complete
it, answers 409, and the todo is still open.

```nuclear
  @test("closing a project completes its todos; closing it again changes nothing")
  closes() void
    app = inject<TodosAppComponent>()
    project = ~app.createProject(NewProject(name = "Home"))
    ~app.createTodo(NewTodo(title = "Paint the door", completed = false, projectId = project.value.id))
    ~app.createTodo(NewTodo(title = "Fix the lamp", completed = false, projectId = project.value.id))
    closed = ~app.closeProject(project.value.id)
    expect(closed.value.completed == 2)
    late = ~app.createTodo(NewTodo(title = "Water the plants", completed = false, projectId = project.value.id))
    again = ~app.closeProject(project.value.id)
    expect(again.error.status == 409)
    still = ~app.getTodo(late.value.id)
    expect(not still.value.completed)
```

## 4. Run them

```sh
nuclear check --json      # []
nuclear test              # 13 passed
```

## Next

- [Lesson 6: the same API in TypeScript](lesson-second-dialect.md) runs these same tests on another language.
- Mocks and the other words of a test: [the reference, tests](../07-reference/backend.md#2-14-tests).
