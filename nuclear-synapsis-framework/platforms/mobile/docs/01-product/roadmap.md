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

- Notifications ([ADR-mobile-0008](../03-adr/0008-notifications-by-adapters.md)): a real push of any provider (no accounts
  here) and everything on iOS (the entitlement, the background modes, the app's identifier and the delegate's line are written, never built on a
  Mac). On an Android emulator ran: the permission, a scheduled one with the app closed, the tap that opens its
  route, and the release build of each provider starting with an example account.
- Hardware (`device_app`): a real Bluetooth accessory, a code read by the camera, iOS. On an Android emulator ran: the
  permissions given and refused, the radio off, a scan with nothing near, a photo.

## Pending

- **Notifications:** an icon of their own for Android's status bar (today the app's icon); actions and pictures; the
  Firebase values by environment; a push while the app is closed is an event only once the app is open.

- **An incoming call that rings with the app closed, on iOS** (asked by a product, 2026-12-29). The build writes the
  modes (`background(voip = true)`) and the push entitlement; nothing receives a VoIP push. It needs code in the app's
  delegate (PushKit's `PKPushRegistryDelegate`, which must show CallKit's screen at once or iOS stops the app), and a
  plugin's `ios_launch` writes only one line there: no `import`, protocol or method. To decide: a `calls` plugin of
  Synapsis with a runtime package of its own that registers PushKit in its Swift code (no change in the delegate, the
  same Nuclear for Android), or delegate templates in `[project.plugins.<name>.native]`. Either fixes the keys of the
  push, how the VoIP token reaches the backend and what accept and decline do. To test on a phone with a Mac: that the
  plugins are registered when a VoIP push starts the app with no window (the app's engine starts with its scene).

- **Found writing the skills library (2026-11-18)**: no plurals in `tr`; no portable words for location or in-app purchases.
- **Genkit:** interrupts (tool confirmations), middleware (retry), the Developer UI from `nuclear run`, the
  generators `nuclear g chat|flow|tools`, a persistent `Knowledge` (today in memory), multimodal parts (images)
  in chats.
- **The packages:** `synapsis` is on pub.dev since 0.111.0; the first version of the other six is published by hand by
  the user ([runbook](../06-runbooks/runtime-release.md)). `nuclear new` still takes them from the installation. No
  publisher is verified yet.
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
