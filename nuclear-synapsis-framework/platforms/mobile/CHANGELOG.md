# Changelog

All notable changes to synapsis-mobile are written here; versions follow [Semantic Versioning](https://semver.org).

## Unreleased

- **A repository's method may be called `send`, `attempt`, `recall`, `target` or `result`**: the runtime's own members
  are now `sendHttpRequest`, `attemptHttpRequest`, `recallHttpRequest` and `httpTarget`. Code that called them by hand changes the name.
- **`AwsPush(automatic = false)`**: the app registers the device itself with `register(null, { "session": session })`,
  for a route that asks for more than the token or takes devices only from a session.
- **A `stateful` view that handles a `Result` compiles**: Flutter and fpdart both export `State`.
- **`x!` on a field a null check narrowed** was written `x!!`, and `~load()!` asserted the future, not its value.
- **A `data` keeps its optional fields, defaults and static fields**, and a model its static fields.
- **Nuclear University, the mobile track**: four lessons that grow the onboarding's app (a detail screen, a form, the
  local database, tests and a device), `docs/08-guides/lesson-*.md`, after the lesson on state both app platforms
  share; the app they leave is `examples/university/todos_app_lessons`.
- **An app with no component yet passes `nuclear analyze`.** Its generated `synapsis.g.dart` registers nothing, and
  `flutter analyze` called the injector an unused variable: a warning in a file nobody may edit.
- **A form with a `DateTime` field saves.** Its text was cast to a `DateTime` (`v['at'] as DateTime`: a type error
  at the first save); it is now checked (`Rules.dateTime()`, the message `synapsis.form.dateTime`) and read
  (`Rules.asDateTime`) as a number field is.
- `Rules.asText`: an optional text field left empty is no value, so its request leaves it out instead of sending `""`
  that its rules refuse. `tester.pumpScreen` shows the screen inside a router: a screen that navigates (a splash after
  its time) shows the next one, never "No GoRouter found in context"; `settle: false` sees the splash itself.
- Exact numbers (ADR-lang-0015): a model's `bigint` / `bigdouble` fields are a JSON text both ways (`BigIntJson`,
  `BigDoubleJson`; a JSON number or another text is a `FormatException`); a local table compares and sorts their text
  by value (`LocalTable(exact:)`); a form validates their text (`Rules.bigint`, `Rules.bigdouble`) and its `@min` /
  `@max` compare exactly (`Rules.minExact`, `Rules.maxExact`); the runtime depends on `decimal`.
- Environments (spec 021): `env("NAME", "default")` in a mobile app reads the values of the environment it was built
  for, constants of the build (`nuclear build --env <name>`); a secret read by the app is N0311. The example
  `clean-flutter-project` reads `API_URL`.
- The flutter dialect's example `dart_extension` has its first comment in English (it was in Spanish), its output regenerated.
- Fixed: an `Http` connection whose `baseUrl` has no final `/` (`https://jsonplaceholder.typicode.com`, as `nuclear gen
  --source rest:<url>` writes it) sent every request to a wrong host. Found by the onboarding app `todos_app`.
- `examples/onboarding/todos_app` and the guide `onboarding-mobile.md`: a todos app made only by the tools.
- `nuclear add|remove <package>` is `flutter add|remove` (ADR-lang-0008); adding a package no longer fails in an app
  without the AI plugin.
- First public version.
- `[[generators]]` in the platform: `nuclear gen` writes a resource's models, repository, use cases, screen with its state manager and tests (ADR-codegen-0001).
- `[[generators.usecase]]`: `nuclear gen usecase` adds a use case's alias to its component's facade and, with `--calls`, writes a use case over a repository method (ADR-codegen-0001).
- `[[generators.resource]]`: the repository is merged (`merge = true`), so an action added to a resource that exists gets the members it lacks (ADR-developer-0001).
