---
id: mobile/tests
title: tests (mobile): units, states, widgets, mocks
kinds: [tests, integration]
budget: 3550
---
# tests

A file of `test/` is one group (no word). Each test starts the app without network: HTTP answers what the test
says (404 otherwise), the session in memory.

```nuclear
rick() Character = Character(id = 1, name = "Rick")

@mock([CharacterRepository])
CharactersTest
  setUp()
    when(() => CharacterRepository.getOne(1)).thenReturnAsync(Ok(rick()))

  @test("the use case answers the character")
  one()
    expect(~GetCharacter.exec(1), isOkWith(rick()))

  @states("the manager shows it", expect = [CharacterState.loading(), CharacterState.full(rick())])
  loads(manager: CharacterManager)
    manager.load(1)

  @widget("the screen shows the name")
  showsName(tester: WidgetTester)
    ~tester.pumpScreen(CharacterScreen(id = 1))
    expect(find.text("Rick"), findsOneWidget)
```

- `@mock([Repo])` on the group; `Class.method()` is the injector's instance; `when(() => X.m(...))
  .thenReturnAsync(Ok(...))` (`thenReturn` for non-async), `verify(() => ...)`.
- `expect(condition)`, or `expect(actual, matcher)`. A `Result` is compared with `isOk`, `isErr`, `isOkWith(v)`,
  `isErrWith(e)`; states and models compare by value. `~` only before what waits (`check` says when not: N0224).
- `@states`: the states the body makes, in order. A manager that loads in its constructor (`load()` under its
  header, as `gen_screen` writes it) is already loading when the body starts, and a state equal to the last one is
  not emitted again: `expect = [UsersState.full([ada()])]`, without `loading()`; a `save` in its body, only
  `[UsersState.saved(...)]`. A manager that loads nothing first lists `loading()`. A wrong list: `test`'s
  `failed_tests` has the Expected and the Actual.
- `setUp()`, `tearDown()` without decorator; helpers (`rick()`) at the file's top level (never inside a test:
  N0016), each name once in the project; `@offline` on the group.
- A screen whose manager loads from the backend: `@mock([UsersRepository])` and its `when(...)` before
  `pumpScreen`; without it the test's HTTP answers `404 no fake answer`.
- A view: `~tester.pumpScreen(S())`, `~tester.tapText("Save")`, `~tester.enterTextIn("Email", "a@b.c")` (the label
  of a `FormTextField`), `~tester.tap(find.byIcon(Icons.add))`; finders `find.text`, `byIcon`, `byType`, `byKey`,
  `byTooltip` (all: `defs_show {name: "CommonFinders", dialect: "flutter"}`). A confirmation's buttons are `Accept`
  and `Close` (`es`: Aceptar, Cerrar). A test that shows a toast ends with `~tester.pump(Duration(seconds = 3))` (its timer).
  A splash goes on to its next screen while `pumpScreen` waits: `pumpScreen(S(), settle = false)` sees the splash,
  then `~tester.closeScreen()`.

## Integration: the real app

Only when the user asks for it. `integration_test/<name>_test.nuc` (`make integration`): each test starts the app and talks to the real backend
at the config's address (run it first: `project_run`). A test makes its own data and removes it; one that changes
the address puts it back (`changeAddress(null)`). Run: `test {project, integration: true, device: "linux"}`.

```nuclear
AppTest
  @widget("a user is created from the app")
  creates(tester: WidgetTester)
    ~startSynapsis()
    ~tester.pumpWidget(App())
    ~tester.pumpAndSettle()
    ~tester.tapText("New user")
    ~tester.enterTextIn("Name", "Ada")
    ~tester.tapText("Save")
    expect(find.text("Ada"), findsOneWidget)
```
