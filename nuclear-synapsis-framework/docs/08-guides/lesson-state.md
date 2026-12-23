---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [kinds.md, generators.md]
---
# Lesson 2 (mobile and web): state, a state manager

By the end the list of todos has a button, "Only open", that leaves the completed ones out. The domain and the state
of an app are the same Nuclear on a phone and in a browser: this lesson is written once for both, and only its last
step has a line per platform. You need the app of lesson 1 ([mobile](../../platforms/mobile/docs/08-guides/onboarding-mobile.md),
[web](../../platforms/web/docs/08-guides/onboarding-web.md)).

## 1. Read what the generator wrote

A screen is in one of a few states; the state model names them, in
`components/todos/presentation/todos/state_models/todos_state.nuc`:

```nuclear
// The states of the todos screen: each field is one.
TodosState
  (full: Todo[], error: TodoError, loading: boolean)
```

The state manager emits them, in `managers/todos_manager.nuc`. The line under its constructor runs when the screen
opens; `load` emits `loading` first, then `full` with the `Ok` of the use case, or `error` with its `Err`:

```nuclear
@stateModel(TodosState)
statemanager TodosManager
  (todos: TodosComponent)
    load()

  @state(TodosState.loading)
  loading()

  @before(loading)
  @state(TodosState.full)
  load() Result<TodoError, Todo[]>
    ~todos.listTodos()
```

The screen never decides: it draws what `TodosStateBuilder` gives it for each state.

## 2. A rule in a use case

What "open" means is business logic, so it is a use case: `components/todos/domain/usecases/open_todos.nuc`.

```nuclear
// The todos that are not completed yet.
usecase OpenTodos(repository: TodoRepository)
  exec() Result<TodoError, Todo[]>
    all = ~repository.all()
    Ok(all.filter((todo) => not todo.completed))
```

```sh
nuclear gen usecase todos OpenTodos
#    added to  components/todos/todos_component.nuc
```

The manager reaches a use case only through the component's facade, where the command added `openTodos()`.

## 3. A second action of the manager

Add to `TodosManager`:

```nuclear
  @before(loading)
  @state(TodosState.full)
  showOpen() Result<TodoError, Todo[]>
    ~todos.openTodos()
```

## 4. Call it from the screen

A view calls a manager of its screen by its name: `TodosManager.showOpen()`. In
`components/todos/presentation/todos/todos_screen.nuc`:

| Platform | The line |
|---|---|
| mobile | `appBar = AppBar(title = Text("Todos"), actions = [TextButton(onPressed = () => TodosManager.showOpen(), child = Text("Only open"))]),` |
| web | `button(onClick = () => TodosManager.showOpen(), children = "Only open"),` after the `h1` |

## 5. Run it

```sh
nuclear check --json      # []
nuclear run               # mobile: nuclear device pixel7
```

Press "Only open": the list shows the loading state, then only the todos that are not completed.

## Next

- Lesson 3, a second screen: [mobile](../../platforms/mobile/docs/08-guides/lesson-mobile-screens.md), [web](../../platforms/web/docs/08-guides/lesson-web-screens.md).
- Every kind and what it is for: [kinds](kinds.md).
