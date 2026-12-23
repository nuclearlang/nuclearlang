---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [../07-reference/mobile.md, lesson-local-database.md]
---
# Lesson 6: test it and run it on a device

By the end `nuclear test` proves the rule, the state, the screens, the form and the local database of the app, and
the app runs in a phone's window. You need the app of [lesson 5](lesson-local-database.md).

## 1. The repository is a mock

`test/todos_test.nuc` came with the resource. `@mock` replaces the repository; the use cases, the managers and
the screens are the real code. Replace the file with:

```nuclear
// The tests of todos: the repository is a mock; everything else is the real code.
todos() Todo[]
  [Todo(id = 1, title = "Paint the door", completed = false), Todo(id = 2, title = "Fix the lamp", completed = true)]

@mock([TodoRepository])
TodosTest
  setUp()
    when(() => TodoRepository.all()).thenReturnAsync(Ok(todos()))
    when(() => TodoRepository.one(1)).thenReturnAsync(Ok(todos()[0]))

  @test("ListTodos answers the todos of the API")
  lists()
    result = ~ListTodos.exec()
    expect(result, isOkWith(todos()))

  @test("OpenTodos leaves the completed ones out")
  open()
    result = ~OpenTodos.exec()
    expect(result, isOkWith([todos()[0]]))

  @states("the manager shows only the open todos", expect = [TodosState.full([todos()[0]])])
  showsOpen(manager: TodosManager)
    manager.showOpen()

  @widget("the list shows every todo, and only the open ones after the button")
  filters(tester: WidgetTester)
    ~tester.pumpScreen(TodosScreen())
    expect(find.text("Fix the lamp"), findsOneWidget)
    ~tester.tapText("Only open")
    expect(find.text("Fix the lamp"), findsNothing)
    expect(find.text("Paint the door"), findsOneWidget)

  @widget("the detail shows one todo")
  detail(tester: WidgetTester)
    ~tester.pumpScreen(TodoDetailScreen(id = 1))
    expect(find.text("Paint the door"), findsOneWidget)
    expect(find.text("Open"), findsOneWidget)
```

| Word | Tests |
|---|---|
| `@test` | a use case, called as the app calls it |
| `@states` | the states a manager emits after the first ones of its screen |
| `@widget` | a screen, shown and used as a person would |

## 2. The form

A new file, `test/new_todo_test.nuc`:

```nuclear
// The form of a new todo: its rules, and what a valid one sends.
@mock([TodoRepository])
NewTodoTest
  @test("a title shorter than three letters is refused")
  rules()
    form = inject<NewTodoFormManager>()
    form.change("title", "ab")
    expect(~form.submit((f) => null), isFalse)
    form.change("title", "Paint the door")
    expect(~form.submit((f) => null), isTrue)

  @widget("a valid form adds the todo")
  adds(tester: WidgetTester)
    made = Todo(id = 201, title = "Paint the door", completed = false)
    when(() => TodoRepository.create(Todo(id = 0, title = "Paint the door", completed = false))).thenReturnAsync(Ok(made))
    ~tester.pumpScreen(NewTodoScreen())
    ~tester.enterTextIn("Title", "Paint the door")
    ~tester.tapText("Add")
    expect(find.text("Added: Paint the door"), findsOneWidget)
```

## 3. The local database, without a mock

Here the connection answers what the test says, so the repository's real code keeps the rows.
`test/offline_test.nuc`:

```nuclear
// The local database: no mock here, the connection answers what each test says.
OfflineTest
  @test("the todos read once are there without network")
  offline()
    SynapsisTest.respondWith([{ "id": 1, "title": "Paint the door", "completed": false }])
    ~ListTodos.exec()
    SynapsisTest.respondWith({ "message": "down" }, status = 500)
    result = ~ListTodos.exec()
    expect(result, isOkWith([Todo(id = 1, title = "Paint the door", completed = false)]))
```

## 4. Run them

```sh
nuclear check --json      # []
nuclear analyze           # No issues found!
nuclear test              # All tests passed!
```

## 5. On a device

```sh
nuclear device list       # the devices it can be
nuclear device pixel7     # the app in a phone's window
```

## Next

- [Lesson 7: an AI assistant](genkit.md).
- Tests on a real device (`integration`): [the dialect's reference, tests](../../../../../nuclearlang/dialects/dart/docs/07-reference/flutter.md#8-tests).
