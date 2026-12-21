---
id: arch/backend
title: The backend platform: layout, kinds, calls, plugins
budget: 3000
---
# Backend (fastapi, nestjs)

```
config.nuc                       synapsis(platform = "backend", dialect = "fastapi"), app(...), plugins(...), dependencies(...)
config/project_config.nuc        appConfig: connections, guards, origins
components/<c>/
  <c>_appcomponent.nuc           appcomponent: the facade, all other components see
  config/<c>_config.nuc          config: connections only this component uses
  data/entities/                 entity (tables)
  data/repositories/             repository
  domain/models/                 model (no word: the folder gives it)
  domain/usecases/               usecase, service, aggregate
  api/                           controller
  events/                        listener
  ai/                            tools, agent, graph; ai/states/: state
  mcp/                           mcp (an MCP server)
shared/                          what several components use
test/*_test.nuc                  tests
```

**Calls** (N0301, N0302): controller, tools, listener → appcomponent → usecase → repository / service / aggregate.
Another component sees only its `appcomponent`, `model`, `entity`, `tools`, `agent`, `state`, `graph`.
Dependencies are the typed constructor parameters, injected by type.

**Plugins** (`plugins(...)` in `config.nuc`; a kind of one not enabled is N0304 with the line to add): sqlite,
postgres, mysql, mariadb, redis, kafka, events, websocket, ai, openai, ollama, chroma, telemetry, mcp.

**Rules per kind:** `rules("backend", [...])`: entity, repository, model, usecase (also service, aggregate,
appcomponent), controller, config (connections, guards, origins, env, migrations), tests, events (listener,
publish, cache, WebSocket), ai (tools, agent, state, graph), mcp.

**Generators first:** `gen_resource` writes a resource's entity or HTTP repository, models, a use case per action,
the facade's aliases, the controller and its tests; `gen_usecase` wires a use case (alias and route);
`make` any other kind at its place.

**Commands:** `project_cmd {command: "install"}` once (and after `config.nuc` changes), `check`, `test`, `migrate`, `project_run`.
The build writes `.nuclear/contract.json` and `openapi.json`, served by the app: a mobile or web app generates
its models and repositories from it (`contracts(...)` + `contracts_update`). `GET /openapi.json` (OpenAPI 3.1) is
the API's documentation; the app serves no Swagger page.

A request's body is JSON; an invalid one answers 400 with one reason per field; errors answer their status
(`NotFound` 404, `Invalid` 400, `Unauthorized` 401, `Forbidden` 403, `Conflict` 409); what the database
refuses for integrity answers 409 `conflict`.
