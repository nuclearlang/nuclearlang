---
status: accepted
owner: Julian Molina
updated: 2026-12-22
related: [backend.md, ../03-adr/0002-the-interpreter-is-to-replace-the-dialects.md]
---
# The migrations of a database

The rules of migrations are the backend platform's (its reference, §2.8): what `make` compares, the names, the
renames, the history, the transactions, what each command prints. This document holds what the interpreter adds:
its command and the form of a migration's file.

```sh
nuc migrate make "notes on tasks"       # one migration: what the entities changed since the migrations of the folder
nuc migrate make "shops are stores" --rename shops=stores --rename orders.shopId=storeId
nuc migrate                             # applies the pending ones (also: nuc migrate up)
nuc migrate --to <migration>            # applies the pending ones up to that one
nuc migrate down                        # reverts the last one applied
nuc migrate down --to <migration>       # reverts every one applied after that one
nuc migrate status                      # every migration of the folder: applied or pending
```

Every command takes `--project <folder>` (the current folder without it); `up` and `down` take `--fake` and
`--transaction all|each|none`. A refused command prints `error: ...` and ends with exit code 1.

## A migration is a file of Nuclear

`migrations/<timestamp>_<message>.nuc` has two functions: `up` does the steps and `down` undoes them. It is written
once by `make` and then it is the project's. It is a program of its own: it is not part of the app.

```nuclear
up() void
  createTable("shops", [Column("id", "int", primary = true, generated = true), Column("name", "string", length = 40)])
  addColumn("orders", Column("shopId", "int"))
  addKey("orders", Key("shopId", "shops", "id", onDelete = "cascade"))

down() void
  dropKey("orders", "shopId")
  dropColumn("orders", "shopId")
  dropTable("shops")
```

| Step | Does |
|---|---|
| `createTable(name, columns, keys = [])` | A table with its columns and its foreign keys |
| `dropTable(name)` | Removes a table |
| `addColumn(table, column)` | A new column |
| `dropColumn(table, name)` | Removes a column, and its foreign key |
| `changeColumn(table, column)` | The column of that name becomes this one: type, length, required, default, unique |
| `renameTable(old, new)` | Renames in place: the rows and the keys that point there are kept |
| `renameColumn(table, old, new)` | Renames in place |
| `addKey(table, key)` | A foreign key |
| `dropKey(table, column)` | Removes the foreign key of a column |

- `Column(name, type, length = 255, precision = 30, scale = 10, nullable = false, unique = false, primary = false,
  generated = false, clock = false, default = null)`: `type` is Nuclear's (`int`, `string`, `boolean`, `double`,
  `DateTime`, `bigint`, `bigdouble`), and the column is made with the database's type of the table in
  [backend.md](backend.md). `default` is the default as Nuclear writes it (`"false"`, `"2"`, `"\"pending\""`);
  `clock` is a `@created` or `@updated` column.
- `Key(column, table, target = "id", onDelete = null)`.
- A unique is named `uq_<table>_<column>` and a foreign key `fk_<table>_<column>`; a renamed table or column keeps
  the names its constraints had.
- SQLite changes a table by making it again: the new table, the rows copied, the old one dropped. It adds a column
  that is not unique, and renames, in place.
- An exact column whose precision or scale changes keeps its values rounded to the new scale, half away from zero,
  on every database; a value with more digits than the column takes stops the migration.
- `createTables` makes the tables with the same statements a migration does.
