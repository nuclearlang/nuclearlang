---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [../07-reference/web.md, onboarding-web.md]
---
# Lesson 3: screens and routes

By the end a click on a todo opens its own page, `/todos/1`, and "Back" returns to the list. You need the app of
[lesson 2](../../../../docs/08-guides/lesson-state.md).

## 1. Make the screen and its state

```sh
nuclear make screen todos TodoDetail
nuclear make statemanager todos TodoDetailManager --screen todo_detail
```

```text
  created components/todos/presentation/todo_detail/todo_detail.nuc
  created components/todos/presentation/todo_detail/managers/todo_detail_manager.nuc
  created components/todos/presentation/todo_detail/state_models/todo_detail_state.nuc
```

A name is declared once in a project: the screen is `TodoDetail` because `Todo` is the model.

## 2. Its states and its manager

They are written as in lesson 2. `state_models/todo_detail_state.nuc`:

```nuclear
// The states of the detail screen: each field is one.
TodoDetailState
  (full: Todo, error: TodoError, loading: boolean)
```

`managers/todo_detail_manager.nuc`: nothing runs when it is created, the screen says which todo.

```nuclear
// The state of the detail screen: the screen asks for the todo of its address.
@stateModel(TodoDetailState)
statemanager TodoDetailManager
  (todos: TodosComponent)

  @state(TodoDetailState.loading)
  loading()

  @before(loading)
  @state(TodoDetailState.full)
  load(id: int) Result<TodoError, Todo>
    ~todos.getTodo(id)
```

## 3. The screen

`:id` of the route is the screen's parameter. A `stateful` asks for its todo once, when it is shown.
`todo_detail.nuc`:

```nuclear
// One todo, at its own address.
@screen(route = "/todos/:id", providers = [TodoDetailManager])
stateful TodoDetail(id: int)
  initState() void
    TodoDetailManager.load(id)

  build() Element
    main(
      children = [
        button(onClick = () => goBack(), children = "Back"),
        TodoDetailStateBuilder(
          loading = () => p(children = "Loading..."),
          full = (todo) => article(children = [h1(children = todo.title), p(children = todo.completed ? "Completed" : "Open")]),
          error = (e) => p(className = "error", children = e.message),
        ),
      ],
    )
```

## 4. Go to it

Navigation names the screen, never the address. In `todos_screen.nuc`, the item of the list:

```nuclear
li(key = item.id, onClick = () => goTo(TodoDetail, id = item.id), children = item.title)
```

## 5. Run it

```sh
nuclear check --json      # []
nuclear run               # http://localhost:5173/todos
```

Click a todo: the address is `/todos/1` and the page shows its title and whether it is open.

## Next

- [Lesson 4: a page only for some](lesson-guards.md).
- Query parameters, the page of an unknown address and the other options of `@screen`:
  [the reference, screens and navigation](../07-reference/web.md#3-6-screens-and-navigation).
