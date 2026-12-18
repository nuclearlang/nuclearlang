---
id: backend/entity
title: entity (backend): a table, its columns and relations
kinds: [entity]
budget: 2500
allow: [N0308]
---
# entity

In `data/entities/`. `@entity("table")` names the table. Decorators go on the line ABOVE their field.

```nuclear
// The tasks of a project.
@entity("tasks")
Task()
  @primary(generated = true)
  id: int
  @column(length = 200)
  title: string
  done: boolean = false
  @created()
  createdAt?: DateTime
  @manyToOne(inverse = "tasks", onDelete = "cascade")
  project?: Project
  projectId?: int
```

- `@primary(generated = true)`: auto increment (`int`) or uuid (`string`). `@column(length, unique, nullable, name)`.
  `T?` is a nullable column; a default is the column's default. `@created()` / `@updated()` timestamps.
- A text holds `@column(length = n)` characters, 255 without; a long text is a larger `n` (no other word). Longer
  is refused with 409.
- Exact numbers: `bigint` (64 bits), `@column(precision = 40, scale = 20) rate: bigdouble` (30, 10 by default).
- Relations (the related entity is the field's type): `@manyToOne(inverse, onDelete)` on `x?: T` + a field `xId`;
  `@oneToMany(inverse)` on `xs?: T[]`; `@manyToMany(inverse)` + `@joinTable()` on one side;
  `@oneToOne(inverse, onDelete)` + `@joinColumn()` on one side. `onDelete`: "cascade", "set null", "restrict".
  A relation field is optional, loaded only by a query's `relations("tasks")`. Relate a row without loading the
  other: `Task(title = t, projectId = id)`.
- A changed field is a migration (`rules("backend", ["config"])`).
