---
id: client/repository
title: repository (mobile, web): HTTP calls, cache, local tables, pushed events
kinds: [repository]
platforms: [mobile, web]
budget: 2500
---
# repository

In `data/`. Each method WITHOUT a body and with an HTTP decorator is a call; always awaited by the caller (`~`).

```nuclear
@repository(path = "character")
repository CharacterRepository
  @get(path = ":id")
  getOne(id: int) Result<CharacterError, Character>

  @get
  getPage(page: int, name: string = "") Result<CharacterError, Page<Character>>

  @post(retry = 1)
  save(character: Character) Result<CharacterError, Character>
```

- `path` is added to the connection's `baseUrl`; `:name` takes that parameter; the others go to the query (GET,
  DELETE) or the body (POST, PUT, PATCH). `@path` `@query` `@body` force a place.
- A `Result` method turns a failure into its `Err`. GET, PUT, DELETE retry transient failures; POST and PATCH only
  with `retry = n`. `headers = {...}` on a method; `connection = "name"` on the repository.
- Cache: `@get(cache = true, ttl = ...)`; mobile `ttl = Duration(minutes = 10)`, web milliseconds (`600000`).
- Mobile local database: `@repository(path, saveLocal = true)` keeps what GETs answer (models with `@primary`) and
  adds `<method>AsLocal()`; a method WITH a body queries the table:
  `~local<Character>().orderBy("id", desc = true).limit(n).getMany()` (the backend's query words).
- Web: what a WebSocket connection pushes is `@on("topic") saved() Stream<Character>`, passed on by a use case
  without `~`; a manager listens with `listen(characters.saved(), (c) => loadPage(1))`.
