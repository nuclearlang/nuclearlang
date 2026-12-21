---
id: backend/config
title: config (backend): connections, guards, origins, environments, migrations
kinds: [appConfig, config, connections, migrations, env]
budget: 3000
---
# Configuration

`config/project_config.nuc` (`appConfig`) and `components/<c>/config/` (`config`): opened at start, never by hand.

```nuclear
appConfig ProjectConfig
  connections: Connection[] = [
    SQLite(file = env("DATABASE", "app.sqlite"), createTables = true),
    Http(baseUrl = env("API_URL", "https://rickandmortyapi.com/api")),
  ]
  guards: Guard[] = [Token(value = env("APP_TOKEN"), header = "X-Token")]
  origins: string[] = ["http://localhost:5173"]
```

| Connection | Plugin |
|---|---|
| `SQLite(file, createTables)` | sqlite |
| `Postgres(url)` `MySQL(url)` `MariaDB(url)` | postgres mysql mariadb |
| `Redis(url)` · `Kafka(servers, group)` | redis · kafka |
| `Ollama(model, baseUrl)` `OpenAI(model, apiKey)` `Embeddings(model)` | ollama openai (and ai) |
| `Chroma(collection, embeddings, url)` | chroma |
| `Http(baseUrl, headers, timeout)` | none: another API for the HTTP repositories |
| `WebSocketServer(path)` | websocket (and events) |

- A connection has a `name` (`"default"`); a kind picks another with `connectionName`.
- Guards check every route and `/mcp`, headers only: `Token(value, header = "Authorization")` (401), `NoOrigin()` (403).
- `origins`: the web apps whose browsers may call it (CORS). In development (`project_run`) every local address is
  allowed already.
- Limits: `maxBodySize: int` (1 MB), `maxPageSize: int` (100). The app listens on 127.0.0.1 (`HOST`, `PORT`).
- `env("NAME", "default")` (`env("NAME")`: required): values in `.env`, `.env.<environment>`, `.env.local`, the
  keyring for secrets (`env` tools of the `cli` set). Tests: `testEnv(NAME = "value")` in `config.nuc`.
- A package the platform does not bring: `install_dependency` (`dependencies(...)` of `config.nuc` + typed defs).

## Migrations

Change the entity, then `migrate` with `make: "<message>"` writes one migration (the entities minus the last
one); read what it drops; `migrate` applies it, `down` reverts, `status` lists. A renamed table or column:
`rename: ["shops=stores", "orders.shop_id=store_id"]` (the database's names), or its data is dropped. Never write a
migration by hand. `createTables = true` is for development only.
