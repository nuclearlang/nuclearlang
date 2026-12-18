---
id: client/model
title: model (mobile, web): the app's data and its JSON
kinds: [model]
platforms: [mobile, web]
budget: 2000
---
# model

In `domain/models/` (or `shared/models/`), no kind word. Only fields: `fromJson`, `toJson` and `==` are generated.

```nuclear
// A character of the API.
Character
  id: int
  name: string
  @key("image_url")
  imageUrl: string
  origin?: CharacterOrigin
```

- `@key("json_name")` when the JSON's name differs; `T?` for a field the API may leave out.
- Exact fields (`price: bigdouble`, `code: bigint`) are JSON texts both ways (`"0.3"`).
- Mobile: a converter (`@DateConverter`, or a `converter` in `shared/converters/`) for a value the JSON writes
  another way; `@primary` gives the model a table of the local database (`@entity("table")` names it), queried as a
  backend repository: `rules("mobile", ["repository"])`.
- Never write by hand the models of a backend of the workspace: its contract writes them (`contracts_update`); of
  another API: `gen_resource` from its real answer.
