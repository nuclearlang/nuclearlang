---
id: plans/client-of-backend
title: "Plan: the app (mobile, web) of a Synapsis backend"
budget: 2000
---
# Plan: the app of a backend

1. `project_new {platform: "mobile"}` (or web) in the backend's workspace.
2. `config.nuc`: `contracts(api = "../<backend folder>")`; `config/project_config.nuc`: `Http(connectionName = "api",
   baseUrl = env("API_URL", "http://127.0.0.1:8000/"))`. `contracts_update`: `contracts/api/` gets the models and
   repositories (never written by hand; a backend change is a build error here).
3. A use case per action the app needs: `gen_usecase {component, name, calls: "UsersRepository.create"}` (written and
   wired). Own rules: `rules(platform, ["usecase"])`.
4. Each screen: `make {kind: "screen", component, name}`, then the state model, the manager, the view:
   `rules(platform, ["state", "screen"])` (web: `"view"`). Forms (mobile): `rules("mobile", ["forms"])`; the model's rules
   come from the backend.
5. The app around them (`main.nuc`, the Material 3 theme, the splash, tabs, a delete confirmed):
   `rules("mobile", ["app"])`.
6. Tests first for each manager (`@states`) and screen (`@widget`): `rules(platform, ["tests"])`.
7. `check`, `test`, `project_run` with the backend running (`project_run` on it first); the app calls it in
   development by itself.
8. Mobile: what the device must allow (permissions, plain http to the backend, its address, the release build):
   `rules("mobile", ["device"])`.
