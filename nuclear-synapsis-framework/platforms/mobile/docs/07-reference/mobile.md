# The `mobile` platform of Synapsis

> Inherits every rule of [nuclear-base.md](../../../../../nuclearlang/docs/07-reference/nuclear-base.md) and the standard library ([library.md](../../../../../nuclearlang/docs/07-reference/library.md)).
> This document defines the mobile platform (ADR-synapsis-0002): apps for Android, iOS, desktop and web through one UI
> toolkit, written in Nuclear only. Today its only dialect is `flutter` ([flutter.md](../../../../../nuclearlang/dialects/dart/docs/07-reference/flutter.md)), whose spec
> holds both the platform's rules and how Flutter writes them; this document is the platform's index. A project's
> Nuclear never changes between the dialects of the platform; only a use of a dialect's type definitions (a
> Flutter widget, a pub.dev package) ties code to that dialect.

## 1. Project

```
my_store/
├── config.nuc                         synapsis(...), app(...), plugins(...), dependencies(...)
├── main.nuc                           main() + the App widget
├── config/project_config.nuc          appConfig: the connections of the app
├── components/<name>/                 appcomponent, config/, data/, domain/, presentation/, ai/
├── shared/                            widgets, events, guards, screens, components shared by the app
├── assets/                            by convention (images, fonts, translations)
└── test/*_test.nuc                    tests; integration_test/ on a device
```

`config.nuc` is the only manifest ([projects.md](../../../../../nuclearlang/docs/07-reference/projects.md) §1; [flutter.md](../../../../../nuclearlang/dialects/dart/docs/07-reference/flutter.md) §3.1): the platform and
dialect, the app, the plugins and the third-party packages. The CLI (`nuclear`, [flutter.md](../../../../../nuclearlang/dialects/dart/docs/07-reference/flutter.md) §11)
creates, builds, runs and tests the project; `build/` is the dialect's app, never edited.

```nuclear
synapsis(platform = "mobile", dialect = "flutter")
app(name = "my_store", description = "A Synapsis app.", version = "1.0.0+1")
plugins(genkit = true, googleAI = true)
```

A backend written in Nuclear is consumed through its contract: `contracts(tasks_api = "../tasks_api")` in
`config.nuc` generates `contracts/tasks_api/` (models with their rules and key, one repository per controller) at
every build ([projects.md](../../../../../nuclearlang/docs/07-reference/projects.md) §1.2, ADR-synapsis-0006; example `examples/examples-flutter-dialect/tasks_app`).

What the app asks of the device is `permissions(...)`, each with the reason the user reads:
`permissions(camera = "To scan your tickets", location = "To show the stores near you")`. The words: `camera`,
`microphone`, `location`, `photos`, `contacts`, `bluetooth`, `notifications`, and `cleartext = true` (plain `http://` to a backend,
a local one; never for production). The build writes them in the app's native projects at every build, and takes
out the ones config.nuc no longer has; the network is always granted. Another word is `N0303`.

`app(id = "com.mycompany.myapp")` is the app's identifier on Android and iOS, written in its native projects at every
build; without it the app keeps the one it was made with. Two parts or more, each of letters and digits (`N0303`).

`app(title = "My App")` is the name under the app's icon on Android and iOS, any text, written at every build; without it
the app keeps the one it was made with, from its `name`.

`background(voip = true, audio = true, remoteNotification = true)` is what the app does while it is closed or behind
another one: receive calls, play or record sound, be woken by a silent push. iOS asks for each; Android needs none.

A function that only the device's own code calls (what receives a push with the app closed) is marked
`@pragma("vm:entry-point")`, so a release build does not take it out. Its argument is a literal text (`N0217`).

Rules of the platform: §3; architecture (who uses whom, what a component shows): §4; kinds by folder: [flutter.md](../../../../../nuclearlang/dialects/dart/docs/07-reference/flutter.md) §3.

### 1.1 Environments (spec 021, ADR-platform-0012)

The backend of each environment is a variable: `Http(baseUrl = env("API_URL", "http://127.0.0.1:8000/"))`. In
`development`, an app of a workspace whose `API_URL` is not chosen calls the workspace's backend at the address it
serves on (the backend's reference, §2.8). Run as a web page, `nuclear run` serves the app on its own port (the
dialect's, or the `PORT` the project sets; `--web-port`, on `127.0.0.1`), an origin a backend in development
allows. The Android emulator reaches the machine at `10.0.2.2`: `nuclear env set API_URL http://10.0.2.2:8000/ --local`.

`env("NAME", "default")` is a variable of the project; `env("NAME")`, without a default, is required. The
compiler lists every one in the contract (`env` of `.nuclear/contract.json`: name, default, required, client, where it
is used); the name and the default are texts written as they are (N0310). Its values live beside `config.nuc`, by
precedence (the later wins): `.env` < `.env.<environment>` < `.env.local` < `.env.<environment>.local` < the
system's keyring (a secret) < the real process environment. `.env.local` is not read in the environment `test`, and
`testEnv(...)` of `config.nuc` wins in tests. The `.local` files are this machine's (`nuclear new` writes the
`.gitignore` line `.env*.local` and a `.env` with the defaults of the code). The format is dotenv's: `NAME=value`,
`export NAME=value`, `#` comments, `'literal'`, `"escaped\n"` (several lines), `${OTHER}`.

The environment of a command: `--env <name>` on `nuclear run`, `build`, `test`, `check`; else `NUCLEAR_ENV`; else the
project's active one (`nuclear env use <name>`); else `development` (`nuclear test`: `test`, never the active one).
`nuclear env list` shows every variable by environment, `nuclear env set NAME value --env staging` writes
`.env.staging`, `nuclear env set NAME --secret --env production` keeps a secret in the system's keyring (the value
from stdin, never printed). A mobile app gets the values its code reads when it is built: `nuclear build --env <name>` puts them in the
build as constants (nothing is read at run time, no lookup of a file); a variable stored as a secret that the code
reads is a build error (N0311), since anyone who has the app can read what is inside it. `nuclear run` builds with
the environment's values and does not start while a required one has none.

## 2. Kinds

| Area | Kinds and decorators | Rules |
|---|---|---|
| Widgets | `stateless`, `stateful`, `widget` (shared) | [flutter.md](../../../../../nuclearlang/dialects/dart/docs/07-reference/flutter.md) §5 |
| Configuration | `appConfig`, `config`; connections `Http(baseUrl, ...)`, `WebSocket`, `Database`, `Storage`, the AI providers | §6.1 |
| Data | models (`@key`, converters, `@primary` → a local table), `repository` with `@get`/`@post`... (http calls, mapping, cache; `saveLocal` and `<method>AsLocal()`; local queries as a backend repository) | §6.2, §6.3 |
| Domain | `usecase`, `appcomponent`, `service`, `aggregate` | §6.4–6.6 |
| State | state models, `statemanager` (`@on`, `emit`) | §6.7, §6.8 |
| Screens | `@screen(route, ...)`, routes, transitions, `navigate` | §6.9 |
| Events | `event`, global events, `component` with `@on(Event)` | §6.10, §6.11 |
| Session and access | `Session`, ACL, `guard` with `canActivate` | §6.12, §6.13 |
| Forms and dialogs | `form`, `formmanager`, dialogs and popups | §6.14, §6.15 |
| Translations and logs | `translations`, `Log` | §6.16, §6.17 |
| Platform services | `@splash`, offline, network, devices | §6.18, §6.19 |
| AI (plugin `genkit`) | `tools`, `chat`, `flow`, `remote`, `knowledge`; providers `FirebaseAI`, `GoogleAI`, `VertexAI`, `OpenAI`, `Anthropic` | §6.20 |
| Notifications (plugin `notifications`) | `NotificationManager`, `AppNotification`; adapters `FirebasePush`, `AwsPush`, `OneSignalPush`, `AirshipPush`, `PushwooshPush`, `PushAdapter`; events `NotificationReceived`, `NotificationOpened`, `PushTokenChanged` | §6.21 |
| Tests | `tests` with `@test`, `@widget`, `@states`, `@mock`; `integration` | §8 |

### Plugins

`genkit` and its providers `firebaseAI`, `googleAI`, `vertexAI`, `openAI`, `anthropic`; `notifications` and the push providers
`firebasePush`, `awsPush`, `oneSignalPush`, `airshipPush`, `pushwooshPush` (one per app) ([flutter.md](../../../../../nuclearlang/dialects/dart/docs/07-reference/flutter.md)
§6.20 and §6.21, [projects.md](../../../../../nuclearlang/docs/07-reference/projects.md) §3.3).

### Generators

`nuclear gen resource <component> <Name>` writes the finished, compiling code of a resource (ADR-codegen-0001): its models
(nested objects become models named `<Name><Key>`; a paged answer gives `<Name>Page`), the repository (an HTTP repository over the app's `Http` connection, a named one added when the app has another), one use
case per action (`--actions list,get,search,create,update,delete`), their aliases in the facade, with `--screen <screen>` a screen that lists it with its state manager and state model, and a test with the repository mocked. The fields
come from an example answer (`--from-json <file|url>`), a spec (`--from-spec <spec.md>`: its example answer, else its
`Key | Type` table; a `GET https://...` line gives the API) or `--fields "id:int name:string"`. A file that exists is
never overwritten (the facade and the repository get only the members they lack, so an action added to a resource that exists is finished); a name another file declares stops it before it writes.
`nuclear gen inspect` answers what the project has. The agent writes only what is not standard: a use case with
its own rules, a view's details.

`nuclear gen usecase <component> <Name>` adds the alias of a use case the project declares to its component's
facade; with `--calls <Repository>.<method>` it writes the use case too, when all it does is call that method of a
repository. What a screen shows of it (a state manager's method and its state) is written by hand.

```sh
nuclear gen resource characters Character --from-json https://rickandmortyapi.com/api/character
nuclear gen usecase characters CharacterEpisodes --calls CharacterRepository.episodes   # a method the repository declares
```

## 3. Rules

1. **Golden rule:** performance, speed and readability of the syntax.
2. **Only the business logic in Nuclear.** Constructors, overrides, registration in the injector, JSON
   serialization, http calls, state handling and imports are written by the transpiler.
3. **Light clean architecture:** data, domain and presentation layers, plus what is shared. The layers exist in the
   generated code; in Nuclear you do not write interfaces nor classes that only pass data around.
4. **Closed components:** a business component is used from another only through its `appcomponent` (facade). The
   transpiler checks it (§4).
5. **The platform's runtime and the official ecosystem of the dialect:** what the UI toolkit lacks (http connections
   with cache and retries, session, events, network, ACL, the local database) comes from the dialect's runtime package; the rest from the
   libraries the dialect names ([flutter.md](../../../../../nuclearlang/dialects/dart/docs/07-reference/flutter.md) §1).
6. **The local database is the backend's ORM on the device** (ADR-mobile-0006): a model with `@primary` (`@primary(generated = true)`,
   `@created`, `@updated` as in a backend entity; `@entity("table")` names the table) has a table, encrypted unless the
   project's or the component's config says otherwise (`local: LocalDatabase = LocalDatabase(encrypted = false)`),
   the same on every platform the toolkit builds for (phones, desktops, web); `@repository(saveLocal = true)` keeps what
   its GET methods answer and gives each one a `<method>AsLocal()` twin; the queries (`where`, `orderBy`, `limit`,
   `offset`, `getOne`, `getMany`, `paginate` → `Page<T>`, `count`, `exists`, `update`, `delete`) are the backend's. The Nuclear never names
   the storage engine.
7. **Exact numbers are exact on the device** (`bigint`, `bigdouble`: ADR-lang-0015, the backend's rule
   ADR-backend-0003). A model field of an exact type is a JSON text both ways, the language's `toString()`
   (`"0.3"`, `"2.0"`, `"12345678901234567890123"`): an answer whose exact field is a JSON number, another text or more
   than 1000 digits is a decoding error, and the call fails with it (it is not the `Err` of a `Result` method). A
   client of a contract (`contracts(...)`) or of `nuclear gen resource --fields "price:bigdouble"` gets the exact
   fields as their type, never as a `string`. A local table keeps an exact field's text and its queries (`where`
   with equality, `gt`, `gte`, `lt`, `lte`, `between`, `oneOf`, `ne`, and `orderBy`) compare it by value; `update`
   takes exact values. A form field of an exact type takes the text of its type (`text.toBigInt()`,
   `text.toBigDouble()`), and its `@min` / `@max` compare exactly (`@min(0.1) price: bigdouble`).

```nuclear
// domain/models/: a model with exact fields; its JSON is {"price": "0.3", "code": "12345678901234567890123"}
Product
  @primary
  id: int
  price: bigdouble
  code: bigint
```

## 4. Architecture

| Rule | Code |
|---|---|
| A `usecase` is only used from an `appcomponent` | `N0301` |
| A `service` is only used from a `usecase` or an `aggregate` | `N0301` |
| An `aggregate` is only used from a `usecase` | `N0301` |
| A `repository` is only used from a `usecase` or an `aggregate` | `N0301` |
| From another component (or from `shared/`, `config/` and `main.nuc`) only the `appcomponent`, the models (`model`), the converters (`converter`), the events (`event`), the global components (`component`), the guards (`guard`) and the screens (`@screen`) are visible | `N0302` |
| The UI toolkit's context and router belong to the views: only a `stateless` or a `stateful` uses them (the names: [flutter.md](../../../../../nuclearlang/dialects/dart/docs/07-reference/flutter.md) §4) | `N0301` |
| Tests (`tests`, `integration`) may use any declaration | — |

## 5. What the dialect decides

Only how it is written: the language, the UI toolkit, the packages, the generated app and how to run it. The
rules of [flutter.md](../../../../../nuclearlang/dialects/dart/docs/07-reference/flutter.md) §3 (project structure), §6 (the kinds) and §8 (tests) are the platform's too,
written next to their Flutter output; when a second mobile dialect exists, their Nuclear moves here and
`flutter.md` keeps the equivalences (ADR-synapsis-0002).
