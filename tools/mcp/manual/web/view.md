---
id: web/view
title: views and screens (web): HTML functions, stateful, @screen, navigation
kinds: [screen, view, stateless, stateful, widget, navigation]
budget: 2500
---
# Views

A view's parameters are its props; `build() Element` (never omitted). Elements are HTML functions with the DOM's
attribute names (`className`, `onClick`, `onChange = (e) => ...`, `src`, `alt`) and `children` (a text, an
element or a list). No JSX, no `class =`, no positional text. A list of views passes `key`.

```nuclear
@screen(route = "/", providers = [CharactersManager])
stateless CharacterListScreen
  build() Element
    main(
      children = [
        CharactersStateBuilder(
          loading = () => p(children = "Loading..."),
          full = (list) => ul(children = list.map((c) => CharacterTile(key = c.id, character = c))),
          error = (e) => p(className = "error", children = e.message),
        ),
        button(onClick = () => CharactersManager.loadPage(2), children = "Next page"),
      ],
    )

stateful Counter(start: int = 0)
  count: int = 0

  initState() void
    count = start

  add() void
    setState(() =>
      count = count + 1
    )

  build() Element
    button(onClick = () => add(), children = "Clicked ${count}")
```

- `@screen(route = "/characters/:id", providers = [Manager], loggedIn = { forward: "/login" }, acl = { roles,
  permissions, forward: "/denied" }, notFound = true)`: `:id` is the screen's parameter; others from the query.
- Navigation by screen, never by address: `goTo(Screen, id = 7)`, `goBack()`. The `App` view of `main.nuc` is the
  router.
- Inside a screen `Manager.method()` calls its provider; elsewhere `inject<CharactersComponent>()`.
- A lambda that assigns is a block: `() =>` + indented lines. `if c x` in `children` keeps its place.
