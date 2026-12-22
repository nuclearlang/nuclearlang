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
| `appConfig` (`connections`, `guards`, `origins`, `maxBodySize`, `maxPageSize`), `env`, `testEnv` | built in |
| `entity`, relations, `repository` (every query word of the reference) | built in, on SQLite, PostgreSQL, MySQL and MariaDB |
| an HTTP repository (`@repository(path)`, `@get` ... `@delete` without a body) over `Http(baseUrl)`, HTTP and HTTPS | built in |
| a model and its rules, a body and a parameter read as their types, `@key` read and written | built in |
| `usecase`, `@transactional`, `appcomponent`, `service`, `aggregate` | built in |
| `controller`, the guards `NoOrigin` and `Token`, the one body of an error | built in |
| the contract and the OpenAPI document (`/.nuclear/contract.json`, `/.nuclear/openapi.json`, `/openapi.json`), made from the sources when the app is asked | built in |
| `listener`, `publish` (in the process) | built in |
| `Redis(url)`: `cacheGet`, `cacheSet` (`redis://`, or `rediss://` over TLS with `sslmode` and `sslrootcert` as a database's) | built in |
| `WebSocketServer(path)`: the controllers over one socket, `subscribe`, the events pushed | built in |
| `tests`, `inject<X>()`, `expect`, `appClient()` over HTTP and over the socket (`app.socket`) | built in |

What is not there yet is in [the roadmap](../01-product/roadmap.md).

## The database

- **The databases are compiled into `nuc`**: SQLite itself, and the clients of PostgreSQL and of MySQL and MariaDB.
  A project needs no program of the machine. `SQLite(file)` opens that file; `Postgres(url)`, `MySQL(url)` and
  `MariaDB(url)` connect to a server (`postgres://user:pass@host:port/db`).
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
- **`createTables`** creates the table of each entity that has none; it never changes a table that exists. A
  database that keeps its data changes by migrations: [migrations.md](migrations.md).
- **`NUC_TEST_DATABASE`** (an address of a server) makes `nuc test` run on that server and not in memory: every
  table of the project's entities is removed and created before each test. `db-check.sh` uses it.
- **A pool of connections serves the app**: at most 10 to a server (`?pool=4` in the address changes it), opened
  when they are needed; a request waits for one when all are in use, at most 30 seconds (`?pool_timeout=5`), and
  then it is an error. A transaction keeps its connection from its
  start to its end. A connection idle for 30 seconds is asked whether it still answers before it is used. SQLite
  has one connection: a file has one writer at a time.
- **A transaction a server refuses only because another ran at the same time** (a serialization failure, a
  deadlock, a row another changed since it was read) runs again from its start after a short wait, up to three
  times.

## An encrypted connection

What the app and a server say to each other is encrypted with TLS 1.3 or 1.2, compiled into `nuc`: AES-256-GCM,
AES-128-GCM and ChaCha20-Poly1305, with keys agreed by X25519 (alone or with ML-KEM-768, which a quantum computer
does not break), P-256 or P-384. The password is sent as the server asks: SCRAM-SHA-256 on PostgreSQL,
`caching_sha2_password` or `mysql_native_password` on MySQL and MariaDB.

`sslmode` in the address says how much is asked, with PostgreSQL's words on every server:

| `sslmode` | Encrypted | The server's certificate |
|---|---|---|
| `disable` | never | |
| `prefer` (when none is written) | when the server offers it | not checked |
| `require` | always, or no connection | not checked |
| `verify-ca` | always | comes from a known authority |
| `verify-full` | always | comes from a known authority and names the host of the address |

A known authority is one of the public ones compiled into `nuc`, or the certificates of the file
`sslrootcert=/path/ca.pem` (a server with an authority of its own). Only `verify-full` proves who the server is:
it is the one for a database reached over a network that is not the app's own.

A server that asks the app for a certificate of its own gets the one of `sslcert=/path/app.pem` with its key,
`sslkey=/path/app.key` (PEM files; the two go together).

```nuclear
Postgres(url = env("DATABASE_URL"))   // postgres://app:secret@db.example.com/store?sslmode=verify-full
```

When its first connection opens, the app says on its error output how it is encrypted, as the server reports it:
`database: Postgres, TLSv1.3 TLS_AES_256_GCM_SHA384`, or `not encrypted`.
