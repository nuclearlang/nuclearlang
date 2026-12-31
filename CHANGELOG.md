# Changelog

All notable changes to nuclear are written here; versions follow [Semantic Versioning](https://semver.org).

## Unreleased

- **Breaking: a condition is a `boolean`, as in Rust** (N0123, ADR-lang-0016): `if items`, `while n` or `if user` meant
  something different in each target. Write `if not items.isEmpty`, `while n != 0`, `if user != null`.
- **Breaking: a type is Nuclear's or a declared class** (N0220), also in a file built alone: `p: Persoon` with no such
  class, `x: float` or `s: str` were accepted and failed in the target. `bool` and `boolean` are now one type.
- **A route may be called `send`, `attempt`, `recall`, `target` or `result`**: the runtimes' own members have other names
  (`sendHttpRequest`, `send_http_request`), written in each dialect's `[runtime]` dictionary. A project that called
  `send(...)` of its repository by hand changes the name.
- Errors `nuclear check` did not see: a contract's simple parameters of a `@post` are read from the URL (generate your
  clients again); `repo.where(...).getOne()` gives its value; a model may hold an entity; `x!` on a checked field; a
  lambda's default values; static fields of a model; a `stateful` that handles a `Result`; `AwsPush(automatic = false)`.
- **`@pragma("vm:entry-point")` in a mobile app.** Above a function, a module or a method, it is written as it is in the
  generated code: a release build keeps what only native code calls, like the function that receives a push with the app
  closed. The other values are written the same way; an argument that is not a literal text is N0217, and a place that
  would lose it is N0218.
- **The app's identifier is in `config.nuc`**: `app(id = "com.mycompany.myapp")`, written at every build in the Android,
  iOS, macOS and Linux projects, also of an app that exists. Until now only `nuclear new --org` chose it.
- **The name under the app's icon is in `config.nuc`**: `app(title = "My App")`, written at every build in the Android and iOS
  projects. Until now it was the project's `name`.
- **`background(voip = true, audio = true, remoteNotification = true)`** in `config.nuc`: iOS's background modes, together
  with the ones the plugins need.
- **Agents know the editors.** The MCP server's manual has the page `editor`: how the user runs, debugs and hot reloads an app
  in VS Code, Android Studio, IntelliJ and Zed, the keys, and what to do when Run is disabled or a save does not reload.
- **The website has a page for Nuclear Diagrams and Nuclear Playground**, and Android Studio's says what a save shows.
- **Run works in Android Studio.** The plugin recognizes a mobile project again, sets up what the Flutter plugin needs, and adds
  the *Synapsis Device* run configuration: the app in a window with the size and touch of a phone, with no emulator.
- **Notifications in a mobile app, local and push.** The `notifications` plugin gives `NotificationManager`: show,
  schedule, repeat, cancel, and the route a tap opens. Push comes from the provider you enable, one plugin each and none
  by default: Firebase, Amazon SNS, OneSignal, Airship, Pushwoosh, or an adapter of your own. The app's code is the
  same for all. The build writes what each needs in the Android and iOS projects and takes it out with the plugin; the
  Firebase values are `firebase(...)` in `config.nuc`, with no `google-services.json` (`nuclear help notifications`).
- **The hardware of the phone**: the permission `bluetooth`, a guide and an example app with Bluetooth, the camera and a
  code scanner (`nuclear help hardware`).
- **The MCP server asks once a session** whether to use NuclearLang, and then the agent works to the end. Only what
  deletes, undoes written files or changes a database still asks. Its manual has the pages `mobile/notifications` and
  `mobile/hardware`.

- **The code as a diagram.** Every build and check of a project writes `.nuclear/diagram.nucd`, a text that says what
  the project is made of: its declarations, what each screen draws, the systems outside and every link between them
  (`nuclear help diagram`). **Nuclear Diagrams**, a new tool of the VS Code extension (`Ctrl+Alt+D`), draws it: the
  screens of an app in the device's frame, with their colours, forms and flows, and the architecture as C4 levels you
  zoom into down to the code. Any diagram is exported as PNG, PDF, slides or an interactive HTML page. Read only. The
  website's home page shows it with three apps of the examples.

- The VS Code extension: switching tabs in the Nuclear workspace no longer closes another extension's page, a terminal, a diff or a notebook; only the text files it reopens and Nuclear's own pages.

- The VS Code extension no longer shows the two tools that are not built (UI designer, AI documenter).

- **`nuc` from any terminal, and alone.** The installer writes the PATH line in every file a shell of yours reads
  (bash's terminal and login files, zsh, sh, csh and tcsh, fish), also when the installing terminal already finds the
  commands, so a new terminal of any shell runs `nuc` and `nuclear` by their name; the uninstall takes each line
  back. Checked on six distributions and, after every release, on a real macOS, Linux and Windows. Every release
  also has the interpreter alone, one file per system (`nuc-<os>-<arch>`), and the website has a badge on every page
  that downloads and opens it.
- `nuc` skips a byte order mark at the start of a program on its standard input: Windows PowerShell puts one before
  what it pipes (`'print(1)' | nuc`).
- **The website**: the extension's tools are explained as a mailbox (a row for each, the picked one open beside its
  panel); the demonstration no longer shows the two tools that are not built.

- **Nuclear Playground teaches the language** (VS Code, `Ctrl+Alt+I`): a tutorial of 27 exercises in order, each
  with its lesson, code to complete and tests run in the interpreter that show the input, the expected result and
  yours; a hint, a solution, the progress kept. Free play has ten examples.

- **`nuc`, the interpreter, comes with NuclearLang**: one executable that reads `.nuc` and runs it, with the
  language and its standard library built in: no project, no dialect, no build. `nuc file.nuc` runs a file,
  `echo 'print(6 * 7)' | nuc` (or `nuc -`) the program of the standard input, and **`nuc` alone opens the
  interactive console**: each line runs at Enter, an expression shows its value, a block ends with an empty line,
  what an entry declares stays for the next ones, Ctrl-C stops the code that runs, the entries are kept between
  sessions. The installers link it beside `nuclear` and `--uninstall` removes it. In VS Code, the new tool
  **Nuclear Playground** runs code on a page with it. The MCP server's manual has its page (`manual("interpreter")`).
  It is for trying the language and running scripts: a product is still built with its dialect. Its backend
  platform (`nuc run`, `nuc test`, `nuc migrate`) is in progress and the mobile platform is out. Tried on Linux
  x86_64.

- **`version.sh` writes and checks the two generated files that carry the version** (the copy of Nuclear Chat's
  contract in its UI, the lock of the definitions' project): a build after a release left the tree changed.

- **The MCP server's long lists answer a summary first**: `metrics()` with no view gives every report in a few lines
  (57k characters of JSON before; a `view` gives that report whole), `skills_list` each skill with the start of its
  description (21k → 7k; `skills_show(id)` for one), `team_temperaments` each one's name and description (18k → 3k;
  `team_temperaments(id)` for its voice and look), `models_list` each provider's model ids (9k → 1k;
  `models_list(provider)` for the detail).
- **A local or a field named like a declaration private to another component is no longer N0302** (`cut =
  line.indexOf(":")` in a file, `cut()` in another component's service).

- **`nuclear-builder` in a terminal**: `metrics --view burndown|flow|quality|indicators` says its numbers (it
  printed nothing without `--json`); `nuclear-builder --version`; an unknown command is one line that names
  `nuclear-builder help`, not the whole help.

- **`nuclear make` in a backend and a web app**: the name of a repository is what it is about, as in a mobile app
  (`make repository billing Invoice` writes `InvoiceRepository`, and in a backend its entity `Invoice` when the
  project declares none; it wrote `repository Invoice`, the entity's own name); a kind of a plugin the project has
  not enabled says the line to add to `config.nuc`; `graph` (backend, with its state), `aggregate` and `config`
  (web) have their skeleton.

- **A repository whose entity the project does not declare is an error of the check** (N0230):
  `repository Invoicerepository` passed `nuclear check` and failed later in TypeScript (TS2344). The message names
  the entity it looked for and the two ways to say it (`<Entity>Repository`, `@repository(<Entity>)`).

- **TypeScript: what `awaitAll` gives for a list written in place is a list** (`~awaitAll([a(), b()])` was a tuple
  for the checker: `both.isEmpty` after it was TS2367).

- **Mobile: `nuclear test` of an app with no test passes** (`✓ no tests in test/`), as a web app does; it failed
  with Flutter's "No tests were found". **A release build no longer warns about the Cupertino icons**: every app
  carries `cupertino_icons`, the font of the icons Flutter's own Cupertino widgets draw (an app made before gets it
  at its next build).

- **Dart: a type with angle brackets in a comment before a declaration is written as code** (`` `Result<E, T>` ``):
  `flutter analyze` reported the doc comment (`unintended_html_in_doc_comment`).

- **TypeScript: a parameter nothing reads is written `_name`** (`ignore(a: number, _b: number)`,
  `(_x, i) => i`): it was TS6133 under `noUnusedParameters`. A kind's method and a named parameter keep their names.

- **The editor finds and renames a declaration in every file of the project.** *Find references* and *rename* (F2)
  of a class, a kind or a function answered the open file only, so renaming a use case left its facade with the old
  name. Completion after a repository or an entity offers what its kind gives (`find`, `findAll`, `save`,
  `remove`), and signature help answers inside a call of a method of another file (`repo.getPage(`).

- **A class of the app is hidden only from the imports that export its name.** The type definitions record every
  library that exports a symbol (`also` of `index.json`): a project's `Page` (a name of `widgets.dart`) was still
  hidden from an import of `foundation.dart`, a warning of `flutter analyze` (`undefined_hidden_name`).

- **Dart: a member named like a function of the library no longer hides it.** A class with a field `log`, `max` or
  `min` that called `Math.log(x)` or `Math.max(a, b)` in a method did not compile (inside the class the name is the
  field). `Math` and `**` are written through a prefix (`math.max(a, b)`, `import 'dart:math' as math;`).

- **Two habits of TypeScript are N0022 now** (they passed the check and failed in the target): a type written
  `string | null` (the fix writes `string?`; a union is `(A | B)?`) and a type alias (`Shape = Circle | Square`: a
  union is written where the type goes).
- **A lambda a function returns takes its types from the function's own**: in
  `taxer(factor: bigdouble) (net: bigdouble) => bigdouble`, `(net) => net * factor` asked to write `net`'s type
  again (N0119). A variable that holds a function is called with its parameters' types (`withTax(100)`), and what it
  gives has its type.

- **An `int` given where a `double` goes is a `double` there, in every dialect.** `half(n: int) double = n`,
  `ratio: double = count`, an argument, a list (`weights: double[] = [1, n]`) and what a lambda gives
  (`sumBy(items, (i) => i.count)`: the helpers of numbers take `double`) passed the check, did not compile in Dart
  and printed `2` instead of `2.0` in Python. The value is converted where the type asked for is known, also in a
  constructor of the type definitions (`SizedBox(width = n)`); an `int[]` given for a `double[]` is a new list.

- **An enum's item has one member, the same in every dialect**: `value` in a key-value enum (`level.value` is
  `High`), `name` in the others (`role.name` is `admin`). `level.value` was `undefined` in TypeScript and passed the
  check. Any other member of an item is N0116, with its fix.

- **A class of the app named like one of Flutter's no longer warns in every file.** A project's `Summary` or
  `Category` (names of `foundation.dart`) was hidden from the imports of `material.dart` and `widgets.dart`, which do
  not export them: `flutter analyze` answered `undefined_hidden_name` in each file and `nuclear analyze` failed. A
  name is hidden only from the libraries that can export it. The integration test `nuclear make integration` writes
  had a comment `flutter analyze` reported too.
- **A mobile app with no component yet passes `nuclear analyze`**: its generated `synapsis.g.dart` had a warning of
  `flutter analyze` (the injector, an unused variable).
- **A command ended from outside ends what it started.** `kill <pid>` of `nuclear run` (a process manager, an
  agent's script that started it in the background) ended only the command: the server stayed and held its port, so
  the next `nuclear run` found it busy; a `nuclear device` left its `flutter run` and its window. On SIGTERM or SIGHUP
  the command now ends every process below it and waits for them.
- `nuclear install` of a `fastapi` project no longer prints setuptools' warning block of an editable install
  (`BuildBackendWarning ... !!`) each time; `nuclear explain` with nothing on its input says so (it printed
  `✗ Error` and left with 0).
- **Security: a backend's guards check its MCP endpoint.** A `fastapi` backend with `guards` (`nuclear new --token`)
  and an `mcp` answered at `/mcp` without the token. It is refused as every route is (the backend platform's
  CHANGELOG).
- **Web: a stream listened to while the WebSocket connects no longer throws `the socket is not open`** (the web
  platform's CHANGELOG).
- **The MCP server's `tool_finder(tool = "gen_resource")` finds a tool without its set** (it answered the list of
  every set). A test calls every tool of every set through `tool_run`.
- **What `awaitAll` gives has a type**: the list of what its futures give. `squares = ~awaitAll(...)` then
  `squares.first` or `squares.isEmpty` asked to declare the type (N0115), and `squares.filter(...).length` passed the
  check and was written `.length` in Python (an `AttributeError`). `length` of a value without a type asks for its
  type in Python and TypeScript, as the reference says (`Bytes` has a `length` too, which hid the rule). **A project
  that built before can get N0115 on such a line** (a test that counts a list of a JSON body,
  `page.body["results"].length`): declare it, `results: any[] = page.body["results"]`, then `results.length`.
- **A date is the same in every dialect.** In TypeScript every date was read in UTC: `DateTime(2026, 3, 9, 23).hour`
  gave the hour in UTC, `toLocal()` changed nothing and `isUtc` was always true (Nuclear Chat's web page showed its
  hours in UTC), and `==` of two dates compared the objects. A local date is now a `Dates.Local`, read in local time.
  In Python, a local date met with one in UTC (`difference`, `isBefore`, `isAfter`) raised a `TypeError`, and `toIso()`
  of a local date wrote the local hour with a `Z`. `toIso()` is the instant in UTC with its milliseconds everywhere
  (Dart wrote a local date without `Z`, and microseconds), and `==` of two dates asks for the same instant.
- **`DateTime.parse` reads the same texts in every dialect** (the reference says which): `2026-02-30` was the 2nd of
  March in TypeScript and Dart and `null` in Python; `March 9, 2026`, `2026-3-9` and `2026` were dates only in
  TypeScript, `20260309T090000Z` only in Dart and Python; with an offset (`+02:00`) Python kept the hour of that
  zone. **Changed**: a text that only one target took for a date is `null` now.
- **A generated integration test removes the row it added.** `gen resource --source contract --screen` wrote a test
  that pressed the first *Delete* of the list: against a backend that already held rows it removed another one's
  row, failed, and left its own behind. It presses the button of its own row.
- **An `is T ->` arm of a `match` narrows its subject**, as `if x is T` does: the members of `T` are translated
  inside the arm, in a statement and in a value (`is string -> value.length` was `value.length` in Python).
  TypeScript: `x is int` is `(typeof x === 'number' && Number.isInteger(x))`, which narrows the variable
  (`Number.isInteger` alone did not: `value + 1` did not compile on a union).
- **`nuclear test --integration` runs each file of `integration_test/` in its own run** (Flutter on a desktop
  device cannot start a second file of the same run: an app with two resources failed), and a file named after
  `--` is run instead of the whole folder.
- **A member of Nuclear's library after a `?.` is translated in every dialect.** `name?.upper()`, `xs?.first`,
  `xs?.max()`, `found?.text` kept Nuclear's name in TypeScript and Dart (it did not compile, and a name that is not
  Nuclear's passed `check`), and `a?.length` did in Python. Where `?.` is native the chain stays the target's own
  when the member is `value.member` there (`a?.toUpperCase()`); otherwise it is a function of the value
  (`_opt(xs, (_v2) => _max(_v2))`), null with its receiver.
- **The name an arm binds has the Result's type** (`Err(e) -> print(e.length)`): the library's members on it are
  translated (Python wrote `e.length` and failed at run time).
- **Dart: no `unnecessary_cast` when an arm reads its value more than once.** The value of a `Result` is read
  through `_resultValue(r)` / `_resultError(r)`, written once in the file, instead of a cast at each read.
- **Dart: a member named like a function of `dart:math`** (`log`, `max`, `min`) no longer imports the library
  (`unused_import`).
- **TypeScript: a function, a parameter or a local named `eval` or `arguments` builds** (renamed `eval_`,
  `arguments_`: a module cannot name them, TS1215).
- **`nuclear help gen` says what the web platform has**: the client of a contract and `gen connection` are mobile's.
- **`nuclear --version`** (also `-V` and `nuclear version`) prints the version installed; it printed the whole help.
- **The registry of projects survives an install.** `projects.json` was kept inside the installation
  (`~/.local/share/nuclearlang/`, `%LOCALAPPDATA%\nuclearlang\`), which every installer replaces: each update
  forgot every project of the machine until it was built again. It is now in the user's state folder
  (`~/.local/state/nuclearlang/projects.json`; `%APPDATA%\nuclearlang\` on Windows), which the uninstaller removes.
- **A fix names what the source writes** in the Python dialects too: the quick fix of N0121 wrote the name as Python
  has it (`team_of_channel`) into the `.nuc`; it writes `teamOfChannel`.
- **Python: the receiver of a `?.` is evaluated once, whatever follows it.** `find(1)?.describe() ?? "none"` made
  the call twice (another output than TypeScript and Dart, and a `reportOptionalMemberAccess` of pyright), and
  `find()?.name.length` wrote a member Python does not have. The rest of the chain is now a function of the
  receiver's value (`_opt(find(1), lambda _v2: _v2.describe())`), with every member translated as anywhere else.
- **`nuclear gen resource` with a `DateTime` or a `boolean` field writes code that works.** The generated tests
  had no value for a date (`at =,`: the new project did not pass `check`); a client's form drew a boolean as a text
  field it could never send, and its integration test typed only the texts, so a required number or date stopped the
  save. Now every basic type has its value, a boolean is a checkbox that may stay unchecked, a date is typed as
  `2026-01-15 09:30`, and the integration test fills every field the form asks.
- **A form's `DateTime` field (mobile) is read from its text**, with its rule and its message, instead of failing at
  the first save; **a date outside a model travels as its ISO text** in both backend dialects (a test's request body,
  an HTTP repository's query).
- **Nuclear Builder and the chat are experimental in the editors.** In VS Code, Nuclear Builder, Your software
  company, Reports, Nuclear Atlas and Nuclear Chat are hidden until the button *Experimental* of Settings and
  integrations is on (`nuclear.experimental`, off by default, for everyone: who used the Builder turns it on once;
  nothing is deleted). In JetBrains the Builder's tool window is behind a checkbox *Experimental*. The MCP server,
  the command line and the chat's own service are unchanged.
- **Fix: a `stateful` screen reaches its managers again.** `Manager.method()` in `initState` (or any method) of a
  `stateful` screen with `@screen(providers = [Manager])` was refused with N0228 since 0.104.0, though its `State`
  has the `context` the read needs. N0228 stays for a method of a `stateless` screen that takes no `context`.
- **A `match` that names every item of an enum gives a value in every target.** As the last line of a function it
  was written without its last case (TypeScript TS2366, Dart `body_might_complete_normally`), and as the value of a
  variable it asked for a `_` arm no item was left for. Its last arm is now the other case; a value that may be
  missing (`Tax?`) still needs its `_`.
- **`for a, b in` over a list, a set, a text or a range is an error (N0117).** Its two names are a map's key and
  value; on a list `check` passed, Dart and Python did not compile and TypeScript ran with the names crossed.

- **The Windows archives build again (0.104.2; 0.104.0 and 0.104.1 have no release).** Staging NuclearLang's own
  Python and Node.js on Windows failed: Git Bash on the runner has no `unzip`, and GNU tar took the runner's `D:\` path
  for a remote host. A `.zip` is unpacked with the system's own `tar.exe` there, and the path is given in its POSIX form.

- **The AI archives build again (0.104.1; the release of 0.104.0 had none).** The MCP server's lock carried the runtime
  as a path, which `uv` refuses as a constraint, and Nuclear Builder's own MCP server was on `mcp` 2 while FastMCP 3
  needs `mcp` 1: the services share one Python. `nuclear-builder mcp` is now on FastMCP 3, as the kind `mcp` and the
  Nuclear MCP server are; the same tools, names and answers. The delivery gate builds and tries the AI archive (`ai`).

- **Nuclear Builder's checks at the same time share the budget evenly under load.** A check's share read what the
  budget had left and what the running checks held at two moments: a check that spent between them made the next
  share too big and the last one empty. Both are now read under the run's lock.

- **N0122: a required parameter after one with a value** (`page(size: int = 10, query: string)`), in every
  dialect; Python and Dart used to come out invalid. The message says how to move it (not moved for you: a call in
  another file could pass it by its place). **N0102 also for a dependency named like a method** (`Service(pages:
  Pages)` with `pages()`): Python's field hid the method, TypeScript and Dart did not compile.

- **`not xs.isEmpty` as an expert writes it**: `xs.isNotEmpty` in Dart, `xs.length > 0` in TypeScript, `len(xs) > 0`
  in Python (a `not` form of a member in `library.toml`), never `!xs.isEmpty`. **`sorted` and `sort` take a
  comparator**: `xs.sorted((a, b) => b - a)`; every dialect used to drop it and sort ascending. **A container's
  property on a value without a type** (`answer["items"].isEmpty`) is N0115 where the dialect does not write it as
  the value's own: Python's `len(x) == 0` was an AttributeError, TypeScript's always false.

- **What the v2 runs of 2026-12-21 found, fixed**: `new --backend` finds the backend however its folder is written
  (absolute, `users_api` or `../users_api`) and, when none is there, says where it looked and which backends are
  next to it; `nuclear test` of a backend with nothing installed (its `build/` deleted) installs first, as `run`
  does; a database resource's generated tests cover every action (list, change, remove) and a value its rules refuse
  (400); a mobile repository whose route answers or takes a map, or answers `any`, gets a test that compiles; an
  optional text left empty in a form is no value (`Rules.asText`), never `""` that its rules refuse; `pumpScreen`
  shows the screen inside a router, so a splash goes on to its next screen in a test instead of failing with
  "No GoRouter found in context".

- **A `match` arm takes another `match` and a `throw`**: `"exam" -> match score` with its arms below compiles as an
  assignment's `x = match score` did, and `_ -> throw Error("...")` ends a `match` used as a value (its type comes
  from the other arms). A variable that takes a `match` or an `if` written in branches gets its type in every
  dialect (`int n;`, not `var n;`).

- **The app of a backend is generated from its contract**: `nuclear new users_app -p mobile --backend users_api`
  installs the backend's contract and points the connection `api` at its port; `nuclear gen resource users User
  --source contract --screen users` writes the use cases, the screen (the list, the form with the contract's rules
  as its `editing` state, the confirmation of a delete, a message from an event), its tests and an integration test
  against the running backend; `nuclear gen connection` writes the settings screen of the backend's address.
  Generated and verified end to end: `check`, `test`, `analyze` and the integration test green with nothing
  written by hand. MCP: `project_new {backend}`, `gen_resource {source: "contract"}`, `gen_connection`.
- **Rules in a resource's fields**: `--fields "email:string@email@maxLength(255)@unique"`: the model validates
  them, the column is `length` and `unique`, creating or changing to a taken value answers 409, and the tests'
  samples keep the rules.
- **What a generator wrote, without opening it**: `gen --outline`, `contracts update` and `new --backend` answer the
  signatures of what they wrote; the MCP's `gen_*`, `contracts_update` and `project_new` give them to the agent.
- **`nuclear gen docs`** (MCP `docs_update`): a project's README (its commands with the real address, its
  endpoints or screens, components, backends, tests), the map in its architecture document and the workspace's
  README, written from the code between markers.
- **The plan has an inventory the user approves**: `start_build` answers the checklist to present, and with
  `inventory` asks the user; no tool writes before the yes.
- **`nuclear check` says what Dart's analyzer would warn**: a `!` on a value the `if` above proved not null (N0121,
  with its fix), and the screen's `context` used after a `~` of its method (N0229, with the pattern to write).
- **Flutter's test library has type definitions** (`flutter_test@3.47.8`), and `defs search` finds members too
  (`byIcon`: `CommonFinders.byIcon`); `nuclear help Duration` answers a target class's definitions.
- **`http_request` answers JSON** (`{request, status, body}`), the body parsed when it is JSON.
- **`mcpClient(..., session = true)`** keeps one session for every call of a test, as a real client does.

- **What a checked app still got wrong, now named by `nuclear check`**: `toString()` of a value without a type (a
  test's `answer.body["id"]`) is every value's, never a boolean's (`"true"` in a URL before); `Duration(milliseconds:
  300)` says named arguments use `=`, with its fix, instead of "not defined"; a `@state` method that gives another
  value than its state holds, or any value to a `boolean` state, is N0216 (Dart refused it after a clean check). The
  MCP tool `make` takes `route` and needs no `component` for the app's own kinds (`event`, `page`, `widget`); the
  event skeleton's comment no longer makes the analyzer warn. A form's field with a default (`id: int = 0`) is no
  longer a required parameter in Dart; a function of a test file named like a word of the generated tests (`one`, a
  repository's method) no longer makes them import the test file; the MCP `fmt` formats a whole project.

- **A mobile app says what it asks of the device**: `permissions(camera = "To scan your tickets", cleartext = true)`
  in `config.nuc` (`camera`, `microphone`, `location`, `photos`, `contacts`, `notifications`, `cleartext`) is written
  in the Android manifest and the iOS Info.plist at every build, and taken out when removed. The network is always
  granted: a release APK could not reach its backend before. The MCP manual's page `mobile/device` tells an agent
  what to check for each feature and dependency, and `project_cmd` builds the release (`target: "apk"`).
- **An app points at its user's server**: `Http.changeAddress(url)` changes a connection's address and keeps it on
  the device (`null` goes back to the config's; `address` is the current one). An error answer's own `message`
  reaches `HttpError.message` on mobile, as on web. The kept address belongs to the config's: a build whose `env`
  gives another one starts with it (an agent's app called a port of another app of the same name).
- **`nuclear workspace add <app> --existing`** (MCP `app_add` with `existing`) registers a project already in the
  workspace's folder.
- **Fixed:** `nuclear contracts update` wrote a backend's `@pattern(r"^\s*\S")` as text the client could not
  compile; the MCP handshake gave FastMCP's version instead of the app's (`app(version)`).
- **The MCP server offers NuclearLang** once when a request to build software names no technology.
- **`nuclear check` finds what made Dart refuse a checked app**: a statemanager's method called outside the screen
  that provides it (N0227: `UsersManager.create(form)` in a dialog), a static member a class of the type definitions
  does not have (N0116: `Icons.settings_outline_rounded`), and `~` before a use case that awaits nothing called on
  its name in a test (N0224). A field that may be missing, read after a check that it is there (`if id != null`), is
  written `id!` in Dart, as TypeScript and Python already took it; an optional constructor parameter was `int??` in
  Dart. `expect(condition)` in a mobile test is a condition, as in the backend. `startSynapsis()` called by a second
  integration test of the same run starts the app again instead of failing.
- **The MCP server says where everything is and what each tool takes**, after an agent spent 137 steps where it
  needed 18 written directly: the page `map` (what Nuclear and the server do, the tool or page of each need, what
  they do not do), the rule that nothing about Nuclear is read outside the server (not the installation, `build/`
  or a runtime's sources), the plan of an app of a backend step by step (its contract named `api`, the use cases,
  the screens, `check` and the unit tests as what finds and names each error to fix, the release; tests of the real
  app against its backend only when the user asks). Each tool says its parameters and
  where it fits; `tool_run` answers a tool's parameters when a call does not match them and runs the eight tools
  always listed too; `test` runs a mobile app's integration tests on a device (`integration`, `device`);
  `project_new` takes the project's own folder as its parent and makes a missing one. The manual says what the
  agents had to guess: the forms' messages come translated, the texts' nested JSON, a dialog that reaches the
  screen's managers, the widget test helpers, what `@states` expects of a manager that loads in its constructor, the
  API's documentation at `/openapi.json`.
- **`nuclear build --apk`** is refused with the right form (`nuclear build apk`) instead of only transpiling.
- **The MCP `test` answers each failed test with what it expected and what it got** (`failed_tests`: its name, its
  Expected, Actual and Which), the failing `.nuc` lines once and relative to the project, and the raw output only
  when no failed test could be read: an agent ran Flutter on `build/` to see why a `@states` failed, and the same
  29 runs answered 137k characters.
- **What a checked mobile app still got wrong in Dart, found by `nuclear check` or fixed**: a method of a screen
  that reaches its managers without a `context` (N0228: Dart had no `context` there); a state model's field that
  may be missing (`editing: User?`) was `User??` and its builder read it with `!`; a `@states` test without a body
  (the states of the manager's constructor) was not a test. A new app (`nuclear new -p mobile`) registers
  `Translations(locales = ["en"])` and gives the app its locale: another language's texts were never read. The
  manual says how a screen shows a message after saving (an event and `EventListener`, never in a state's
  callback, where Flutter refuses it), that the form of a list is a state of its screen, the toast's colors and
  that a test showing a toast waits for it. The plans ask `check` and the unit tests to find each error, and the
  agent to fix only what they name; tests of the real app against its backend only when the user asks.
- **Fixed:** `nuclear gen resource ... --plural users` wrote `usersController`, `Listusers` and `usersTest`, which do
  not compile: the plural is taken as the name is (`users` and `Users` are the same). A `,` after the last line of
  a multi-line lambda given as an argument is named as such, with its fix (delete it), instead of "expected end of
  line".

- **The MCP server is Nuclear's manual, read on demand** (ADR-platform-0019): an agent building with Nuclear spent
  about four times the tokens of the same app written directly. Now `nuclear-mcp` lists eight tools (`nuclear_intro`,
  `start_build`, `tool_finder`, `tool_run`, `manual`, `rules`, `check`, `test`) in 3.3k characters instead of 92 in
  23.6k; the others are in sets found with `tool_finder` and run with `tool_run`. The agent asks the user before
  using NuclearLang, plans with `start_build` (the tools that write refuse until then) and reads only the rules of
  the kinds each step writes, from 49 short pages packaged with the server. New tools: `project_new`, `make` (any kind
  of the platform), `install_dependency`, `remove_dependency`, `contracts_update`, `fix`, `defs_search`,
  `project_run`, `project_stop`, `devices_list`, `http_request` (a backend tested end to end), `mcp_inspect`. The
  server is written in Nuclear as a Synapsis backend with the `mcp` kind; `nuclear make mcp` writes an MCP server's
  skeleton. `nuclear-mcp tools` and `--skip` are gone.
- **Fixed, found by the agents that measured it**: `nuclear gen resource --fields "phone?:string"` wrote
  `phone? = input.phone?`, which does not compile; a `?` after the name is now an optional field, as after the type.
  `nuclear make` offers only the kinds the project's dialect has (`mcp` is not in `nestjs` yet).
- **The Smart Graph and the Nuclear Developer are archived** (branch `archive/smart-graph`): no embeddings model,
  vector store or service at login for the agents; an update stops and removes the old ones and says where the
  graph's data stays.

- **An enum prints the same in every dialect**: its value (`low("Low")` prints `Low`), or its item's name when its items
  have none (`green`), in `print` and in `"${x}"`; before, TypeScript printed a number and Dart and Python
  `Color.green`. A member or an element of an `any` prints `true`, `false` and `null` as Nuclear does. A type of the
  language written as a value (`take(string)`) is N0106 instead of a name the target does not have.
- **NuclearLang is standalone.** Every version carries its own Python 3.13.18 and Node.js 26.15.1, on every system:
  `fastapi`, `nestjs` and `react` projects run on a machine with neither, and the ones of the machine are never used in
  their place (`NUCLEAR_PYTHON` and `NUCLEAR_NODE` still name yours). `nuclear setup node|python` no longer downloads
  anything.
- **The installer suggests the Flutter that NuclearLang supports** (3.47.8; 3.47.9 too) when none is on the machine, and
  installs it only if you say yes. `nuclear setup flutter` installs that exact version, not the latest, in a folder of
  its own: your Flutter and your PATH stay as they are (`--dir` is gone). `nuclear doctor` and the editor say when your
  version is not a supported one; it still works, with a warning. On Windows too. The CI that Nuclear Builder writes for
  a mobile app uses the same version.

- **MCP servers written in Nuclear** (spec 026, `fastapi`; `nestjs` postponed by the user): the backend's plugin
  `mcp` and the kind `mcp`, whose methods are tools, resources and prompts (`@tool`, `@resource("uri")`, `@prompt`,
  `@middleware`, `@mount`), served at `/mcp` over FastMCP 2.14.7 and listed in the contract, so HTTP Connections
  inspects them (VS Code and JetBrains). The same answers as FastMCP: a parity check compares a FastMCP server with its
  twin in Nuclear (0 differences), and FastMCP's own tests are being ported to Nuclear (`checks/mcp-conformance/`).
  Found by them and fixed: the order of declaration, the model's schema of a structured result, a resource's or a
  prompt's `Err` (it was a tool's error), `onDuplicateTools`/`Resources`/`Prompts`, the test client's answers read
  with Nuclear's names (`mimeType`). A URI template's query (`{?format,limit}`) is linked to the method's parameters,
  and N0315 now checks every name of a URI template's expressions, not only `{name}` segments.
  A parameter of an `mcp` method takes a model field's rules (`bounded(@min(1) count: int)`: `"minimum": 1` in its
  schema, a call with `0` refused) and its doc comment's `@param` is its description; a rule on a parameter that no
  template writes is N0218 instead of being lost in silence. A port uses Nuclear's equivalent: unions
  (`Data | string`), asynchronous methods (`~name`), a field's wire name and the text a method writes
  (`McpToolResult`) are FastMCP's tests of them.
- In Python, a name the project declares is written in snake case even where Python's type definitions have it (a
  method `formatMessage` was kept in camelCase, a member of `logging.Formatter`); a member that overrides one of a
  class of the definitions it extends keeps its name.
- An `mcp` extends another (`mcp PublicNotes: NotesServer`), with the base's tools, resources and prompts; a kind
  whose template writes no base refuses one with N0218 (a fastapi `model` with a base lost it in silence).
- The MCP test client answers `initialize` (the server's name and instructions), gives a URL as its text and reads a
  model's field by its key (`annotations["Cache-Control"]`).
- The servers an `mcp` mounts are mounted in the order of its constructor (they were in the order of their names):
  a later one wins a name both have, as in FastMCP.
- In Python, a doc comment that ends with a quote (`// mounted under "nested"`) wrote a docstring that did not
  compile.
- A `@middleware` hook refuses an operation by returning an `Err` (`Result<Error, any>`), as a tool does.
- **MCP servers run on FastMCP 3** (3.4.16; it was 2.14.7, with two advisories fixed only in 3). What changes in
  Nuclear: `onDuplicate` is one setting for tools, resources and prompts (`onDuplicateTools`, `onDuplicateResources`
  and `onDuplicatePrompts` are refused with its name); `~ctx.getState(key)` and `~ctx.setState(key, value)` are awaited
  and keep the value for the session; `(~ctx.readResource(uri)).contents` are a resource's contents. What a client
  sees from FastMCP 3: its error texts (`Component already exists: tool:add`), a tool's input schema with
  `"additionalProperties": false`, its metadata under `fastmcp` (not `_fastmcp`), a map answered by a resource as
  `json.dumps` writes it, a mounted resource's name without the prefix. Kept as before: a model or a list answered by a
  resource, one `McpMessage` answered by a prompt, the later mounted server winning a name.
- The MCP test client answers what a server asks: `mcpClient(server, onLog, onProgress, onSampling, onElicitation,
  roots)`, with `McpElicitResult(action = "decline")` to decline (`fastapi`). FastMCP's tests are all ported: 604 of
  1 254, the rest a form of Python, outside the kind or postponed (`checks/mcp-conformance/README.md`).
- `mcp(...)` of `config.nuc` (`fastapi`): the settings of the MCP middleware, one set for the project: `rateLimit`,
  `rateLimitBurst`, `rateLimitGlobal`, `errorsTraceback`, `errorsTransform`, `loggingPayloads`,
  `loggingMaxPayloadLength`, `cacheTtl`, `cacheMaxItemSize`. A dialect declares such a section with its names and kinds
  (`[project.manifest.options.<section>]`); the compiler refuses another name or a value of another kind (N0303).
- Advisories: `filelock` 4.6.2 (it was 4.2.7); in NestJS projects and `synapsis-nest`, `tar` 8 and `glob` 14 instead of
  the versions `sqlite3` and `sequelize-typescript` bring (npm `overrides`). `orjson` 3.13.0 has four with no fixed
  version: written in the app check's known findings (the runtime does not call it).
- A `@middleware` hook reads and changes MCP's messages and results with Nuclear's names
  (`context.message.params.clientInfo`, `tool.annotations.readOnlyHint = true`): in Python they were looked up in snake
  case and failed.

- **The Synapsis device and ▷ Run of a mobile app work again with the Flutter extension 3.148** (Dart-Code skips every
  folder named `build`, where the app is generated, so it saw no Flutter app: "VS Code refused the launch",
  `command 'flutter.selectDevice' not found`). A workspace has `.workspace/<folder>.code-workspace` (its folder and each
  built mobile app, written by `nuclear workspace` and every mobile build); the VS Code extension reopens a bare folder
  on it and a run waits until the Flutter extension sees the app. The same with Dart-Code 3.140 to 3.146.

- **An agent that builds a workspace from an API spends far less.** Found with an OpenCode agent that built a backend
  for frontend, a website and an app over The One API, and spent 4 times the tokens of the same work without Nuclear:
  the generator took the API's page `{docs: [...], total, page}` for the item, so the agent rewrote 145 files by
  hand. `gen resource --from-json` (MCP `generate_resource`) now knows a page by its neighbours (`total`, `page`,
  `next`...) whatever its list is called, and a key `_id` is the model's `id`. `graph_strategy` gives a request for a
  backend, a website and an app the plan of a whole system (a workspace, one app per platform, the backend first, the
  clients from its contract, never the API again), and "create a workspace" the plan of a new project, never a
  migration. `nuclear_start` is less than half as long (the atlas one line per group) and `nuclear_brief` gives the
  base language part once per session (`full = true` repeats it).
- **An agent generates first and reads only the part it needs.** Measured with OpenCode on the same task with and
  without Nuclear: the agent read the whole `fastapi` reference (34.7 k chars) before generating a backend it then
  wrote none of, and that one answer was paid again on 50 turns. `nuclear_doc` now answers a long topic as its
  sections with their sizes (an example: its files) and `section` one section whole; `nuclear_start`'s first rule
  and `graph_strategy`'s plan say to run the generators first and read only the section a hand-written piece needs.
  `nuclear_brief` takes `platform` (the server's own texts named it, and the backend sheet came instead).
- **The MCP server is the agents' oracle** (spec 025): Nuclear Builder's agents cost less and take less time for the
  same work. Each tool reaches an agent of the factory once (`nuclear-mcp --skip`: 45 tools instead of 92); OpenCode's
  agents never get the user's own `~/.claude` instructions and skills, nor OpenCode's tools the factory does not use,
  and never read nor change `build/`, `node_modules/` or `dist/`; a step's prompt sends the agent to the oracle first
  and names where each document it already holds is; Anthropic's requests cache their prefix (a cache read priced as
  it is). Measured on one spec with Haiku: -40 % to -43 % tokens in, -49 % time, -60 % files read by hand. The ledger
  and `nuclear-builder metrics --view context` say each step's turns, tool calls and reads by hand. A local model whose
  window is too small (Ollama gives 4 096 tokens under 24 GiB of VRAM) is refused before any call with its fix, and
  Ollama's *the prompt is longer than the context length* is said with the same fix (a `-32k` variant made with
  `PARAMETER num_ctx 32768`). Fix: a run whose agent marked several checks at once tore `checks.json` and the engine
  fell.
- **A project's documents point to the oracle** (spec 025): `nuclear new` writes in `docs/README.md` and `AGENTS.md`
  that Nuclear is asked of the MCP server and never copied into the project, whose documents hold its own architecture
  (its components' layers, where each piece goes), business and decisions; `nuclear agent init` adds the section to a
  project made before.
- **An empty text under `@required` answers the rule `required`** in every backend dialect, never `minLength`
  (ADR-synapsis-0014); `@minLength(1)` still answers `minLength`.

- **Migrating a project into Nuclear** (ADR-platform-0015; the user: "one of the most important features of the ecosystem"): an agent asked to migrate a project of another technology refused, because the rules and the Smart Graph said Nuclear "cannot read TypeScript, Dart or Python". Now the transpiler still reads only `.nuc`, and an agent reads the original as the specification and rewrites it in Nuclear with the tools. New MCP tool `migration_inspect(folder)` (read-only): each app of the original (`package.json`, `pubspec.yaml`, `pyproject.toml`, `requirements.txt`), its language and frameworks, the Nuclear platform and dialect it becomes (React → `web`/`react`; Flutter, React Native → `mobile`/`flutter`; Express, NestJS → `backend`/`nestjs`; FastAPI, Flask, Django → `backend`/`fastapi`), its database plugin and what becomes of each dependency. The graph's new strategy `strategy:migrate-project` is the plan (inventory, workspace, one spec per component, the generators, the rest in Nuclear, the original's tests as the proof), with `can:migrate-a-project`. Express is a source like any other: it is postponed only as a dialect.
- **No agent changes Nuclear; the installation is sealed** (ADR-platform-0016): the installers write `.seal` (size, time and SHA-256 of every file of `bin/`, `dialects/`, `platforms/`, `generators/`) and make those folders read-only; every build and check compares sizes and times (once per process) and refuses a changed installation (**N0226**), `nuclear doctor` compares the hashes. A dialect from outside the installation (a project's `dialects/`, `--dialect-path`, `NUCLEAR_DIALECT_PATH`) with the name of an installed one is refused (**N0225**): before, a folder `dialects/fastapi/` in a project replaced the installed dialect. `nuclear doctor --seal` is the installers' last step. The rule, `cannot:change-nuclear`, is in the skill, `nuclear_start`, the MCP server's instructions and the project's `AGENTS.md`.

- HTTP Connections no longer repeats an endpoint: a mobile or web app's call to the window's own backend is that backend's route, shown once with the apps that call it (`api · app, web`); a call to another service (a weather API) stays under the app. The HTTP Connections request tests, never run before, now run with the extension's tests.
- Fix: a mobile app whose packages an earlier release fetched failed with `Couldn't resolve the package 'decimal'` (the `synapsis` runtime of 0.100 needs it, and `pub get` ran again only when the app's own pubspec changed): `nuclear build` runs `pub get` again when another version of the platform made the last one.
- **Exact numbers in mobile and web apps** (ADR-lang-0015, the backend's rule ADR-backend-0003): a model's `bigint` and `bigdouble` fields are exact in `flutter` (`BigInt`, `Decimal` of `package:decimal`, which `nuclear build` adds to the app's `pubspec.yaml` when the code uses it) and `react` (`bigint`, the dialect's decimal). Their JSON is a text both ways, the language's `toString()` (`"0.3"`, `"2.0"`); an answer whose exact field is a JSON number, another text or more than 1000 digits is a decoding error that fails the call (a `FormatException` on mobile, a `TypeError` on the web), never a rounded value. A client generated from a backend's contract (`contracts(...)`) gets its exact fields, bounds and defaults as `bigint` / `bigdouble`, never `string`; `nuclear gen resource --fields "price:bigdouble"` takes them on both platforms. A mobile local table keeps an exact field's text and its queries compare and sort it by value (`where` with `gt`, `gte`, `lt`, `lte`, `between`, `oneOf`, `ne`, equality, and `orderBy`); a mobile form validates the text of an exact field, and its `@min` / `@max` compare exactly. A route that answers a single exact number is read from its text. The web runtime sends a request's body as its model's `toJson()` (`@key` names were sent as the field's name). A lambda given to a state builder for one of its states takes that state's type (`full = (items) => ...`, the state model in any file), so a `bigdouble` it shows is written `2.0` in every dialect (Dart wrote `2`). Fix: a mobile repository method that answers a `boolean` or another plain value inside a `Result` (a backend's generated `remove`) built Dart that `flutter analyze` refused (`Decode.value` could not infer its type).
- **Exact numbers in mobile and web apps** (ADR-lang-0015, the backend's rule ADR-backend-0003): a model's `bigint` and `bigdouble` fields are exact in `flutter` (`BigInt`, `Decimal` of `package:decimal`, which `nuclear build` adds to the app's `pubspec.yaml` when the code uses it) and `react` (`bigint`, the dialect's decimal). Their JSON is a text both ways, the language's `toString()` (`"0.3"`, `"2.0"`); an answer whose exact field is a JSON number, another text or more than 1000 digits is a decoding error that fails the call (a `FormatException` on mobile, a `TypeError` on the web), never a rounded value. A client generated from a backend's contract (`contracts(...)`) gets its exact fields, bounds and defaults as `bigint` / `bigdouble`, never `string`; `nuclear gen resource --fields "price:bigdouble"` takes them on both platforms. A mobile local table keeps an exact field's text and its queries compare and sort it by value (`where` with `gt`, `gte`, `lt`, `lte`, `between`, `oneOf`, `ne`, equality, and `orderBy`); a mobile form validates the text of an exact field, and its `@min` / `@max` compare exactly. A route that answers a single exact number is read from its text. The web runtime sends a request's body as its model's `toJson()` (`@key` names were sent as the field's name). Fix: a mobile repository method that answers a `boolean` or another plain value inside a `Result` (a backend's generated `remove`) built Dart that `flutter analyze` refused (`Decode.value` could not infer its type).
- **Nuclear Monitor for every app: a web app and a mobile app are watched and measured too** (the user: "Monitor for everything"). A measured app in a browser (a `react` app; a `flutter` app on the Synapsis device, which is Flutter web) posts its report every two seconds to a **collector** (the editor's, one per window; `nuclear run --monitor`'s own without the editor) on 127.0.0.1, with a random port, a token and the project's key, taken only from the app's own origin, and written to the project's `.nuclear/monitor/report.json`, so `nuclear monitor --json` stays the only source of hot spots. The address reaches the build as `NUCLEAR_MONITOR_URL` (rebuilds on save keep it). The Dart runtime no longer touches `dart:io` in a browser: its host there is a second generated file, `nuclear/monitor_web.dart` (the dialects' new optional template `monitor_runtime_web`), imported conditionally; the TypeScript runtime posts from its browser branch with the page's own `fetch` (not counted). The **console** of such an app is its page's: the web device writes the page's prints, its errors with their stack and each request to a server into the run log, the Synapsis device the requests (Flutter's output already has the prints and errors): a request with no answer is an error with its reason (`ERROR GET http://127.0.0.1:8000/films net::ERR_CONNECTION_REFUSED`), the cause behind "No connection to the server". `nuclear monitor` reads a browser's requests with their address, a page's errors, and Flutter's web errors with their frames (`DartError: …` was plain output; *Open in the code* now lands on the `.nuc` line). A device that stops ends its run in the log (the Monitor said *Running* after it closed). Not yet: an app on a real phone or an emulator (it cannot reach the editor's 127.0.0.1).
- **Nuclear Builder runs a station's checks at the same time** (a check is an agent's session of minutes, and a station's ran one after another: Design took 17.7 min on the user's run): the checks by prompt of a station run together, at most `parallelChecks` at once (`.nuclear/builder.json`, 4 by default, 1 to 16; 1 is the earlier one after another), each its own session, step, trace, journal line and cost, in its own temporary copy of the project; what each fixes comes back merged (`git merge-file`), a clash set aside and that check run again on the project. The checks by command and those of `parallel = false` (the role's data: the ones that run the project) go one at a time, in the project. Each check starts with its share of what the budget has left, so together they never overspend; with nothing left none starts. A check that fails is retried alone (process, node, the user's retry in place): those that passed stay passed while the work they judged stays. The page shows each with its spinner, *Now · N checks at the same time*, the log and the journal in the order they ended. Measured with stubbed agents of 1 s, six checks: 6.1 s before, 2.0 s with 4 at once. Older run files and check lists load and retry as before.

- **Go to definition of a helper** (`chunk`, `uniqBy`, `Pair`): in VS Code, F12 and peek on a helper open its file of the library (`array.nuc`, with the helpers around it), read-only and colored as Nuclear, at its declaration. The language server embeds the library and gives it as a document of its own (`nuclear-helper:/array.nuc`, request `nuclear/helperSource`), so nothing names a file of the machine; a name of the file, of its project or of the dialect still goes to that name. JetBrains and Zed keep the hover of a helper (its declaration and doc comment) and find no definition yet.
- **A workspace's apps reach their backend again, in every way they run** (the user's workspace: the api moved to 8008 by the registry of projects while its app and web app called 8000, "No connection to the server", "Failed to fetch"): a project's port never moves by itself. It is the dialect's (8000, 3000, 5173, 8080) or the `PORT` the project sets (`nuclear env set PORT 8010`); the registry only records it, and holds only the person's projects (no temporary folder, no project of Nuclear's installation or source tree; the existing file is cleaned when read). When another process holds the port, `nuclear run` stops and says which process and which Nuclear project hold it, and how to choose another. A web or mobile app of a workspace built in development calls the workspace's backend at the address it really serves on (read from the backend's own files), also when its `.env` only repeats the code's default (what `nuclear new` writes). In the editor: ▷ Serve of a backend or web app becomes ■ Stop while it runs and never starts a second server; the Synapsis device is registered with Flutter on a fresh machine whose folder is a workspace (it refused to launch); switching between the Devices tool and the workspace keeps the device's width (it spanned the whole editor, then came back at half).
- The checks after a tag stop what their fake installs left running (a detached `nuclear update --when-idle` wrote the work folder again after it was removed) and turn the automatic update off there: their work folders no longer stay on /tmp.
- **Exact numbers in a backend** (ADR-backend-0003): an entity's `bigint` is a `BIGINT` column and a `bigdouble` a `NUMERIC(p, s)` (`@column(precision = 40, scale = 20)`; 30 and 10 by default), in `fastapi` and `nestjs` on SQLite, PostgreSQL, MySQL and MariaDB, with migrations; SQLite keeps their text and the runtimes compare and sort it by value; a value the column cannot hold is 409, never rounded. A model's exact field, a body and a parameter read the language's texts (`"price": "0.3"`; a JSON number is 400) and answer `toString()`; `@min` / `@max` of one are exact; the OpenAPI document gives a `string` with its `pattern`. `nuclear gen resource --fields "price:bigdouble"` takes them. Language: a literal given for an exact field of a class built with its fields (`Price(amount = 0.5)`) or as a decorator's argument on one (`@min(0.01)`) takes the field's type. N0308 has two more rules of the contract: `types` (a key is an `int` or a `string`) and `args_for` (`precision` and `scale` only on a `bigdouble`). Fix: a Python file that uses `bigdouble` no longer fails pyright --strict for the helpers it does not call.

- **A backend's search takes a client's text as it is**: new repository words `contains(text)` and `icontains(text)` (`where({ "name": icontains(text) })`) match the rows whose column holds the text, its `%`, `_` and `/` characters, never wildcards, in `fastapi` and `nestjs` on SQLite, PostgreSQL, MySQL and MariaDB (`ilike("%${text}%")` with the text `%` matched every row; `like` and `ilike` stay patterns). An optional field of a model left empty is `null` in every answer of both dialects (**`nestjs` left it out: Breaking** for a `nestjs` client that tells an absent field from `null`). `@created` / `@updated` carry their milliseconds in both (`fastapi` had whole seconds on SQLite and MySQL). The database check compares the three between the dialects.
- **A browser app reaches its backend in development, and every project's address is known** (found in a workspace whose Flutter app, run on Chrome, said "No connection to the server" on every request: the backend's `origins` did not list Flutter's random port, the browser dropped every answer). A registry of the machine's Nuclear projects (`~/.local/share/nuclearlang/projects.json`; `%LOCALAPPDATA%` on Windows), written by `nuclear new`, `build` and `run`: each project's name, folder, platform, dialect, workspace and development address, with its own port (the dialect's, or its `PORT`: the entry above). `nuclear projects [--json]` and the MCP tool `projects_list` show it. `nuclear run` serves on that port (a backend's `PORT`, vite's `--port`, Flutter's `--web-port` on `127.0.0.1`), and a backend run in `development` also lets every address of the registry and any port of `localhost`, `127.0.0.1` and `[::1]` call it from a browser, the same in `fastapi` and `nestjs`; in any other environment only `origins` apply (403, never credentials). A web or mobile app of a workspace built in `development` without an `API_URL` calls the workspace's backend at its address; the backends' default address is `127.0.0.1`, which they listen on (`localhost` may be `::1` first).
- Fix: a file clicked in the workspace's tree opened beside the device instead of in the main editor group: the device locked the user's editor group when the focus was still there. The device's lock now waits until its own group is active, and the tree opens files in the main (leftmost) group, lifting a lock left on it.
- **Exact numbers: `bigint` and `bigdouble`** (ADR-lang-0015): a whole number of any size and an exact decimal (`0.1 + 0.2 == 0.3`), the same value and the same text in TypeScript, Dart and Python. A literal takes the exact type of its place (`id: bigint = 12345678901234567890`, `big + 1`, `price: bigdouble = 19.99`); nothing converts silently (N0119: `n.toBigInt()`, `big.toInt()` gives `int?`); `+ - * % ** ~/`, comparisons and `==`; `bigdouble /` rounds half away from zero to at least 20 decimals; the check functions `text.toBigInt()` / `text.toBigDouble()` give `null` for any other text; members `abs`, `sign`, `round`, `floor`, `ceil`, `truncate`, `roundTo`, `toFixed`, `toInt`, `toDouble`, `toBigInt`, `toBigDouble`, `compareTo` (`-1`, `0`, `1`; a literal argument is exact); lists and maps of them compare values (`==`, `in`). In JSON an exact number travels as the text of `toString()`; what is not theirs yet is N0120 (`bigint / bigint`, bitwise, `is bigint`, `Math`, `Json.encode` of one, a `Set` of `bigdouble`, `sum`/`min`/`max` of a list of them). Fix: a name of the type definitions written only after a dot (`big.pow(3)`) no longer imports its library (`dart:math`, an unused import). A Dart app that uses `bigdouble` needs `package:decimal`. A whole literal beyond 2^53 − 1 outside a `bigint` place is now N0119 (an `int` does not hold it in TypeScript).
- Fix: `nuclear build` of a nestjs project installed by an earlier release installs its packages again before compiling (it compiled against the old runtime: `no exported member 'RequiredPipe'`); found by the new upgrade check of the delivery gate.
- **A backend's search takes a client's text as it is**: new repository words `contains(text)` and `icontains(text)` (`where({ "name": icontains(text) })`) match the rows whose column holds the text, its `%`, `_` and `/` characters, never wildcards, in `fastapi` and `nestjs` on SQLite, PostgreSQL, MySQL and MariaDB (`ilike("%${text}%")` with the text `%` matched every row; `like` and `ilike` stay patterns). An optional field of a model left empty is `null` in every answer of both dialects (**`nestjs` left it out: Breaking** for a `nestjs` client that tells an absent field from `null`). `@created` / `@updated` carry their milliseconds in both (`fastapi` had whole seconds on SQLite and MySQL). The database check compares the three between the dialects.
- The delivery gate runs the projects the previous release made after the update (`installer/tests/run.sh PRJ1`): a `fastapi` and a `nestjs` backend and a `react` app, made, generated, installed and tested by the previous release in a fake `HOME`, then checked, built, tested and run by this tree's `nuclear` until a route answers 200. It fails on the bug 0.96.1 fixed (`No module named synapsis.server`).
- The workflows run their actions on Node.js 24 (GitHub warned that Node.js 20 is deprecated): `actions/checkout` v7, `actions/setup-node` v7, `actions/setup-python` v7, `actions/upload-artifact` v7, `actions/download-artifact` v8, `astral-sh/setup-uv` v10.4.0 and `softprops/action-gh-release` v3.
- The repository is `nuclearlang/nuclearlang` (it was `nuclearlang/lang`): every reference of the tree names it — `nuclear update`, the installers, the release scripts, the Builder's CI files, the extensions' `repository` and `bugs`, the READMEs and the docs (GitHub's redirect from the old name kept them working until now).
- The delivery gate and the checks after a tag remove their work folder on a signal too, and clear the ones earlier killed runs left (1.3 GB each): five of them had filled the shared /tmp and stopped a delivery.
- **Nuclear Monitor shows what your app is doing, live, with no command to type**: the strip's *Monitor* opens on the workspace's selected app (it opened on the workspace's folder and showed the raw error "no .nuclear/monitor/report.json in … or above"), switches among its apps, and runs the app when it is not running, visibly in the terminal `<app> · monitor` (a phone app: the device pick), once by itself and then by *Run and watch*. Its **console** holds the last run: every request (method, path, status, time), every error with its cause and its stack (your code's frames stand out; *Open in the code* goes to the `.nuc` line), the app's own lines, the build, reloads and the stop, filtered by *All*, *Requests* and *Errors*. *Measure the app* keeps the app measured through saves and reloads (the accordion of each function's time). Designed states (starting, running without traffic, could not start with *Try again* and *Details*, no project) in English and Spanish; paths and commands only in *Details*. Reports of earlier versions still draw.
- **`nuclear monitor` says what the app is doing**: the state of its last run (running, starting, stopped, could not start) and its requests and errors with their stack, read from the run log, with the measurements when there are any (it failed without a report); `--json` adds `console`, `project` and `measuring` (the report's keys stay, empty without one). New `nuclear monitor --on` / `--off`: the project measured by every build, watch and run until turned off (`.nuclear/monitor/on`; a save no longer drops the measuring). Fix: the app `nuclear run --monitor` starts writes its report to the project (`NUCLEAR_MONITOR_FILE`), not to its build folder. The MCP tool `project_monitor` returns the console too.
- **A `stateful` no longer needs `super.initState()`**: an override of a method the type definitions mark `must_call_super` (`initState`, `didUpdateWidget`, `dispose`, a mixin's `build`...) gets the call to the method it overrides from the transpiler, with its own arguments, last for teardown (`dispose`, `deactivate`, `close`, `unmount`, `detach`: the dialect's `super_call_last`) and first otherwise; a call already written is not repeated (ADR-lang-0014). Fix: an `initState` without it built Dart with the analyzer's warning `must_call_super`. The Dart definitions record the flag (`must_call_super` in `index.json` and `api.json`).
- Fix: the workspace's *Actions* list drew each key over its action's name (`Ctrl+Alt+R` over `▷ Serve`): the name comes first and its key at the right, dimmed, as VS Code's menus show it.
- Fix: `nuclear run` installs a project's packages again when another version of the platform installed them (`build/.nuclear-installed`): a backend project installed before 0.96 failed with `No module named synapsis.server`, since its runtime stayed the old one.
- The checks after a tag run again, once, a workflow whose job GitHub never gave a runner (macOS runners short of capacity cancelled a release twice), and say which store the extension did not reach (the Marketplace's failures were hidden: its job never fails a release).
- **What the backend's app check found, fixed the same in `fastapi` and `nestjs`**: a WebSocket frame `null` or a frame too large **ended a `nestjs` app**, and a frame's path `7/x` **sent the upgrade's token to another port** of the machine (a frame is now a JSON object or the socket closes 1003, a path stays in the app); one limit of **1 MB for a body and a frame** (`maxBodySize`, 413); **only JSON is a body** (a form answers 415: `nestjs` made rows from forms any web page can send); an `int` is 64 bits, a `double` finite, a parameter exactly its type and given once, a missing one `required`, and `nestjs` keeps a parameter's default; **a page holds at most 100 rows** (`maxPageSize`); **no `/docs` or `/redoc`**; one log line per request and the cause of every 500, never a value the client sent; **the app listens on 127.0.0.1** (`HOST`); no `Server` or `X-Powered-By`; 405 with `Allow`, `HEAD`, `OPTIONS`, paths matched as written; one CORS preflight answer; a guard's header trimmed and refused when repeated; `fastapi` reads a row in one SQL statement and starts with `python -m synapsis.server`. **Breaking** for clients that send forms or bodies over 1 MB, ask for pages over 100 rows or open `/docs`, and for deployments that relied on every network (set `HOST=0.0.0.0`).
- **Every node of a Nuclear Builder run can be retried, smallest first, and a failure never throws the agents' work away**: an agent's call or a command that fails (a timeout, a crash, a broken pipe, a flaky test) is tried again in its step, then the station's part is worked again told what failed, then the station is diagnosed and repaired, and only then the run waits for you (*Retry*, *End as failed*, *Later*) instead of ending failed; every attempt goes on from the files the one before wrote (nothing taken back on a failure, a stop or a crash). A failure no retry can fix (the budget, a missing key, a tool not installed) is asked at once. The bounds are the line's `retries` (`process` 2, `node` 1, `station` 1). By hand: *↻ Retry "<step>"* on the run, *↻* on every step and failed attempt in the node's tree, a station, the whole run (`nuclear-builder retry <id> [--step|--from]`, `run_retry`); each retry is shown as it happens, in English and Spanish, and run files of earlier versions are retried in place too.
- **A failed step of Nuclear Builder is retried alone, and no run loses the agents' work again**: *Retry from the failed step* is the main action of a failed run (every step before it kept, the Developer's code among them), *Retry this step* is in a failed step's detail, and *Start over…* is apart and asks first. Fix: an undo (a failed step, a repair, a retry from a station, a restart) deleted the files the agents wrote with no copy; now each is set aside first in `.nuclear/builder/runs/<run>.set-aside/`, listed under the run. Whatever takes the agents' work back asks first, naming the files and where they are kept: the page's modal (Cancel by default), the terminal (`retry`, `restart` and `spec delete` refuse without `--yes` elsewhere), the tool `run_retry` (`confirm`). Fix: a Builder window that reloads no longer fails the step a run was in (`Broken pipe`).
- `nuclear make` and `nuclear gen` (and the MCP server's generators) refuse a name that is not snake_case or is a reserved word of Nuclear or of the project's target (`_global`, `users_`, `if`, `global` with `fastapi`): such a name was written as a folder (`components/_global`).
- Fix: the workspace's file tree shows what an agent or a Builder run writes while it works (a new component did not appear): the column, drawn again many times a second during a run, made a new files watcher each time and dropped the folders it had not sent yet; the watcher now lives as long as its project, and the project's folders are read again whenever watching starts.
- Fix: the installer's update test follows GitHub's redirects: since the repository became `nuclearlang/nuclearlang` (it was `nuclearlang/lang`), it took the API's redirect for no network and the delivery gate refused the release. The tree still names the old repository in about 90 files, served by the redirect (the installer's roadmap).
- Each notification has a check at its left: done or pending. A run's notification is checked by itself once you answer it; any notification can be marked done, or pending again, with it.
- Fix: the Builder's question card no longer redraws itself every second while a run waits (its buttons flickered and a click could be lost), and its question is in your language (it showed the engine's English).
- Fixed: a team assigned to a workspace or a project answers in its channel in Nuclear Chat (nobody answered there); the welcome stays open while apps are added from it; **Nuclear Atlas's channels are in the Nuclear workspace's column** in VS Code, beside the open conversation, and Atlas reopens on the conversation you were in last; Nuclear Builder shows a run as its simple progress with the spec it works on, follows the runs the team starts from the chat, and a spec asked in a workspace's channel goes to its app (it went to the workspace's folder).
- **Local AI in Nuclear Builder is OpenCode on your Ollama**: choose *Local* for a team member, the Brain or the chat and the picker lists only the models Ollama has installed (`ollama/<tag>`), free, each with the memory it needs; OpenCode as an agent no longer lists them. Nothing installs Ollama or pulls a model; the Nuclear Developer stays on standby (ADR-platform-0013).
- **Three decisions on the backend, the same in every dialect and on SQLite, PostgreSQL, MySQL and MariaDB**: what the database refuses for integrity (a repeated unique value, a foreign key that points at nothing, a row others point to, a null in a required column, a text longer than its column) answers 409 `{ "status": 409, "message": "conflict" }`, as Spring Data REST answers Spring's `DataIntegrityViolationException` (**it answered 500**: of 16 requests at once for one email, one answers 201 and the other fifteen 409 now); a long text is `@column(length = n)`, whose column is the database's `VARCHAR(n)` or, above what it holds, its text type (`@column(length = 100000)` failed on MySQL and MariaDB), and a text longer than its column is refused before it is written on every database (**SQLite kept it**); a rename in a migration is an option of the command, `nuclear migrate make "<message>" --rename <table>=<new table> --rename <table>.<column>=<new column>`, which writes a rename that keeps the rows in the migration of whichever dialect (it was edited by hand in each dialect's migration language). The MCP server's `project_migrate` takes `rename`; the OpenAPI document says the statuses an error may have.
- Fixed (0.94.1): a `fastapi` model with a field named `type` crashed when its class was made (`TypeError: unhashable type: 'dict'`), since 0.94.0's rule of JSON types read the field's schema as a kind; the AI services have such a model, so the release's AI archive did not build.
- **Five decisions on the backend, the same in every dialect and on SQLite, PostgreSQL, MySQL and MariaDB**: a value of another JSON type is refused in a body (a text is never a number or a boolean; `30.0` is a whole number; **a `fastapi` app converted them until now**); a `DateTime` column keeps the fraction of a second everywhere (`DATETIME(6)` on MySQL and MariaDB, from the next `nuclear migrate make` of an existing project); a model built in code is checked in `nestjs` as in `fastapi`; `createTables` makes the schema the migrations make, so `nuclear migrate --fake` over it leaves nothing unseen; the reference says `like` follows the database's case rule and `ilike` is the same everywhere. The database check compares each one between the dialects.
- The language server knows the helpers of the language (`chunk`, `uniqBy`, `Pair`...): completion offers them with their signature and doc comment, hover and signature help explain a call of one, like a function of the project (signature help now also answers for a function of another file of the project). A name the file, its project or the dialect has is never the helper. No go to definition: a helper has no file on an installed machine.
- **TypeORM is the rule of behaviour for migrations in every backend dialect** (ADR-backend-0002): the history is the table `migrations`, one row per migration applied (a database migrated by 0.91 or 0.92 is converted in place); the migrations are ordered by their timestamp, a pending one older than the applied ones runs, `nuclear migrate down` reverts the last one applied; new `--fake` (the history changes, nothing runs: a database that already has its tables comes under migrations) and `--transaction all|each|none` on `up` and `down`, **with `all` as the default** (it was one transaction per migration); `@created` / `@updated` are `NOT NULL DEFAULT CURRENT_TIMESTAMP`, a foreign key has only the rule its relation says, and SQLite's types have the same names, in `fastapi` and `nestjs` (the next `nuclear migrate make` of an existing project writes the change); `make` refuses a changed key. The MCP server's `project_migrate` takes `fake` and `transaction`. The database check fails on any difference between the schemas the dialects leave: there is none on SQLite, PostgreSQL, MySQL and MariaDB.
- The MCP server runs a project's tests: `project_test(project)` builds it and runs them with its dialect's runner, and answers the same in every dialect: how many passed and failed, each failure at its `.nuc` line, and what it means.
- The Smart Graph knows the helpers and the tests: a row per helper of the language (`lib:helper-<name>`: its signature, its meaning and the cases its tests state), the conformance, semantics and benchmark programs as examples with what they print, and what can be answered about them (`can:helpers`, `can:tested-in-every-dialect`, `can:backend-errors`), with the questions the chat is held to.
- The decisions that frame the language's stability and the dialects' parity are one record: ADR-platform-0014 (root rule 16).
- The MCP server makes and applies migrations: `project_migrate(project, action)` with `status`, `make` (`message`), `up` and `down` (`to`: up to, or back to, a migration), the same in every backend dialect. `make`, `up` and `down` ask the user first (a question, or a preview and its token): `up` and `down` change the database of the project's active environment. `nuclear_project` no longer runs `migrate`, which asked nothing.
- **One body for every error and one OpenAPI document, in every backend dialect** (ADR-synapsis-0013): an error answers `{ "status", "message" }`, and an invalid body or parameter adds `errors`, one reason per field (`field`, `rule`, `message`) in Nuclear's words; each runtime converts what its framework reports. `GET /openapi.json` answers the document the transpiler writes from the project, the same in `fastapi` and `nestjs`. A client that read `detail` or `statusCode` reads `message` and `status`.
- **Migrations that behave the same in every backend dialect and database**: `nuclear migrate status`, `nuclear migrate [up] --to <migration>`, `nuclear migrate down --to <migration>`; one transaction per migration (a failed one is never recorded); every unique and foreign key named the same; `make` also warns of a required column added without a default; a database that already has the tables, a migration applied and missing from the folder and two migrations made after the same one are refused with the same message. Fixes: in `nestjs` on SQLite, changing or dropping a column deleted the rows of the tables that pointed to it, a removed unique or foreign key stayed in the database, and a failing migration left half of itself; in `fastapi`, adding or dropping a unique failed, and SQLite's schema changes ran outside the transaction. `nuclear migrate` runs from a build of the tree. The database check runs 11 migration scenarios through the real command on SQLite, PostgreSQL, MySQL and MariaDB.
- **The helpers of lodash are part of the language** (ADR-lang-0013): `chunk`, `uniqBy`, `partition`, `orderBy`, `camelCase`, `pick`, `get`, `merge`, `memoize` and the rest (117, `nuclear help helpers`) are called with no `use`, in every dialect of every platform. The transpiler writes only the helpers a program calls, with the ones they call: into the file itself when it is built alone, into one generated file of the project (`nuclear_helpers`) that each file imports from by name. A program that calls none is exactly what it was. A local, a member, a declaration of the project or a name imported with `use` is always the program's own; a helper wins over a function a target has under the same name.
- **The helpers of lodash, in Nuclear** (`nuclear-synapsis-framework/lodash`): 121 functions over lists, maps, texts, numbers and functions (`chunk`, `difference`, `uniqBy`, `partition`, `orderBy`, `zip`, `camelCase`, `truncate`, `pick`, `get`, `set`, `merge`, `cloneDeep`, `memoize`, `once`, `flow`...), adapted to Nuclear (typed, a lambda as the iteratee, nothing the language's library already has), with 226 cases from lodash's own tests that print the same in TypeScript, Dart and Python. What writing it fixed in the compiler: a lambda takes its parameters' types from the function it is given to; `slice` and `substring` out of range are clamped the same in every target (Dart threw, TypeScript swapped the ends); a method given as a value keeps its object in TypeScript; `x is <string, any>` works in TypeScript and Python and `x is T[]` asks the same in Dart; two texts are compared with `<` in Dart; a map or list literal inside `any` data accepts any value in Dart; a value declared `any` and a nullable decimal are printed the same everywhere; `find()?.name` makes its call once in Python; type parameters named `A`, `B` and declarations named like a word of the target (`range`) are imported right between the files of a project; a parameter list split over lines compiles in Dart.
- **A backend checked against real databases** (`platforms/backend/checks/database-check`, Docker): the same Nuclear project (`store_api`: relations, pagination, a transaction that rolls back, validation, conflicts) built with `fastapi` and `nestjs` on SQLite, PostgreSQL, MySQL and MariaDB: migrations made, applied, read back from the schema, extended on a table with rows and reverted; 57 answers over HTTP that must be byte-identical in both dialects on every database; its unit tests. Fixes it found: in `fastapi` a `DateTime` lost its time zone and its JSON was not `toIso()`'s, changing a row with `@updated` answered 500, route parameters of several words did not bind, a related row carried Python's names, a `@manyToMany` list set on a found row failed, `MariaDB(url)` could not be imported, a `string` column had no length on MySQL; in `nestjs` `ilike` failed off PostgreSQL, a null column was missing from the answer of a create, a `@manyToMany` row carried its join row and a list of texts in a model was validated as one text. Fix (the compiler): `repository.where(...).count()` was written as a list's `count`.
- The generated code measured against an expert's in eight programs (`nuclear-synapsis-framework/eval/thesis/bench`: n-body, binary trees, fannkuch, a collections pipeline, texts, calls, primes, word frequencies), and what they showed fixed: Python reads a map as an expert does (`m.get(k, 0)`, `m[k]`, no helper call in a loop), `sortedBy` / `sortBy` read each key once in TypeScript and Dart and keep the order of equal keys in Dart (its sort did not promise it). Fix (texts are data): the replacement of `replace` / `replaceAll` is never a pattern (JavaScript read `$&` and `$1`, Python's regex `\\1`), `replace` with a `Regex` replaces the first match only in TypeScript and works in Python, and a doc comment with a `\\` is a valid Python docstring.
- **The language's conformance programs** (`nuclearlang/examples/conformance`): every operator, statement and feature of the language as one program per area, built for TypeScript, Dart and Python, checked with each target's own tools with no warning allowed, run and compared; the three must print the same text, on every change of the transpiler (the CI's `language` workflow). Fixes they found: `-(-x)` was a decrement in TypeScript and Dart; a compound assignment as the last line of a typed function returned nothing; a map pattern (`{ low, high } = m`) was not Python; a block lambda that changes a variable of its function failed in Python (`nonlocal`); an optional attribute never set did not exist in Python; `Stack<int>()` and `first<int>(xs)` passed the type as a value in Python; an integer given for a `double` printed without its decimals in Python; an inverted range threw in Dart; `"${true}"`, the sum of a `double[]` and `isOk` of a kept `Result` did not compile in Dart; a local named like a library function (`log`) imported `dart:math`; TypeScript printed the sum of unknown numbers as a decimal, a missing optional attribute as `undefined`, a getter's decimal and a joined list of decimals without `.0`, and compared `m[k] == null` by content; a helper was written for a form that never calls it. New: a function may return a function type (`adder(n: int) (x: int) => int`), a variable is narrowed inside `if x is T`, and type parameters reach the library (`Box("hi").get().upper()`).
- Fix (found on a clean machine in Docker): the welcome's app name, a team without members, the installer's editor box wording.
- The automatic update: every use of NuclearLang (the `nuclear` command, VS Code, the MCP server) looks for a newer release once a day; it installs itself when the user stops working (30 minutes without a use) or within 12 hours. `nuclear update --auto off`, the setting `nuclear.update.auto` or `NUCLEAR_AUTO_UPDATE=0` turn it off.
- Fix (the editor): the Nuclear workspace follows VS Code's folder as VS Code does: no project of another window, nor a deleted one, nor the last workspace opened elsewhere.
- Nuclear Chat renders an agent's Markdown tables, headings, rules, numbered, task and nested lists.
- Fix (the editor): a workspace deleted from the disk no longer blocks the extension: the welcome starts again from creating or opening one, and nothing makes the deleted folder again.
- The editor: a workspace or an app deleted from the disk is shown crossed out, never used (Nuclear Atlas failed on its folder); the welcome asks only what matters (the spending, the notices, the chat's colors); the teams, the reports and Nuclear Builder in a calmer look (*Sala de control*).
- **Nuclear Builder for big work, told as a story** (spec 024): an agent measures a task before the work (≤ 3 files and ≤ 100 lines small, ≤ 10 files and ≤ 400 lines medium: its own; larger, a new feature or several specs: it proposes Nuclear Builder with its count as the reason; playbook `size-a-task`). A run takes several specs (`run_start` `specs`), worked in order, one bill. The specs' language is asked once per project (the editor's offered; `spec new --language`, `spec_create` `language`, kept as `specLanguage`), their headings included.
- A failure is diagnosed and repaired (spec 024): one diagnosis call reads the failure; when it can be fixed the station works once more with it (a failed Quality sends its findings to the Code station); what a station cannot fix alone is asked of the user with its diagnosis (the run waits on `decide-<station>`: a change with the user's decision works it once more, an approval goes on). A check fixes what it finds and fails only for what it could not; what only the user can decide (the CI host, a repository) is listed at the station's gate, once. The repairs count in the run's budget and are said in the team's channel.
- `ci_preview` (and `nuclear-builder export --print`): the CI file the line would write and whether the project's is the same, without writing it. The developer's "tests first" check passes when the new tests fail before their code (`expect = "fail"`); a gate's own user checks (`gate = true`) are answered by its yes. The design cites only the project's ADRs.
- A backend lets the web apps of its config's origins call it (CORS): `origins: string[]` in the `appConfig`, the same in nestjs and fastapi. An invalid body is a 400 in every backend dialect (the fastapi documentation said 422).
- **A channel is a memory** (spec 023 requirement 8): a team's channel is its tech lead, exactly as its direct message (the same prompt, tools, spending and run reports; another team's channel, that team's lead). Every channel, thread and direct message keeps its own durable memory, `.nuclear/builder/chat/memory/<channel>[/<thread>].jsonl`, written without a model call (the user's requests, the specs written, the runs started with their state, the plans stated, the open questions, a line per message older than the chat's 40-message window), given to the member as *What this channel remembers* (newest first, capped) and read only in that channel. `nuclear-builder chat memory <channel> [--thread <t>] [--clear] --json` shows or forgets it. The tech lead's plan starts with a line `Plan: …`.
- **Teams that work like human teams** (spec 023, the engine): Nuclear Atlas only informs (Nuclear, the workspace and the projects, from the Smart Graph); asked for a task it names the free teams (no run in progress) with their tech lead, or offers to make one with the MCP server's team tools; its MCP servers run with `--informs` (`nuclear-mcp --informs`, `nuclear-builder mcp --informs`: no tool that writes a spec, starts a run or builds). The tech lead's first answer to a task is the plan: what, through which stations, who of the team does each part; then the spec and the run. A team has its `method` (Scrum by default) and `instructions`, in every member's prompt (`nuclear-builder team update --method … --instructions …`), and a model for every member (`--kind --provider --model`, `--no-brain`; a member's own wins, `team member update --team-brain` gives it back; `team show` gives each member's `inheritsBrain`). `team list` gives each team's `lead`, its runs in progress and whether it is `free`. `chat-host` gives every team, only the tech leads and Atlas `listed`; Nuclear Chat opens a direct message only for a listed member, keeps the older ones readable (out of the sidebar, found by the switcher). The spending is asked only for an API paid by use; an agent's subscription is not asked unless `forceConfirm`. The MCP server's `team_create` and `team_edit` take `method`, `instructions`, `kind`, `provider`, `model`. Teams of before read as Scrum, without a brain, every member its own.
- The release publishes the extension's checksum (`nuclearlang-<version>.vsix.sha256`): the extension checks against it a file it must take from the release when its own copy is missing.
- Fix (VS Code): the onboarding is resumed where it was after *This window* reloads the editor, a new window or a closed editor (its progress kept by the editor and saved before the reload), the AI services' set-up is its last step until it is finished or declined, and a 0.84.0 welcome never finished comes back once; Nuclear Atlas's chat works before there is an app (on the workspace's folder).
- The editor's Nuclear workspaces (spec 022, VS Code): the workspace holding VS Code's folder (else the last one opened) with its apps as the strip's tabs, the recent workspaces and the projects opened by hand kept by the editor (never lost when VS Code changes folder), *Create / Open a Workspace*, *Add / Remove / Rename an App*, an empty panel that says why, and a welcome in three steps (the workspace, its apps, a tour of each tool) with *Do it with me by chat* through Nuclear Atlas and the MCP server. Nuclear Builder shows a spec written by the MCP server at once. The tutorial and the Synapsis guide start from a workspace, by chat.
- The MCP server organizes the user's work (spec 022): `workspace_create`, `workspace_show`, `workspace_edit`, `workspace_delete`, `app_add`, `app_rename`, `app_remove` (`nuclear workspace`); `spec_create`, `spec_list`, `spec_show`, `spec_edit` (written where Nuclear Builder reads them); `team_list`, `team_show`, `team_create`, `team_edit`, `team_delete`, `member_add`, `member_edit`, `member_remove`, `skills_set` (never a local member). Every change asks the user first: MCP elicitation, or for a client without it a preview and a `confirm` token valid once for 5 minutes for that exact change. A folder is deleted only when the call says so. Its instructions and `nuclear_start` start the work from a workspace. Nuclear Builder has `spec update <id> --stdin` and its tool `spec_update` (the user's). What an agent cannot do yet through the server: `docs/04-specs/022-workspaces-and-mcp/mcp-coverage.md`.
- A service that does not answer at the end of the set-up (found on a new Mac: Nuclear Chat) is waited for, started again and, when another program holds its port without answering, moved to a free port; the port of our own service that is still starting is no longer moved under it; another copy of a service (an older version's, a source install's, one started by hand) is stopped, so one runs; a failure shows the service's own last lines. `installer/tests/stack.sh` checks the stack a real machine is left with.
- The delivery gate: `installer/release/delivery.sh <version>` must pass before a tag (version check, `cargo test`, clippy with 0 warnings, the VS Code extension's compile and tests, Nuclear Builder's, the MCP server's and the backend runtimes' tests, the website exactly as its workflow, `knowledge check`, the archive and every installer test), and `installer/release/after-release.sh <version>` after it (every workflow green, every asset, the site serving the tag's installers, the public one-liner and an update from the previous release in a fake HOME).
- The installer's tests read what the user reads: `OUT1` runs the installer in a terminal of 80 and 60 columns with colors and checks the rendered screen (no internal text, the motto once, no `nuclear intro`, every box's border in its column, no box line wrapped); `UPD1` updates the previous published release and runs `nuclear update` through the installer's link. `NUCLEAR_UPDATE_DRYRUN=1 nuclear update` prints what it would run.
- Fix: in a terminal narrower than a box's text the installer wrapped it past the border (the summary at 60 columns, the header's pixel letters); such a line is now wrapped inside the box, and a narrow terminal gets the header in words. The turning sign's lines are cut to the terminal, so a long one no longer leaves its frames on the screen.

- The installer says only what the user needs: the sign and the motto once (no second banner, no intro), no ADR or internal note, no profile boxes when there is nothing to choose, and boxes that never cut their text.
- `nuclear update` with the latest release already here says so and runs nothing; `--reinstall` installs it all the same.
- The website is published again (its check failed since 0.82.0: the web onboarding example was not what `nuclear new` writes now, `env("API_URL", …)`), so `nuclearlang.github.io/install.sh` is the release's installer again instead of an older one.
- An update downloads the vectors of the knowledge base only when they changed: the release's SHA-256 is asked first, and vectors already here with that checksum are kept (`fetchVectors`, Nuclear Builder's set-up).
- The local models are on standby (ADR-platform-0013): `"localModels": false` in Nuclear Builder's `setup.json`.
  `nuclear-builder setup` offers only the profile `remote`, which now runs the Smart Graph and Nuclear Chat;
  `--profile lite|medium|hard` is refused as on standby; on a machine that had a local profile its first step takes
  away what NuclearLang put there (the Developer's service and launcher, the models it pulled, Ollama when it
  installed it), writes `ai.env` as `remote` and says the GB freed. `setup --plan --json` and `team screen` carry
  `localModels`; `agents`, `models` and `team screen` list no local kind nor Ollama model. A member or tech lead of
  the local kind is worked, on read, by the default external choice (the first agent installed: Claude Code, Codex,
  Gemini CLI, Cursor, OpenCode, Grok Build; else an API provider with a key), told in the team's `warnings`, the file
  of before kept as `.bak`; the chat's general agent defaults to that choice too. The installers never install
  Ollama, a local model or the Developer (a remembered local profile becomes `remote`). The MCP server registers no
  `developer_*` tool (`LOCAL_MODELS`, held to `setup.json` by a test) and `nuclear_start` never sends an agent to the
  local Developer. Nuclear Chat's agent picker falls back to the first agent there, never a local one.
- Environments (spec 021, ADR-platform-0012): every `env("NAME")` / `env("NAME", "default")` of a platform project
  is listed in `.nuclear/contract.json` (`env`: name, default, required, client, uses); a name or default that is not
  a text literal is N0310; N0311 (a secret read by a client) and N0312 (a required variable without a value) are
  documented. `Manifest::env` gives a client build its values: the react dialect writes `src/nuclear_env.ts`, the
  flutter dialect `lib/nuclear_env.dart` (only the variables the code reads), and `env()` is their function. The
  templates' new filter `escape:"$"`; a file built alone knows the names of its dialect's project files.
- The values of `config.nuc` (`app(description, version)`, a package's name, version and path) are escaped for the
  file they go into: the templates' new filters `json` / `toml` and `html`, and the pubspec's YAML; a description
  can no longer add keys (an npm `postinstall`, a TOML dependency) or a `<script>` to the built site (spec 018 M6).
- Nesting deeper than 200 levels (expressions, blocks, types) is the error N0023, instead of a stack overflow that
  aborted `nuclear check` and the language server on one file (spec 018 M8).
- Any package of the target is used through Nuclear (ADR-lang-0008). A name called like its package is imported by name
  (`from tqdm import tqdm`, `import { nanoid } from 'nanoid'`; before, as the package itself); `index.json` has
  `defaults`, a package's default export (`import dayjs from 'dayjs'`), which `gen.js` now describes; `config.nuc`
  takes a name that is not an identifier (`"date-fns@^4.1.0"`); `[project.manifest.advice]`; `nuclear defs` reads the
  packages of the project it runs in; `gen.py --distribution` and `gen.js --package`; `defs.dart` skips the library of
  a plugin the app has not enabled (it failed every `flutter add` there). A member of a module (`np.max(list)` after
  `use numpy as np`) or of a library's function or object (`lodash.map(...)`) is the library's own: it was rewritten
  as the member of Nuclear's library with that name (`_max(np)`).
- First public version.
- `STATUS.md` holds only what is left to do (half done, untested, pending) and keeps no log: what a task did is written in the documentation of its area, and no file is made to hold history (`AGENTS.md` rule 6, `docs/context/workflow.md`); the start hook (`tools/context/check.sh session`) warns when the file is over 40 KB.
- `nuclear agent hook` checks a project with its own type definitions (`<project>/defs`), as `nuclear check` does: it reported every name of them as an error after each edit.
- The `try` template gets `catch_used` (the block names the caught value): the `python` dialect writes `except Exception:` when it does not, since a name nothing reads is an error of pyright's strict mode (`spec/python.md` §3.12).
- ADR-graph-0002: the planner of the Smart Graph runs an exact query only when its question is closer than the closest card; ADR-graph-0001: the graph's search is exact; ADR-installer-0002: a service that starts at login waits for the keyring.
- ADR-graph-0001: the Smart Graph is a library of typed, linked, versioned rows; the definition of done includes the knowledge base (`nuclear-graph knowledge build | check`, `ingest`) and the end-of-turn hook (`tools/context/check.sh stop`) runs the check.
- `[[generators]]` and `[gen]` in a platform's contract (`Dialect.generators`, `gen_values`); a facade alias named like its use case's field gets the field `<name>Instance` (ADR-codegen-0001).
- `nuclear_transpile::map::shape`: a declaration of a project as its source writes it (its file, its header's parameters, each method's parameters, return type and whether it awaits), which `nuclear gen usecase` reads; the `usecase` generator and whole-member merges in `spec/dialects.md` (ADR-codegen-0001).
- `docs/ai/mcp.md`: the MCP server's page (how to add it to each client, the order a model works in, every tool by group, what to do when one fails); the Builder page links to it.
- ADR-developer-0001: a strategy for each kind of request (a whole system, one screen, a rename, a failing test...), as rows of the Smart Graph that the analyst and the Builder follow; `docs/ai/loop.md` (the strategy of a request) and `docs/ai/mcp.md` (`graph_strategy`); the skill names it.
- ADR-installer-0002: the AI services come with the installer. Every release archive carries the code of the Smart Graph and the Nuclear Developer with its knowledge base (`ai/`, `tools/release/stage.sh`); the installers end with their set-up (`nuclear-builder setup`: a profile for the machine, the services at every login), bring a machine already set up to date without questions, and take `--no-ai` and `--profile <id>` (`-NoAi`, `-AiProfile` on Windows); `--uninstall` removes the services; `./install.sh --ai` is the same set-up over the working tree. `docs/ai/setup.md`; the release workflow clones the three AI repositories.
- `[project] package` in `nuclear.toml`: the package a project's files are emitted into (`build/<package>/...`; imports between the project's files are relative to it, `{{package}}` in a dialect's `project_import`); the `python` dialect uses it, so a Nuclear project is a Python package another tool can package (`spec/projects.md`, `spec/python.md`).
- ADR-graph-0002: questions with one right answer are answered from exact facts (SQLite, in the memory of the graph) by a query planner that asks no model; the Smart Graph is written in Nuclear (the `python` dialect), `tools/release/stage.sh` carries its `.nuc` sources and the set-up builds them; rule 12 of `AGENTS.md`: Nuclear and Synapsis first for every new development.
- ADR-platform-0003: any step, stage or run of the Builder runs again (`nuclear-builder retry <run> --step <id>`, `nuclear-builder restart <run>`), each step keeps the decisions it took and why, the run is drawn as a graph, and the acceptance criteria are held against what the run left (`docs/ai/loop.md`).
