---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [../07-reference/web.md, lesson-library.md]
---
# Lesson 6: test it

By the end `nuclear test` proves the rule, the state, the two screens and the guard of the app. You need the app of
[lesson 5](lesson-library.md).

## 1. The repository is a mock

`test/todos_test.nuc` came with the resource. `@mock` replaces the repository; the use cases, the managers and
the screens are the real code. Replace the file with:

```nuclear
// The tests of todos: the repository is a mock; everything else is the real code.
todos() Todo[]
  [Todo(id = 1, title = "Paint the door", completed = false), Todo(id = 2, title = "Fix the lamp", completed = true)]

@mock([TodoRepository])
TodosTest
  beforeEach()
    when(TodoRepository.all).thenReturn(Ok(todos()))
    when(TodoRepository.one).thenReturn(Ok(todos()[0]))
    ~inject<SessionManager>().destroy()

  @test("ListTodos answers the todos of the API")
  lists()
    result = ~ListTodos.exec()
    expect(okOf(result)).toEqual(todos())

  @test("OpenTodos leaves the completed ones out")
  open()
    result = ~OpenTodos.exec()
    expect(okOf(result)).toEqual([todos()[0]])

  @states("the manager shows only the open todos", expect = [TodosState.loading(), TodosState.full([todos()[0]])])
  showsOpen(manager: TodosManager)
    ~manager.showOpen()

  @widget("the list shows every todo, and only the open ones after the button")
  filters()
    renderScreen(TodosScreen())
    ~screen.findByText("Fix the lamp")
    fireEvent.click(screen.getByText("Only open"))
    ~waitFor(() => expect(screen.queryByText("Fix the lamp")).toBeNull())
    ~screen.findByText("Paint the door")

  @widget("the detail shows one todo to a member")
  detail()
    ~SignIn.exec("ana")
    renderScreen(TodoDetail(id = 1))
    ~screen.findByText("Paint the door")
    ~screen.findByText("Open")

  @test("a visitor cannot read one todo")
  refused()
    result = ~GetTodo.exec(1)
    expect(result.isErr).toBe(true)
```

| Word | Tests |
|---|---|
| `@test` | a use case, called as the app calls it |
| `@states` | the states a manager emits, in order |
| `@widget` | a screen, rendered and used as a person would |

## 2. Run them

```sh
nuclear check --json      # []
nuclear test              # Tests  6 passed (6)
```

## Next

- The track ends here. An API of your own for this app: [the backend track](../../../backend/docs/08-guides/onboarding-backend.md).
- Requests answered by the test instead of a mock (`SynapsisTest.respondWith`): [the reference, tests](../07-reference/web.md#4-tests).
