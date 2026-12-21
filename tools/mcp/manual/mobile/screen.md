---
id: mobile/screen
title: screens and views (mobile): stateless, stateful, @screen, navigation, texts, popups
kinds: [screen, stateless, stateful, widget, navigation, page]
budget: 3400
---
# Screens and views

A view is `stateless` or `stateful`; a screen is a view with `@screen` in `presentation/<screen>/`. Only views use
`BuildContext` and navigate. UI classes are the toolkit's (`defs_show` before an unknown one), `name = value`.

```nuclear
@screen(route = "/characters", providers = [CharactersManager])
stateless CharacterListScreen
  build(context: BuildContext) Widget
    Scaffold(
      appBar = AppBar(title = Text("characters.list.title".tr())),
      body = CharactersStateBuilder<CharactersManager>(
        loading = () => Center(child = CircularProgressIndicator()),
        full = (list) => ListView.builder(
          itemCount = list.length,
          itemBuilder = (context, i) => ListTile(
            title = Text(list[i].name),
            onTap = () => context.pushTo(CharacterDetailScreen(id = list[i].id)),
          ),
        ),
        error = (e) => Center(child = Text(e.message)),
      ),
    )
```

- `@screen(route = "/x/:id", providers = [Manager], loggedIn = { forward: LoginScreen }, acl = { roles: [...],
  guards: [G], forward: DeniedScreen }, shell = { widget: MainShell, tab: 0 }, notFound = true,
  transition = ScreenTransition.fade)`. `:id` is a parameter of the screen.
- Inside a screen `Manager.method()` calls its provider; `<State>Builder<Manager>` has one callback per state
  (`initial`, `orElse` optional). Only the screen and its methods reach its managers: a widget or a dialog of its
  own gets a callback the screen fills (`onSave: (form: NewUserForm) => void`), else N0227.
- `stateful Name` has fields, `initState()` and `setState(() => ...)`. Shared widgets: `shared/widgets/`.
- Navigation: `context.goTo(Screen(...))` (replace), `~context.pushTo(Screen())` (stack, may return a value),
  `context.goBack(value)`. Never by address.
- Texts: `"users.list.title".tr()` reads `{"list": {"title": "Users"}}` of `assets/i18n/<locale>/users.json`
  (nested keys; the first part names the file); `"users.delete.message".tr({ "name": n })` fills `{name}`. The
  framework's own texts (Accept, Close, the forms' messages) come translated.
- Popups: `Popups.toast(context, text)`, `SynapsisDialog(header = ..., child = ...).show(context)`. Logs:
  `Log.d/i/s/w/e("message", data = {...})`.
- A lambda block as a named argument: `onPressed = () =>` + indented lines, then the next argument.
