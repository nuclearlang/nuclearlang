---
status: accepted
owner: Julian Molina
updated: 2026-12-22
related: [../03-adr/0001-a-native-interpreter-with-everything-built-in.md, ../../../nuclear-synapsis-framework/platforms/backend/docs/07-reference/backend.md]
---
# The backend platform in the interpreter

A project of the backend platform is written as [its reference](../../../nuclear-synapsis-framework/platforms/backend/docs/07-reference/backend.md)
says, and is not written differently for the interpreter. This file holds only what the interpreter adds: how a
project is run, and where its database is its own.

## Running a project

A project is the folder of its `config.nuc`. Every `.nuc` under it is one program; `build/` is not read, and
`config.nuc` configures the project without being a part of its program.

```sh
nuc run [folder] [--port 8000] [--host 127.0.0.1]   # serves the controllers; prints `listening on http://host:port`
nuc test [folder]                                    # runs the `tests` of `test/`
```

- `nuc run` opens the connections at start and serves until it is stopped. `--port 0` takes a free port.
- `nuc test` runs each `@test` with a new app, its database in memory and the environment of `testEnv`. It prints
  one line per test (`ok    Suite: what it checks`, `FAIL  Suite: what it checks: the error`) and a total; its
  exit status is 1 when a test fails.
- A declaration's kind is the word before its name; a declaration without one takes the kind of its folder in the
  platform's contract (`domain/models/` is a `model`), and `@entity` makes an entity.

## What is built in

| Kind or word | State |
|---|---|
| `appConfig` (`connections`, `guards`), `env`, `testEnv` | built in |
| `entity`, relations, `repository` (every query word of the reference) | built in, on SQLite, PostgreSQL, MySQL and MariaDB |
| a model and its rules, a body and a parameter read as their types | built in |
| `usecase`, `@transactional`, `appcomponent`, `service`, `aggregate` | built in |
| `controller`, the guards `NoOrigin` and `Token`, the one body of an error | built in |
| `listener`, `publish` (in the process) | built in |
| `tests`, `inject<X>()`, `expect`, `appClient()` over HTTP | built in |

What is not there yet is in [the roadmap](../01-product/roadmap.md).

## The database

- **The databases are compiled into `nuc`**: SQLite itself, and the clients of PostgreSQL and of MySQL and MariaDB.
  A project needs no program of the machine. `SQLite(file)` opens that file; `Postgres(url)`, `MySQL(url)` and
  `MariaDB(url)` connect to a server (`postgres://user:pass@host:port/db`), without TLS.
- **A column has its field's name** as Nuclear writes it (`projectId`, `createdAt`). The join table of a
  `@manyToMany` is `<table>_<field>` with the columns `<entity>_id`, in snake case.
- **The types of the columns** are the platform reference's for each database:

  | Field | SQLite | PostgreSQL | MySQL, MariaDB |
  |---|---|---|---|
  | `int` | `INTEGER` | `INTEGER` (a generated key: `SERIAL`) | `INTEGER` (`AUTO_INCREMENT`) |
  | `string` | `VARCHAR(n)` | `VARCHAR(n)`, `TEXT` | `VARCHAR(n)`, `MEDIUMTEXT`, `LONGTEXT` |
  | `boolean` | `BOOLEAN` | `BOOLEAN` | `BOOLEAN` |
  | `double` | `FLOAT` | `DOUBLE PRECISION` | `DOUBLE` |
  | `DateTime` | `DATETIME(6)` | `TIMESTAMP WITH TIME ZONE` | `DATETIME(6)` |
  | `bigint` | `EXACT TEXT` | `BIGINT` | `BIGINT` |
  | `bigdouble` | `EXACT TEXT(p,s)` | `NUMERIC(p, s)` | `DECIMAL(p, s)` |

  An instant is written and read in UTC on every database.
- **An exact column is compared and sorted by its value**: by the database where it is a number, and on SQLite with
  a collation of the interpreter (`EXACT`), used in its queries and never written in a table.
- **`createTables`** creates the table of each entity that has none; it never changes a table that exists.
- **`NUC_TEST_DATABASE`** (an address of a server) makes `nuc test` run on that server and not in memory: every
  table of the project's entities is removed and created before each test. `db-check.sh` uses it.
- **One connection serves the app.** A transaction keeps it for its thread until it ends; the other threads wait.
