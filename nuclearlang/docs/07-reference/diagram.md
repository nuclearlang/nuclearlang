# The project diagram: `.nuclear/diagram.nucd`

Every tool that builds or checks a project (`nuclear build`, `nuclear check`, an editor when a file of the project is
opened or saved) writes `.nuclear/diagram.nucd`, next to the [project card](projects.md): the whole project as a text a
program draws. *Nuclear Diagrams* of VS Code draws it; another tool may too. It is derived from the code, never edited
by hand, and rewritten when it changes. It is the same for every dialect of the platform. Tests are not in it.

## 1. The text

The first line is `diagram 1`, the version of this format. Then one fact per line:

```text
keyword name key=value key=value "text"
```

- Two spaces of indentation put a line inside the one above it.
- A name or a value with a space, a quote, a `\` or an `=` is written in quotes, as a JSON string
  (`sign="(id: int) Task"`); a plain word has none.
- The last text, in quotes and with no key, is what people read: a description (the doc comment), or what a view shows.
- A reader skips a keyword or a key it does not know. A change it could not skip raises the version.

```text
diagram 1
app tasks_api platform=backend

component tasks
  node TasksController kind=controller file=components/tasks/api/tasks_controller.nuc line=3 end=27 "The CRUD of tasks."
    param tasks type=TasksAppComponent
    method one line=13 end=15 sign="(id: int) Result<Error, Task>" route="GET /tasks/{id}"
  node Task kind=entity file=components/tasks/data/entities/task.nuc line=2 end=19
    field title line=6 type=string

system client kind=person "Who calls the API"
system SQLite kind=database

link client -> TasksController calls
link TasksController.one -> TasksAppComponent.task calls
link CreateTask.exec -> TaskEvents.onCreated publishes "tasks.created"
link TaskRepository -> SQLite stores
```

The order is always this one: `app`, the groups with their nodes, the systems, the links.

## 2. The keywords

| Keyword | Inside | What it is | Keys |
|---|---|---|---|
| `app` | — | the project | `platform` (`backend`, `mobile`, `web`; absent without one) |
| `component` | — | a component of the app: a folder of `components/` | |
| `folder` | — | any other folder of the project (`config`, `shared`); `.` is the project's own | |
| `node` | a group | a declaration: a module, an enum, a function | `kind`, `file`, `line`, `end`, `route` (a screen's address) |
| `param` | a node | what its constructor receives | `type` |
| `field` | a node | an attribute | `line`, `type` |
| `method` | a node | a method, or an alias (`sign=()`) | `line`, `end`, `sign`, `route` (`VERB /path`: what it answers, or what it asks in an HTTP repository) |
| `view` | a method, a view | what a `build` draws, nested as it is written | `slot`, `node`, `on`, `opens`, `calls` (§3) |
| `system` | — | what is outside the app | `kind`, `at` |
| `link` | — | a relation (§4) | |

`file` is relative to the project, with `/`; `line` and `end` are its first and last line, from 1. Two declarations with
the same name are written with their file: `components/a/item:Item`.

`system` kinds: `person` (`user`, who uses the app; `client`, who calls the API; `agent`, the AI agent that calls an
`mcp`), `database`, `api`, `socket`, `queue`, `cache`, `storage` and `model` (an AI model). They come from the
connections of `config/project_config.nuc`; a connection with a name is `Http:<name>`. `device` is what an app keeps on
the phone or in the browser. `at` is only the scheme, host and port of an address: a user, a password, a path or a
query is never written, nor is any other value of the configuration.

## 3. The views

`view <name>` is a widget or an element with its views inside. Its text is the one it shows; a value of the code is
between braces (`"{todo.title}"`).

| Key | What it says |
|---|---|
| `slot` | the argument it was given in: `appBar`, `actions`, or a state of a state builder (`loading`, `full`, `error`) |
| `node` | the node this view is, when the project declares it |
| `on` | the events it answers (`onTap`, `onClick`) |
| `opens` | the screens it opens, separated by commas |
| `calls` | the methods it calls: `TodosManager.showOpen` |

## 4. The links

`link <from> -> <to> <kind> ["text"]`. An end is a node, a member of it (`TasksController.one`) or a system; both are
declared in the same text.

| Kind | What it says |
|---|---|
| `calls` | the member calls the other one; `client` and `agent` call what the app exposes |
| `uses` | it receives, creates or extends the other one, and no call says it already |
| `data` | it receives, answers or reads a model, an entity, a form or a state |
| `opens` | it opens the screen; `user` opens the first ones |
| `publishes` | it publishes an event the other one listens to; the text is the topic |
| `configures` | the project's configuration declares the system |
| `stores`, `requests`, `asks` | it keeps its data in the database, calls the API, asks the model |
