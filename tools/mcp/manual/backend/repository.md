---
id: backend/repository
title: repository (backend): queries over an entity, or another API
kinds: [repository]
budget: 2500
---
# repository

In `data/repositories/`. `NameRepository` works on `Name`, an entity the project declares (or
`@repository(Entity)`; none of that name: N0230); it brings `find(id)` (`Err(NotFound)` when absent),
`findAll()`, `save(entity)`, `remove(id)`. Each method's lines build ONE query; the last line runs it.

```nuclear
repository TaskRepository
  byTitle(title: string) Result<Error, Task>
    where({ "title": title })
    getOne()

  search(text: string) Task[]
    where({ "title": icontains(text), "done": false })
    orderBy("id", desc = true)
    getMany()

  page(page: int, size: int = 20) Page<Task>
    orderBy("id")
    paginate(page, size)
```

- Build: `where({...})` (equality or the functions `gt gte lt lte ne like ilike contains icontains oneOf isNull
  between`, never `{ "gte": x }`), `orderBy(field, desc = true)`, `limit(n)`, `offset(n)`, `relations("a", "a.b")`.
- Run: `getOne()` (Result), `getMany()`, `paginate(page, size)` (`Page<T>`: items, page from 1, size, total,
  pages), `count()`, `exists()`, `update({...})`, `delete()`.
- A client's search text goes to `icontains(text)`, never into a `like` pattern.
- Callers await: `~tasks.byTitle(t)`; the chain works outside too: `~tasks.where({ "title": t }).exists()`.

## Over another API

```nuclear
@repository(path = "character")
repository CharacterRepository
  @get(path = ":id")
  one(id: int) Result<Error, Character>

  @get
  page(page: int) Result<Error, CharacterPage>
```

Methods WITHOUT a body; `@get` `@post` `@put` `@patch` `@delete`; `:name` takes the parameter, the rest go to the
query (GET, DELETE) or the JSON body. The `Http(baseUrl)` connection serves it. Prefer `gen_resource` with
`source: "rest:<url>"`: it writes the models from the real answer.
