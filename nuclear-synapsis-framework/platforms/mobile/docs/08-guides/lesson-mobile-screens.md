---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [../07-reference/mobile.md, onboarding-mobile.md]
---
# Lesson 3: screens and navigation

By the end a tap on a todo opens its own screen, and back returns to the list. You need the app of
[lesson 2](../../../../docs/08-guides/lesson-state.md).

## 1. Make the screen

```sh
nuclear make screen todos todo_detail --route "/todos/:id"
```

```text
  created components/todos/presentation/todo_detail/state_models/todo_detail_state.nuc
  created components/todos/presentation/todo_detail/managers/todo_detail_manager.nuc
  created components/todos/presentation/todo_detail/todo_detail_screen.nuc
```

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
`todo_detail_screen.nuc`:

```nuclear
// One todo, at its own address.
@screen(route = "/todos/:id", providers = [TodoDetailManager])
stateful TodoDetailScreen(id: int)
  initState() void
    TodoDetailManager.load(id)

  build(context: BuildContext) Widget
    Scaffold(
      appBar = AppBar(title = Text("Todo ${id}")),
      body = TodoDetailStateBuilder<TodoDetailManager>(
        loading = () => Center(child = CircularProgressIndicator()),
        full = (todo) => ListTile(title = Text(todo.title), subtitle = Text(todo.completed ? "Completed" : "Open")),
        error = (e) => Center(child = Text(e.message)),
      ),
    )
```

## 4. Go to it

Navigation names the screen, never the address. In `todos_screen.nuc`, the item of the list:

```nuclear
ListTile(title = Text(items[index].title), onTap = () => context.pushTo(TodoDetailScreen(id = items[index].id)))
```

`pushTo` puts the screen on top of the list, so the back button returns to it.

## 5. Run it

```sh
nuclear check --json      # []
nuclear device pixel7
```

Tap a todo: its screen shows its title and whether it is open.

## Next

- [Lesson 4: a form](lesson-form.md).
- Tabs, transitions and what a screen gives back: [the dialect's reference, screens and routes](../../../../../nuclearlang/dialects/dart/docs/07-reference/flutter.md#6-9-screens-and-routes).
