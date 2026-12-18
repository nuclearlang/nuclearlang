---
id: mobile/tests
title: tests (mobile): units, states, widgets, mocks
kinds: [tests, integration]
budget: 2500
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
- A `Result` is compared with `isOk`, `isErr`, `isOkWith(v)`, `isErrWith(e)`; states and models compare by value.
- `setUp()`, `tearDown()` without decorator; helpers (`rick()`) in the same file; `@offline` on the group.
- Integration (`integration_test/`, `make integration`): the real app on a device.
