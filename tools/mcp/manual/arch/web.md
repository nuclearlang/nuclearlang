---
id: arch/web
title: The web platform: layout, kinds, calls, connections
budget: 3000
---
# Web (react)

Only `.nuc` files and `public/`; the app is generated in `build/app` (never edited). The words are the mobile
platform's (`repository`, `usecase`, `appcomponent`, `statemanager`, `@screen`); the views are HTML functions.

```
main.nuc (the App view: the router)  config.nuc  config/ (appConfig)  public/ (styles.css, favicon.svg)
shared/ models/ events/ components/ guards/ screens/
components/<c>/<c>_component.nuc        appcomponent: the facade
components/<c>/data/                    repository
components/<c>/domain/models/           model (no word)
components/<c>/domain/usecases/         usecase      components/<c>/domain/services/   service
components/<c>/presentation/<screen>/   <screen>_screen.nuc, managers/, state_models/ (no word), widgets/
test/                                   tests (no word)
```

**Calls** (N0301, N0302): screen → statemanager → appcomponent → usecase → repository / service.

**Connections:** `Http(baseUrl = env("API_URL", "http://127.0.0.1:8000/"))`; real time is configuration:
`WebSocket(url = "ws://host/ws")` instead, the repositories stay as they are. In a workspace, development calls the
workspace's backend by itself. `env(...)` values are constants of the build (a secret is N0311).

**Rules per kind:** `rules("web", [...])`: model, repository, usecase, state, view (stateless, stateful, screen,
navigation), global (event, guard), tests.

**Not in this version:** forms, translations, the local database, plugins and AI kinds.

**Generators first:** `gen_resource` with `screen`; a client of a Synapsis backend: `contracts(...)` in
`config.nuc` + `contracts_update`. `make` any kind at its place.

**Commands:** `check`, `test`, `project_run` (a development server). The same build mounts in a host page:
`mount(element, { bridge, path })`.
