---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [../07-reference/backend.md, lesson-second-dialect.md]
---
# Lesson 7: keep the data, migrations

By the end the database changes without losing a row: a migration makes the tables, a second one adds a column, and
you revert and apply it again. You need the app of [lesson 6](lesson-second-dialect.md); the lesson shows it with
the `fastapi` dialect.

## 1. Stop making the tables at the start

Until now the app made its tables when it started. A database that keeps its data changes only by migrations: take
`createTables` out of `config/project_config.nuc`, and delete the development database once more.

```nuclear
    SQLite(file = env("DATABASE", "app.sqlite")),
```

```sh
rm -f build/app.sqlite
```

## 2. The first migration

```sh
nuclear migrate make "projects and todos"
# wrote .../migrations/versions/20261223010127_projects_and_todos.py
nuclear migrate status
# pending  20261223010127_projects_and_todos
nuclear migrate
# applied 20261223010127_projects_and_todos
```

`make` compares the entities with the migrations of the folder and writes the difference. `migrations/` is the
project's: it goes to your repository with the `.nuc` files.

## 3. Change an entity

In `data/entities/todo.nuc`, after `completed`:

```nuclear
  priority: int = 2
```

```sh
nuclear migrate make "priority on todos"
nuclear migrate
# applied 20261223010129_priority_on_todos
```

The default of the field is the default of the column, so the rows that were there get `2`.

## 4. Revert and apply

```sh
nuclear migrate down
# reverted 20261223010129_priority_on_todos
nuclear migrate
# applied 20261223010129_priority_on_todos
nuclear migrate status
# applied  20261223010127_projects_and_todos
# applied  20261223010129_priority_on_todos
```

```sh
nuclear test              # 13 passed
nuclear run
curl -X POST localhost:8000/todos -H 'content-type: application/json' -d '{"title":"Paint the door","completed":false}'
# {"id":1,"title":"Paint the door","completed":false,"priority":2,"projectId":null}
```

A migration is made with one dialect and belongs to it: choose the dialect before the first one.

## Next

- [Lesson 8: give it to your apps](contracts.md) and [lesson 9: add an AI agent](agents-and-graphs.md).
- Renames that keep the rows, `--to`, `--fake` and every rule: [the reference, migrations](../07-reference/backend.md#migrations-of-the-database-adr-backend-0001-adr-backend-0002).
