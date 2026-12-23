---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [../07-reference/mobile.md, lesson-mobile-screens.md]
---
# Lesson 4: a form

By the end a button of the list opens a form that refuses a short title and sends a valid one to the API. You need
the app of [lesson 3](lesson-mobile-screens.md).

## 1. The action

The resource of lesson 1 only reads. The same command with `--actions` adds what is missing and keeps the rest:

```sh
nuclear gen resource todos Todo --source rest:https://jsonplaceholder.typicode.com --path todos \
  --fields "id:int title:string completed:boolean" --actions list,get,create
```

```text
   added to  components/todos/data/todo_repository.nuc
    created  components/todos/domain/usecases/create_todo.nuc
   added to  components/todos/todos_component.nuc
```

## 2. The screen and its state

```sh
nuclear make screen todos new_todo --route /new-todo
```

`presentation/new_todo/state_models/new_todo_state.nuc`:

```nuclear
// The states of the screen: the form until it is sent, then the todo the API answered.
NewTodoState
  (done: Todo, error: TodoError, loading: boolean)
```

`managers/new_todo_manager.nuc`:

```nuclear
// Sends a valid form to the component.
@stateModel(NewTodoState)
statemanager NewTodoManager
  (todos: TodosComponent)

  @state(NewTodoState.loading)
  loading()

  @before(loading)
  @state(NewTodoState.done)
  add(form: NewTodoForm) Result<TodoError, Todo>
    ~todos.createTodo(Todo(id = 0, title = form.title, completed = false))
```

## 3. The form model and its manager

The rules of a form belong to its screen. `presentation/new_todo/forms/new_todo_form.nuc`:

```nuclear
// The form of a new todo: its fields and their rules.
NewTodoForm
  @required
  @minLength(3)
  title: string
```

`managers/new_todo_form_manager.nuc` keeps its values and its errors:

```nuclear
// The state of the form: its values and the errors of its rules.
@form(NewTodoForm)
formmanager NewTodoFormManager
```

## 4. The screen

`new_todo_screen.nuc`. Until the form is sent the screen is in its `initial` state; `onSubmit` runs only with a
valid form:

```nuclear
// A form for one todo: SynapsisForm binds each field to NewTodoForm by its name.
@screen(route = "/new-todo", providers = [NewTodoManager, NewTodoFormManager])
stateless NewTodoScreen
  build(context: BuildContext) Widget
    Scaffold(
      appBar = AppBar(title = Text("New todo")),
      body = NewTodoStateBuilder<NewTodoManager>(
        initial = () => Padding(
          padding = EdgeInsets.all(24),
          child = SynapsisForm(
            manager = NewTodoFormManager,
            onSubmit = (form) => NewTodoManager.add(form),
            child = Column(children = [FormTextField("title", label = "Title"), SizedBox(height = 24), FormSubmit(child = Text("Add"))]),
          ),
        ),
        loading = () => Center(child = CircularProgressIndicator()),
        done = (todo) => Center(child = Text("Added: ${todo.title}")),
        error = (e) => Center(child = Text(e.message)),
      ),
    )
```

And the way in, the last argument of the `Scaffold` in `todos_screen.nuc`:

```nuclear
      floatingActionButton = FloatingActionButton(onPressed = () => context.pushTo(NewTodoScreen()), child = Icon(Icons.add)),
```

## 5. Run it

```sh
nuclear check --json      # []
nuclear device pixel7
```

Press `+`, send "ab": the field shows its error. Send "Paint the door": the screen says `Added: Paint the door`
(this practice API answers the todo and does not keep it).

## Next

- [Lesson 5: keep the data on the phone](lesson-local-database.md).
- Every rule, messages, and a check that asks the API while the user types:
  [the dialect's reference, forms](../../../../../nuclearlang/dialects/dart/docs/07-reference/flutter.md#6-14-forms-form-and-formmanager).
