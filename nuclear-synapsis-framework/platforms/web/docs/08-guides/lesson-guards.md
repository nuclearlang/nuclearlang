---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [../07-reference/web.md, lesson-web-screens.md]
---
# Lesson 4: a page only for some

By the end the page of one todo opens only for a member: a visitor is sent to `/login`, and the use case itself
refuses whoever is not one. You need the app of [lesson 3](lesson-web-screens.md).

## 1. A session

The session is a global service of the app, kept in the browser. Add it to `config/project_config.nuc`, after
`connections`:

```nuclear
  globals: Global[] = [
    SessionManager(timeout = 3600000),
  ]
```

Starting it is a use case, `components/todos/domain/usecases/sign_in.nuc`:

```nuclear
// Starts the session of a member; the session is kept in the browser.
usecase SignIn(session: SessionManager)
  exec(name: string) Result<TodoError, string>
    ~session.start({ "token": name, "values": { "member": true } })
    Ok(name)
```

```sh
nuclear gen usecase todos SignIn
```

## 2. The screen asks for a session

One argument of `@screen`, in `todo_detail.nuc`:

```nuclear
@screen(route = "/todos/:id", providers = [TodoDetailManager], loggedIn = { forward: "/login" })
```

## 3. Where the visitor is sent

```sh
nuclear make screen todos Login
```

`components/todos/presentation/login/login.nuc`:

```nuclear
// Where a visitor without a session is sent.
@screen(route = "/login")
stateless Login
  enter() void
    ~inject<TodosComponent>().signIn("ana")
    goTo(TodosScreen)

  build() Element
    main(children = [h1(children = "Members only"), button(onClick = () => enter(), children = "Enter as Ana")])
```

## 4. A guard on the use case

A screen can be skipped; a use case cannot. A guard is a check of your own:

```sh
nuclear make guard todos Member
#   created shared/guards/member.nuc
```

```nuclear
// Only a member reads one todo.
guard Member
  (session: SessionManager)

  canActivate() boolean
    session.value<boolean>("member") == true
```

And the use case names it, in `get_todo.nuc`:

```nuclear
// One todo by its id.
usecase GetTodo(repository: TodoRepository)
  @acl(guards = [Member])
  exec(id: int) Result<TodoError, Todo>
    ~repository.one(id)
```

## 5. Run it

```sh
nuclear check --json      # []
nuclear run
```

Click a todo: you are at `/login`. Press "Enter as Ana", click the todo again: its page opens.

## Next

- [Lesson 5: a library of npm](lesson-library.md).
- Roles, permissions and `@requires`: [the reference, session and access](../07-reference/web.md#3-8-session-and-access).
