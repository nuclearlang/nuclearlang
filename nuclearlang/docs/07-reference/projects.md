# Multi-file projects

A **project** is a folder with a `nuclear.toml` manifest and `.nuc` files in any subfolder. It is
transpiled as a whole: each file sees the declarations of the others. This document describes the
mechanism, which is the same for every dialect; what each framework does with it is in its spec (for
example, the [flutter](../../dialects/dart/docs/07-reference/flutter.md) dialect).

## 1. Manifest

A Synapsis project (a platform of ADR-synapsis-0002) has only `.nuc` files; its manifest is `config.nuc`:

```nuclear
// config.nuc
synapsis(platform = "backend", dialect = "fastapi")   // the platform written, the dialect it is built with
app(name = "tasks_api", description = "Tasks and an assistant.", version = "0.1.0")
plugins(sqlite = true, ollama = true)                   // §3.3
```

`synapsis(...)` is required: `platform` is `web`, `mobile` or `backend`; `dialect` one of the platform's dialects
(N0303 otherwise). `app(...)` names the generated package (`name`, in snake_case) and its description and
version; `title` is the app's name as people read it (`title = "NuclearLang"`: the window or tab title; the name
when absent); a platform may take more fields (`usesMaterialDesign`, `id` and `title` in mobile). The output folder is the dialect's
(`[project] output`, §3). Changing `dialect` changes nothing else in the project.

A project of a language dialect without Synapsis uses `nuclear.toml`:

```toml
# nuclear.toml
[project]
name = "rick_demo"      # name of the generated package, in snake_case
dialect = "python"      # a language dialect: typescript, dart, python
out = "build"           # output folder, relative to the project (default: build)
package = "rick_demo"   # optional: the folder the files go to and the name they import each other by, instead of
                        # the dialect's `[project] sources` (`app` in Python); snake_case. A library sets it, so
                        # other code imports it by its own name: `from rick_demo.models.user import User`
lazy_imports = true     # optional (default false): an import only function bodies use is written in the block that
                        # uses it, where the dialect can (ADR-lang-0012); for a command line program

[dependencies]          # packages of the target's package manager the project uses
httpx = "0.28"
```

```sh
nuclear build <folder>               # transpiles the project into <folder>/<out>
nuclear build <folder> -o <output>   # into another folder
nuclear check <folder> [--json]      # only the errors of every file
```

An error in any file stops writing: nothing is written.

`nuclear.toml` is optional when the dialect declares a file that marks its projects (`[project] marker`, §3):
the folder that has it is a project of that dialect, its name is the folder's (in snake_case) unless `app(name)`
says otherwise, and its output, `[project] output`. Every Synapsis dialect marks its projects with `config.nuc`,
whose `synapsis(...)` names the dialect (§3.1).

### 1.1 The project card: `.nuclear/project.json`

Every tool that builds a project (`nuclear build`, `nuclear check`, `nuclear build`, the editors when a file of the
project is opened or saved) writes `.nuclear/project.json`, the card of the project: what it is, for an editor
client or a script that must not read Nuclear or load the dialect. It is derived from the manifest and the dialect
(never edited by hand; rewritten when it changes):

```json
{
  "name": "tasks_api",
  "platform": "backend",
  "dialect": "fastapi",
  "language": "python",
  "output": "build",
  "plugins": ["sqlite", "ollama"],
  "kinds": { "controller": "platform:backend", "data": "language:python", "jobs": "package:jobs 1.2.0" },
  "toolchain": { "url": "http://localhost:8000", "serve": null, "installed": ".venv" }
}
```

`toolchain` copies three keys of the dialect's `[toolchain]` (nuclearlang/docs/07-reference/dialects.md): where the running app answers, the
command an editor runs to serve it itself, and the folder whose presence means the dependencies are installed.

`platform` is `null` for a project of a language dialect. `kinds` lists every kind the project can use with its
source (ADR-synapsis-0004): the language dialect, the platform's contract or a kind package. The editors read it for the
status bar; the language server itself reads the manifest (`config.nuc` or `nuclear.toml`) and checks each project
with its own dialect, whatever the editor's default dialect is.

Next to the card, the same commands write `.nuclear/map.md`, the **project map**: every declaration of the project
grouped by component, with its kind, its description (its doc comment) and its members, in Nuclear (aliases as
`list() = ListTasks.exec`, decorators as written). It is what an agent reads before it writes — the business of each
component without opening every file — and it is the same for every dialect of the platform.

They also write `.nuclear/diagram.nucd`, the **project diagram**: the declarations, what each screen draws and every link
between them, as a text a tool draws. Its format is [diagram.md](diagram.md).

### 1.2 The contract: `.nuclear/contract.json` and `contracts(...)`

The same call also writes `.nuclear/contract.json` (ADR-synapsis-0006): what the project exposes or calls, in Nuclear's
notation, the same whatever the dialect. A backend lists its `controllers` (path, routes with verb, path, parameters
and where each goes: `path`, `query` or `body`, the answer and error types, the status) and a mobile or web app its
`repositories` (the calls it makes); both list the `models` those carry (fields with type, `optional`, `default`,
`json` name, `rules` such as `minLength`, the `key` field, doc comments as `description`). A backend also gets
`.nuclear/openapi.json` (OpenAPI 3.1 from the contract); both files are copied into the output folder and the
runtimes serve them at `GET /.nuclear/contract.json` and `GET /.nuclear/openapi.json`. The OpenAPI document is
also what `GET /openapi.json` answers in every dialect, and its `Error` schema (`status`, `message`, and `errors`
with a `field`, a `rule` and a `message` for an invalid body or parameter) is the body every error answers
(ADR-synapsis-0013). Every route lists that body as its `default` answer: the use case's error, 400 for an invalid body or
parameter, 409 for what the database refuses for integrity, 500 for what nothing handled.

A backend's contract also says how it is reached (ADR-synapsis-0007, ADR-synapsis-0008):

| Field | Holds |
|---|---|
| `webSocket` | the path of the app's WebSocket (`"/ws"`), or `null` when its config has no `WebSocketServer` |
| `controllers.<C>.transports` | `["http"]`, or `["http", "websocket"]` when the app has a WebSocket |
| `guards`, `controllers.<C>.guards` | the app's guards and each controller's own, in order: `{"guard": "token", "header": "X-Token"}`, `{"guard": "noOrigin"}`; a token's value is never written |
| `mcp.<Server>` | each `mcp` of the backend (spec 026): its `name` (the `name` field, else the declaration's in kebab-case), its `component`, the `path` it is served at (`/mcp`, or `/mcp/<name>` when the app has several) and its `description` when it has one; `{}` when it has none |
| `events.<topic>` | each topic the app publishes (`~publish("topic", value)`): the `component` that publishes it and its `payload`: the model built in place, a typed parameter's type, or `<string, any>` with the map's `fields`; `any` when the source does not say |

Every project of a platform also lists its environment variables (spec 021, ADR-platform-0012), one per name of
every `env("NAME")` / `env("NAME", "default")` of its code (both texts written as they are, else N0310), sorted by
name:

```json
"env": [
  { "name": "DATABASE", "default": "tasks.sqlite", "required": false, "client": false,
    "uses": [{ "file": "config/project_config.nuc", "line": 5 }] },
  { "name": "TASKS_TOKEN", "required": true, "client": false, "uses": [{ "file": "config/project_config.nuc", "line": 6 }] }
]
```

`default` is the first one written (none: no use has one); `required` when a use has no default and no other use
gives one; `client` for a web or mobile project (its build carries the values: a secret read by one is N0311);
`uses`: every call, file relative to the project and line. `nuclear env`, `run`, `build` and `check` read it.

A client declares the backends it talks to in its manifest, with the name of the connection its calls use:

```nuclear
synapsis(platform = "mobile", dialect = "flutter")
app(name = "tasks_app", version = "1.0.0+1")
contracts(tasks_api = "../tasks_api")              // a backend built next to this project (its .nuclear/contract.json)
contracts(tasks_api = "https://api.example.com")   // or the running API: nuclear contracts update fetches it
```

Every build writes `contracts/<name>/` from the contract: `models/<model>.nuc` for each model a route carries,
`models/<name>_error.nuc` (`<Name>Error`, the error every call answers with) and one `repository` per controller
with a method per route (`{id}` → `:id`; `@path`/`@query`/`@body` when a parameter is not where the verb would put
it; `Result<<Name>Error, T>`; the backend's doc comments). Only decorators the client's dialect consumes are written
(`@primary` and the validation rules where they exist; a GET that answers a keyed model gets `local = true` where
the local database exists). The files say they are generated and are rewritten on every build (a path contract) or
by `nuclear contracts update` (a url contract, which keeps a copy in `contracts/<name>/contract.json`: commit it, a
build never needs the network). A contract that cannot be read is `N0307`; a field the backend renamed is unknown
in the client at its next build (`N0116`).

```sh
nuclear contracts list            # each contract, its source and the version of the local copy
nuclear contracts update [name]   # fetch (url) or read (path) and regenerate contracts/<name>/
```

Example: `examples/examples-flutter-dialect/tasks_app` over `examples/examples-backend/tasks_api`.

### 1.3 The workspace's marker: `.workspace/workspace.nuc`

A folder is a **workspace** (the business project and the apps that form it) when it holds
`.workspace/workspace.nuc`. It is read as `config.nuc` is, by the same parser (top-level calls with named text
values, N0303 otherwise), except that `app(...)` is written once per app:

```nuclear
// .workspace/workspace.nuc
workspace(name = "citofony", description = "An intercom for buildings")   // once; name required
app(folder = "citofony_api", platform = "backend")                        // one per app
app(folder = "citofony_web", platform = "web")
```

`workspace(...)` takes only `name` and `description`; `app(...)` only `folder` (one plain folder of the workspace:
no `/`, no `..`, not hidden; each once) and `platform` (`mobile`, `web` or `backend`). Each app is a Synapsis
project (§1) in its folder; its dialect is its own `config.nuc`'s. No dialect reads the marker: `nuclear workspace`
writes it (`nuclear help workspace`).

## 2. Files and names

- Each `x.nuc` is written to `<sources>/x.<extension>` with the same relative path: with
  `[project] sources = "lib"` in the dialect, `components/users/data/user_repository.nuc` →
  `lib/components/users/data/user_repository.dart`.
- Hidden folders and the output folder are not read.
- A name is declared only once in the whole project (`N0303`), a constant of a file too.
- Every name declared in a file can be used in the others without `use`: the transpiler writes the import
  of the file that declares it. A constant of a file is such a name: a name assigned once at its top level
  (`PORTS: <string, int> = {...}`, `LIMIT = 10`) is imported with its type, as a function is; TypeScript writes it
  `export const` (the dialect's `toplevel_const_decl`), Dart keeps it top-level instead of in `main`. A name
  assigned again is a variable of its file and is not exported. The dialect's `project_import` template gives the import path (Dart:
  `package:{{project}}/{{path}}.dart`; Python: `{{package}}.{{path}}`, where `package` is the folder the files go
  to: the manifest's `package`, else the dialect's `sources`).
- A file is imported only if the generated code uses one of its names (comments and the text of strings do
  not count; their interpolations do). A member (`platform.machine()`) or a local of the file with that name is
  not a use.
- What holds for the declarations of one file holds across files: `Result` propagation, aliases
  (`f() = Module.method` with `Module` in another file), overrides of bases in another file and named
  arguments.
- The `Result` runtime is written once, in `<sources>/nuclear/result.<extension>`, and the files that use
  it import it (if the dialect has its own runtime; Dart uses fpdart).
- `main` (the entry point) is never imported from another file.
- What the files of a `[project.outputs]` folder declare (the tests) is only visible to files of that same
  folder.

## 3. What the dialect adds: `[project]`

```toml
[project]
sources = "lib"
assets = ["assets"]                       # folders copied as they are to the output (text files)
marker = "main.nuc"                       # the folder with this file is a project without nuclear.toml
output = "build/app"                      # output of that project (default: build)

# the kind of declarations without a header word, by folder (* = any folder;
# the pattern also applies to subfolders)
[project.kinds]
"components/*/domain/models" = "model"

# folders that do not go to `sources`: test/x.nuc → <output>/test/x.dart
[project.outputs]
"test" = "test"

# files generated once per project from all the declarations
[project.files."lib/registry.g.dart"]
names = ["startApp"]                      # names it declares: the project's code can use them
template = { file = "templates/registry.tpl" }
```

The text files of each `assets` folder (JSON dictionaries, data) are written to the output with the same
path (`assets/i18n/en/shared.json`), next to the generated files.

### 3.1 Manifest in Nuclear: `[project.manifest]`

```toml
[project.manifest]
file = "config.nuc"                                          # at the project root
sections = ["app", "environment", "dependencies", "devDependencies"]
packages = ["dependencies", "devDependencies"]                # sections that list target packages
reserved = ["fpdart", "build_runner"]                        # packages the framework adds by itself

[project.manifest.advice]                                    # what the platform already gives in a package's place
express = "the controller kind already gives the routes (over NestJS): express is not needed for an API"
```

The file has only top-level calls to those sections, with named arguments whose value is a string, a
number or a boolean (`dependencies(hive = "^2.2.3")`). A name that is not an identifier is written with its value in
one text, `"name@value"`, split at the first `@` that is not the first character (`dependencies("date-fns@^4.1.0",
"@nestjs/axios@^12.0.0")`). It is checked with the project (another section, any other unnamed argument or a value
that is not a literal is `N0303`) and it is not transpiled: it has no output
(empty `out_path`). The framework's CLI reads it with `project::read_config` (section → arguments as text)
to write the target's manifest (the `pubspec.yaml` in Flutter).

A `packages` section only lists third-party packages the framework does not use: a package of the dialect
(its `defs`, not the ones the project added) or of `reserved` is `N0303` on its line
(`project::check_config`, `project::reserved_package`). A package of `advice` is never refused: the CLI says the
advice when the package is added (`nuclear add express`), and adds it.

A backend dialect has the `dependencies` section too (`dependencies(nuclear_graph = ">=0.1")`): each package goes to
the generated manifest (`pyproject.toml`, `package.json`) as the template variable `dependencies` (`name`,
`version`, `path`, `url`); a version that starts with `.` or `/` is a folder on disk, resolved from the project root:
`path` is absolute with `/` separators (`D:/a/x` on Windows), `url` its `file:` URL (`nuclear_graph @ file:///...`,
`"file:/..."`).

`testEnv(NAME = "value")` (a section the dialect lists in `sections`) is the environment the project's tests run
with (ADR-synapsis-0010): the template variable `test_env` (`name`, `value`) of the project files, which set it
before the app is loaded (`tests/conftest.py`, `src/test_env.ts`). Only the tests see it.

A section of settings the runtime reads (`mcp(rateLimit = 50)`) is declared with its names and their kinds, and listed
in `sections`:

```toml
[project.manifest.options.mcp]
rateLimit = "number"                                         # "number", "bool" or "text"
errorsTraceback = "bool"
```

Another name, or a value of another kind, is `N0303` on its line. The values reach the project files as the template
variable `options.<section>` (`name`, `value`; `text` and `bool` say its kind, `on` a `true`), which hand them to the
runtime (`synapsis.mcp.configure(...)`). A dialect without the section refuses it as any other unknown section.

A mobile dialect also says what the build writes in the app's native projects:

```toml
[project.manifest]
app_id = { setting = "app.id", reserved = ["class", "new"] } # the setting that is the app's identifier, and the words
                                                             # that cannot be a part of it

[project.manifest.permissions]                               # each word of permissions(...)
camera = { android = ["android.permission.CAMERA"], ios = "NSCameraUsageDescription" }

[project.manifest.background]                                # each word of background(...): its UIBackgroundModes
voip = "voip"
```

An identifier is a reverse domain of two parts or more, each of letters and digits, that starts with a letter and is
not reserved; another text is `N0303`. `project::app_id(root, dialect)` gives it.

### 3.2 Type definitions of the project: `build/defs.lock` and `defs/`

The packages a project adds (besides the dialect's `defs`) are kept in the project itself under
`defs/<language>/<name>/<version>/` (a backend or web project: written by `nuclear add <package>`, kept with the
sources, so a project just cloned compiles before anything is installed), or listed in `build/defs.lock`, one per line
(`hive@2.2.3`: a mobile project, whose CLI resolves the versions and generates the missing definitions into the cache,
`~/.cache/nuclearlang/defs`, [definitions.md](definitions.md) §1 and §6). Every tool that transpiles or checks the
project (`nuclear build|check`, `nuclear defs`, the framework's commands of `nuclear`, the LSP) adds both to the dialect with
`project::with_project_defs(root, dialect)` (`project_defs` lists them); a package that cannot be loaded is a
warning.

A kind by folder applies only to PascalCase declarations that are neither enums nor functions and carry no
other header word.

Variables of a `[project.files]` template:

| Variable | Content |
|---|---|
| `project` | the manifest's `name` |
| `decls` | each declaration: `name`, `kind`, `component`, `path`, `import`, `params` (constructor parameters: `name`, `type`...), `decor` |
| `kinds.<kind>` | the declarations of that kind |
| `decorated.<decorator>` | the declarations with that decorator |
| `files` | one `import` per file whose names the generated code writes |
| `has.<kind>`, `has.@<decorator>` | the project has at least one declaration of that kind or with that decorator |
| `components` | each component (`name`) with its declarations by kind (`kinds.<kind>`): a framework module per component |
| `uses.<Name>` | the generated code of the project writes that name (`{{#uses.Postgres}}` asks for its driver) |

Each declaration of `decls` (and of `kinds.<kind>`) also brings `generics` (its type parameters: `name`),
`fields` (`name`, `type`, `tinfo`, `optional`, `decor`) and `methods` (`name`, `owner`, `owner_decor`,
`decor`, `deco_args`, `params_list`, `param_groups`, `ret_info`).

### 3.3 Plugins: `[project.plugins]` and `plugins(...)` in `config.nuc`

A dialect lists the optional parts of its framework (Genkit, Kafka, LangChain, a database driver). A project carries
a plugin only when its `config.nuc` enables it, so it never gets heavier than what it uses (ADR-synapsis-0004):

```toml
[project.manifest]
file = "config.nuc"
sections = ["plugins"]                 # Flutter: also app, environment, dependencies, devDependencies

[project.plugins.genkit]
description = "Genkit Dart in the app"
packages = { genkit = "^1.0.1", synapsis_genkit = "local" }   # "local": a package of NuclearLang's packages/
dev_packages = {}
defs = ["genkit@1.0.1"]                # type definitions: their names need the plugin
kinds = ["flow", "chat"]               # kinds that need it
names = ["GoogleAI"]                   # more names that need it (classes of the runtime)
requires = []                          # plugins it enables too

[project.plugins.genkit.native]        # optional, a mobile dialect: what its packages need in the native projects
min_sdk = 24                           # also compile_sdk, min_ios: the highest of the enabled plugins
desugaring = "com.android.tools:desugar_jdk_libs:2.1.5"
android_permissions = ["android.permission.VIBRATE"]
android_application = "<receiver .../>"                       # XML inside <application>
android_strings = { project_id = "firebase.projectId" }       # string resource = the config.nuc setting it takes
android_keep = ["-keep class a.b.C { <init>(); }"]              # what R8 must not take out of a release build
ios_background = ["remote-notification"]                      # UIBackgroundModes
ios_push = true                                               # the aps-environment entitlement
ios_launch = "..."                                            # Swift run when the app starts

[project.plugins.googleAI]
packages = { genkit_google_genai = "^1.0.1" }
requires = ["genkit"]
names = ["GoogleAI"]
```

```nuclear
// config.nuc
plugins(genkit = true, googleAI = true)
```

- `plugins(...)` takes only plugins of the dialect, with `true` or `false` (N0303); `requires` enables the others.
- A kind, or a name of a plugin's `defs` or `names`, used without enabling it is **N0304**, with the line to add.
  The plugin's type definitions are always loaded (their index only), so an editor still completes them.
- The templates of `[project.files]` get `plugins.<name>` (enabled), `plugins.packages` and `plugins.dev_packages`
  (`name`, `version`, `local`): a `pyproject.toml` or `package.json` lists only the enabled packages, and a file
  whose template renders nothing (`{{#plugins.genkit}}...{{/plugins.genkit}}`) is not written.
- A **kind package** of the platform (`kinds/<name>/`, [dialects.md](dialects.md) §7) is a plugin too: its `[plugin]`
  table gives the packages, defs and names; its kinds are the kinds it defines. One without an implementation for
  the project's dialect is N0306 when enabled.
- The framework's CLI adds the packages of the enabled plugins to the target's manifest and removes those of a
  plugin turned off (Flutter: `nuclear build`, `build/app/.synapsis_plugins`). `project::enabled_plugins(root,
  dialect)` gives the list.

Other variables of `[project.files]` templates: `components` (each component, `name`, with its declarations by kind:
`kinds.<kind>`) and `uses.<Name>` (the generated code writes that name).

## 4. Architecture rules: `[architecture]`

The dialect declares which declarations may use others; the transpiler checks it across the whole project
(it is the framework's linter):

```toml
[architecture]
scope = "components"                   # each subfolder of components/ is a component
public = ["appcomponent", "model", "@screen"]  # kinds (and @decorators) visible from other components
exempt = ["tests"]                     # kinds that may use any declaration

[architecture.callers]
usecase = ["appcomponent"]             # a usecase is only used from an appcomponent
service = ["usecase", "aggregate"]

[architecture.names]
BuildContext = ["stateless", "stateful"]  # a name that is not the project's, only in those kinds
```

| Rule | Code |
|---|---|
| A declaration uses one of a `callers` kind without being of an allowed kind | `N0301` |
| A declaration with a kind uses a `names` name without being of an allowed kind | `N0301` |
| A declaration uses something of another component whose kind is not in `public` | `N0302` |

## 5. Data for kind templates

A framework's kinds generate code from decorators and signatures. Besides the usual variables
(`nuclear spec`), the templates receive:

| Variable | Where | Content |
|---|---|---|
| `decor` | kind, `method`, `method_signature`, `function`, `field`, parameters | each decorator → `arg` (first positional argument), `args` (all), `items` (elements of a list argument), `path` (a first text argument as a route: its `{x}` segments written as `[options] route_param` says, `":name"` for NestJS; `@get("{id}")` → `decor.get.path` = `:id`) and each named argument. A named argument that is a list also gives its `items` (`decor.screen.providers.items`), and one that is an object, each field (`decor.screen.loggedIn.forward`); `{{decor.screen.providers}}` is still its code |
| `deco_args` | kind, methods, functions | the named arguments of all its decorators together |
| `owner_decor` | methods, `constructor`, `field` | `decor` of the class |
| `owner` | methods, `field` | name of the class |
| `params_list` | kind, methods, functions | each parameter: `name`, `type`, `tinfo`, `optional`, `named`, `decor`, `decorated` |
| `param_groups` | methods | `plain` (no decorator) and one group per decorator (`path`, `query`), each `{ list }` |
| `call_args` | methods | the parameters as the arguments of a call (`id, name: name`) |
| `ret_info`, `tinfo` | methods, functions, parameters | of the type: `type`, `list`, `item`, `name` (name in Nuclear, without type arguments), `args` (the type arguments, each with this same data: `Page<Character>`), `generic` (a type parameter of the declaration: `T`), `model` (a class of the program, or of the type definitions that reads itself from JSON: the runtime's `PageOf`), `runtime` (a `model` of the type definitions, not of the program), `fields_decor.<decorator>` and `decor` of a model (its first field with that decorator: `primary` → `id`; its own decorators: `decor.entity.arg`, the table), `primitive`, `void`, `nullable`, `is.<name>`; of a `Result<T, E>`: `result`, `full`, `err`, `err_is.<name>` and the rest describes `T` |
| `override` | `field` | the field replaces a member of a base |
| `file`, `project`, `component`, `kind` | kind | name of the file, the project, the component and the kind |
| `plugins.<name>` | kind, `method` | the plugins `config.nuc` enables (with the ones they require): a dialect writes a plugin's part only when it is on (`{{#plugins.telemetry}}`) |
| `site.component`, `site.kind`, `site.path`, `site.line` | `method` | where the method is written, the parts of `[call_site]`'s breadcrumb as constants (a span's name: `orders › usecase › FindOrder.exec`) |
| `is.<name>` | `method` | the method's own name, to write something for one method of a kind (`{{#is.exec}}`) |
| `app.name`, `app.title`, `app.description`, `app.version` | project files | `app(...)` of `config.nuc` (`title`: the name when absent) |
| `asset.<path>` | project files | a file of the `[project] assets` folders exists, its path with `/`, `.` and `-` as `_` (`asset.public_styles_css`: index.html links the stylesheet only when the project has one) |

Kind fields for frameworks:

| Field | What it does |
|---|---|
| `async_methods = true` | all its methods are asynchronous (a `~` calls them) |
| `methods = ["exec"]` | the only allowed methods (`N0215`) |
| `returns = "Result"` | the type each method returns (`N0216`) |
| `state_value = "state"` | a method with `@state(Model.field)` gives what that field holds (the `Ok` of its `Result`), and nothing for a `boolean` field: a state without data (`N0216`) |
| `file_header = "part '{{file}}.g.dart';"` | written once after the file's imports |
| `alias_via = "inject"` | an alias of the class takes the instance from that function: `inject<Module>().method(...)` |
| `declares = ["{{name}}Builder"]` | other classes the template writes: the program may use them |
| `provide = { template = "inject<{{name}}>()", kinds = ["usecase"] }` | inside the kind, a program declaration of those kinds is read with the template: `GetUser.exec()` → `inject<GetUser>().exec()` |
| `results = "keep"` | inside the kind, a `Result` never propagates: it is kept as a value (tests) |
| `void_methods = true` | its methods do not return their last line (tests) |
| `works_on = { decorator = "repository", suffix = "Repository", kinds = ["entity"], unless = "path" }` | the declaration each one works on: the first argument of that decorator, else its own name without the suffix; the project must declare it with one of those kinds (`N0230`). With the argument `unless` it works on none |
| `imports` | imported if the generated code writes that name |

`[decorators]` of the dialect:

| Key | What it does |
|---|---|
| `consumed` | decorators the templates read and that are not written to the target |
| `[decorators.provide]` | decorator (or `decorator.argument`) → template: with `"screen.providers" = "context.read<{{name}}>()"`, in a declaration with `@screen(providers = [Manager])`, `Manager.x()` is `context.read<Manager>().x()`. `{ template = "...", needs = "context" }`: the read needs that local, and a method without it is N0228 |
| `[decorators.args]` | decorator → its named arguments: `["route", "loggedIn", "loggedIn.forward!"]` (`a.b` = field of object `a`; `!` = required). One that is not listed, or a required one that is missing, is `N0217` |
| `void` | a method with that decorator returns nothing to its caller |
| `annotations` | decorators written as the target's own annotation (`@pragma("vm:entry-point")` in Dart): they take only literal texts (`N0217`), and above something whose template writes no `decorators` they are `N0218`, never lost |
