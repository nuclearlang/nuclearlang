---
id: mobile/screen
title: screens and views (mobile): stateless, stateful, @screen, navigation, texts, popups
kinds: [screen, stateless, stateful, widget, navigation, page]
budget: 4600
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
  (`initial`, `orElse` optional). Only the screen reaches its managers: `build`, a method of the screen that
  takes `context: BuildContext` and every method of a `stateful` screen (else N0228); a widget or a dialog of its
  own gets a callback the screen fills
  (`onSave: (form: NewUserForm) => void`), else N0227.
- **A `<State>Builder` callback only returns a widget**: a toast, `goBack` or a popup there runs while Flutter
  builds and it refuses it. A form of a list is a state of the same screen (`editing(user)` shows it in the body;
  saving goes back to `full`). A message after a success: the manager publishes an event and the screen listens:

```nuclear
// in UsersManager.save, after the repository answered: Events.publish(UserSaved(name = form.name))
@screen(route = "/users", providers = [UsersManager, UserFormManager])
stateless UsersScreen
  build(context: BuildContext) Widget
    Scaffold(
      floatingActionButton = FloatingActionButton(onPressed = () => openForm(context, null), child = Icon(Icons.add)),
      body = EventListener<UserSaved>(
        onEvent = (context, e) => Popups.toast(context, "users.saved".tr({ "name": e.name }), type = PopupType.success),
        child = UsersStateBuilder<UsersManager>(
          full = (users) => ListView(children = users.map((u) => ListTile(title = Text(u.name), onTap = () => openForm(context, u)))),
          editing = (user) => userForm(context, user),
          error = (e) => Center(child = Text(e.message)),
        ),
      ),
    )

  // fills the form, then shows it: the manager's state `editing`
  openForm(context: BuildContext, user: User?) void
    UserFormManager.reset()
    if user != null
      UserFormManager.change("name", user!.name)
    UsersManager.edit(user)

  // the form in the body; saving makes the state `full` again
  userForm(context: BuildContext, user: User?) Widget
    SynapsisForm(
      manager = UserFormManager,
      onSubmit = (form) => UsersManager.save(user, form),
      child = Column(children = [FormTextField("name", label = "users.form.name".tr()), FormSubmit(child = Text("users.form.save".tr()))]),
    )
```
- `stateful Name` has fields, `initState()` and `setState(() => ...)`. Shared widgets: `shared/widgets/`.
- Navigation: `context.goTo(Screen(...))` (replace), `~context.pushTo(Screen())` (stack, may return a value),
  `context.goBack(value)`. Never by address.
- Texts: `"users.list.title".tr()` reads `{"list": {"title": "Users"}}` of `assets/i18n/<locale>/users.json`
  (nested keys; the first part names the file); `"users.delete.message".tr({ "name": n })` fills `{name}`. The
  framework's own texts (Accept, Close, the forms' messages) come translated. Each language is listed in
  `Translations(locales = ["en", "es"])` of `config/project_config.nuc`; one not listed is never read.
- Popups (from an event handler or an `EventListener`): `Popups.toast(context, text, type = PopupType.success)`
  (`info`, `success`, `warning`, `danger`), `~Popups.confirm(context, title, text)`. Logs:
  `Log.d/i/s/w/e("message", data = {...})`.
- A lambda block as a named argument: `onPressed = () =>` + indented lines, then the next argument (no `,`).
