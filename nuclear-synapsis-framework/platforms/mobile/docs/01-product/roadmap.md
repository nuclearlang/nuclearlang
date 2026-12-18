---
status: accepted
owner: Julian Molina
updated: 2026-11-16
related: [03-adr/README.md, 02-architecture/runtime.md, 02-architecture/local-database.md, 05-standards/testing.md]
---
# Roadmap

The pending work of the mobile platform and its runtime packages. A done item is deleted. What is pending in how
the `flutter` dialect writes code is in the roadmap of the
[`dart` dialect project](../../../../../nuclearlang/dialects/dart/AGENTS.md), which also tracks the `material_ui`
deprecation that turns `flutter analyze` of `packages/synapsis` red with the newest Flutter stable. What is to
design with the user for Synapsis as a whole (logs, TDD, the linter, what is mandatory in `main.nuc`) is in the
[framework's roadmap](../../../../docs/01-product/roadmap.md).

## Untested

- Not run since the tree became one repository (spec 008): `analyze-flutter.sh` and the Dart runtimes' tests.

Done; each needs a manual test.

- A real phone; macOS.
- Rules of [ADR-mobile-0007](../03-adr/0007-accepted-rules-of-events-guards-forms-and-state.md) and
  [ADR-mobile-0002](../03-adr/0002-screens-routes-dialogs-and-splash.md) on a device: an event published from a real
  workmanager task (tested only with `Isolate.run`), screen transitions as seen on screen, the back button of a
  nested route on Android.
- The local database ([ADR-mobile-0006](../03-adr/0006-local-database.md)) on a real device and on web: the AES key
  in the secure storage, the hive files in the app's support folder, IndexedDB and WebCrypto on web, data surviving
  a restart, `LocalDatabase(encrypted = false)` writing plain boxes, Linux without libsecret. Only in-memory boxes
  ran.
- Genkit (ADR-synapsis-0004): Firebase AI, Google AI, Vertex AI, OpenAI's and Anthropic's real services (no keys); the
  chat screen on a device. FirebaseAI needs `flutterfire configure` in the app (not automated by the CLI).
- Exact numbers (ADR-lang-0015) on a phone and a desktop: they ran in the runtime's tests, in a generated app's
  tests and as a web page against a fastapi backend (2026-11-24), never on Android, iOS or a desktop build.

## Pending

- **A release APK cannot reach its backend** (found by two agents on 2026-12-18): the generated Android project
  declares `android.permission.INTERNET` only in its `debug` and `profile` manifests, so the release build of an app
  with an `Http` connection has no network. Wanted: the permission in the main manifest when the app has a
  connection.
- **An app cannot change its backend's address while it runs** (found by an agent on 2026-12-18, a request with "a
  settings screen to enter the backend's URL and test the connection"): `Http(baseUrl = env(...))` is fixed at the
  start, so the agent reached into the target's client (`Synapsis.connection<Http>("api").dio.options.baseUrl`) and
  added `shared_preferences` to keep the URL. Wanted: the connection's address changed from Nuclear and kept on the
  device, with no target name in the app's code.

- **Found writing the skills library (2026-11-18)**: no plurals in `tr`; no portable words for push notifications, location or in-app purchases.
- **Genkit:** interrupts (tool confirmations), middleware (retry), the Developer UI from `nuclear run`, the
  generators `nuclear g chat|flow|tools`, a persistent `Knowledge` (today in memory), multimodal parts (images)
  in chats.
- **The packages:** publish `synapsis` on pub.dev; then `nuclear new` uses the published version. The
  `repository` field of both pubspecs names `github.com/nuclearlang/nuclearlang/...`.
  TODO(human): which `repository` URL do the pubspecs take now that the packages live in the one `nuclear`
  repository? And is the package's license MIT (its README and [synapsis.md](../07-reference/synapsis.md)) or
  Apache-2.0 (its `LICENSE` file)?
- `WebSocket` uses `dart:io`: it does not work on web.
- A splash's `onLoad` has no timeout.
- **Exact numbers** (ADR-lang-0015): a model's `bigint[]` / `bigdouble[]` field is read and written as texts, but a
  local table compares only a single exact field by value (a list of them is compared as JSON); a model's list field
  with a default (`tags: string[] = []`) gives a constant constructor a non-constant default (`flutter analyze`
  error), whatever its type (found 2026-11-24).
- **Ideas:** `@changed("field")` in forms, plurals in messages and translations, a warning for a missing
  translation key, `nuclear g form`.
- **Limits of the local database** ([ADR-mobile-0006](../03-adr/0006-local-database.md)):
  - a GET under `saveLocal` whose model has no `@primary` fails at run time (a compile-time diagnostic would need
    the emitter to check `fields_decor` against a rule of the dialect);
  - `local = false` cannot opt a method out of `saveLocal` (templates compare no values);
  - no `isNull` operator (the word is the `flutter_test` matcher in the dialect's auto-imports: a `[functions]`
    shortcut is refused by `N0204`; a plain `null` in `where` does it);
  - `Page<T>` answers are not saved;
  - `@column` options (`length`, `unique`, `index`) have no meaning in a document store;
  - a `LocalTable` keeps its box in memory (hive);
  - switching `encrypted` after the first run needs the tables cleared.
