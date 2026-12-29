---
id: arch/mobile
title: The mobile platform: layout, kinds, calls, connections
budget: 3200
---
# Mobile (flutter)

Only `.nuc` files and `assets/`; the app is generated in `build/app` (never edited). Views use the UI toolkit's
classes (`Text`, `Scaffold`, `Icons.add`) with `name = value` arguments: `defs_show` before an unknown one.

```
main.nuc  config.nuc  config/ (appConfig)  assets/i18n/<locale>/<component>.json
shared/ widgets/ events/ models/ components/ guards/ converters/ screens/
components/<c>/<c>_component.nuc        appcomponent: the facade
components/<c>/data/                    repository
components/<c>/domain/models/           model (no word)
components/<c>/domain/usecases/         usecase (also service, aggregate)
components/<c>/presentation/<screen>/   <screen>_screen.nuc, managers/, state_models/ (no word), forms/ (no word)
test/                                   tests (no word)
```

**Calls** (N0301, N0302): screen → statemanager → appcomponent → usecase → repository / service. Another component
sees only the appcomponent, models, events, guards, global components and screens. Only views use `BuildContext` and
navigate.

**Connections** (`config/project_config.nuc`): `Http(baseUrl = env("API_URL", "http://127.0.0.1:8000/"))` for the
backend; also `WebSocket`, `Database`, `Storage`. `env(...)` values are constants of the build: a secret read by
the app is N0311.

**Rules per kind:** `rules("mobile", [...])`: model, repository, usecase (appcomponent, service), state (state
model, statemanager), screen (stateless, stateful, widget, navigation, texts), forms, global (event, component,
session, guard), app (main.nuc, the theme, the splash, tabs, dialogs and popups), device (app id, permissions, background, plain http, the
backend's address, release), hardware (camera, codes, Bluetooth), notifications, tests, genkit.

**Generators first:** `gen_resource` with `screen` writes a resource's models, HTTP repository, use cases, facade,
a list screen with its manager and state model, and a test; a client of a Synapsis backend gets its models and
repositories from the backend's contract (`project_new {backend}`), then `gen_resource {source: "contract",
screen}` writes its use cases, the screen with its form, the events and the tests, and `gen_connection` the settings
of the backend's address. `make`: screen, statemanager, statemodel, usecase, repository, model, event, guard, widget,
page, test.

**Plugins:** `genkit` with `googleAI`, `firebaseAI`, `vertexAI`, `openAI`, `anthropic`; `notifications` with `firebasePush`,
`awsPush`, `oneSignalPush`, `airshipPush` or `pushwooshPush`.

**Commands:** `check`, `test`, `project_cmd {command: "analyze"}` (the analyzer on the generated app), `project_run` on a device
(`devices_list`). Flutter missing: `project_cmd {command: "doctor"}`, then the user runs `nuclear setup flutter` (it installs Flutter: their yes).
