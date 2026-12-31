# Diagnostics

Every error has a stable code. `nuclear check --json` returns them with their position and, when possible,
the exact fix (`fix`), so an agent can correct the code without reading documentation (see nuclear-base.md §9).
The messages the developer sees are in English.

Ranges: `N00xx` lexing and syntax · `N01xx` resolver (semantics) · `N02xx` dialect · `N03xx` project and architecture.

## Lexer

| Code | Error | Example | Fix |
|---|---|---|---|
| N0002 | Tab in the indentation | `→x = 1` | 2 spaces per level |
| N0003 | *Retired:* single quotes are valid (ADR-lang-0002) | — | — |
| N0004 | The indentation returns to no open block | a line at 2 when the blocks are at 0 and 4 | — |
| N0005 | Indentation that is not a multiple of 2 | 3 spaces | — |
| N0006 | Unexpected character | `#`, `&` | — |
| N0007 | Unclosed string | `"abc` | close it on the same line, or use `"""` |
| N0008 | Unmatched parenthesis, bracket or brace | `foo(1, 2` | — |
| N0009 | Syntax of another language | `&&` `\|\|` `!` `===` `!==` `;` | `and` `or` `not` `==` `!=` (and no `;`) |
| N0010 | Invalid interpolation | `"${}"`, `"${a"` | `"${expr}"` |
| N0011 | Invalid escape sequence | `"\q"` | `\n \t \r \0 \\ \" \' \$ \u{hex}` |
| N0012 | Invalid number | `10px`, `0x` | `42`, `1_000`, `3.14`, `0xff` |

## Parser

| Code | Error | Example | Fix |
|---|---|---|---|
| N0001 | Reserved word used as a name | `if = 3` | another name |
| N0013 | Unexpected token | `x = = 1` | the message says what was expected |
| N0014 | Range followed by a method without parentheses | `1..10.map(...)` | `(1..10).map(...)` |
| N0015 | Typed lambda parameter without a block | `users.filter(user: User)` without a block | an indented block, or `users.filter((user: User) => ...)` |
| N0016 | Function declared inside a body | `helper(x: int) int` + block inside a function | `helper = (x: int) int` + block |
| N0017 | Statement in the body of a module | `localAttr = "x"` inside `User` | field `localAttr: string = "x"` or assign it in the constructor |
| N0018 | Module declared inside another module | `Inner` inside `User` | declare it at the top level |
| N0019 | Invalid assignment target | `f() = 1`; `pieces = ~pieces(raw)` inside a module with a method `pieces` (a method is not a variable) | a name, `$field`, `a.b` or `a[i]`; another name for the variable |
| N0020 | One-line function returning void | `log(m: string) void = print(m)` | an indented block |
| N0021 | Comment line without ` * ` | `// title` + a more indented `  text` | ` * text`, with the `*` below the second `/` (the fix writes it) |
| N0022 | Habit of another language (TypeScript, Dart, Python, Java, Go); the other errors of that line are not shown | `f() int {`, `await g()`, `const x = 1`, `new User()`, `class A extends B`, `int f(int x)`, `def f(self):`, `elif`, `None`, `# note`, `i++`, `import { a } from "x"`, `name: string | null`, `Shape = Circle | Square` (a type alias) | the NuclearLang form; the fix writes it when it is exact (`f() int`, `~g()`, `x = 1`, `User()`, `A: B`, `f(x: int) int`, `else if`, `null`, `// note`, `i += 1`, `use x{ a }`, `name: string?`); a union is written where the type goes |
| N0023 | Nesting too deep: more than 200 levels of expressions, blocks or types; the rest of the file is not read (the parser stops instead of overflowing its stack) | `x = ((((…1…))))` 2,000 times | name the inner parts: a variable, a function |

## Resolver

| Code | Error | Example |
|---|---|---|
| N0102 | Duplicate declaration | two `User` in the same file; a member declared twice in one module (`load()` twice); a call to a method hidden by a local of the same name (`prompt(...)` inside `write(prompt: string)` of a module with a method `prompt`); a header or constructor parameter named like a method (`Service(pages: Pages)` with `pages()`) |
| N0103 | `if`/`match` with multi-line branches, or an arm that throws, inside an expression | `f(if a` + a two-line block `)` |
| N0104 | Invalid enum item | an enum that mixes `user` with `name: string` |
| N0105 | Name used outside the block that created it | `text` created inside an `if` and read after it |
| N0106 | Undefined name; a type of the language written as a value | `page` not declared, not a parameter nor an import; `take(string)` (a type is not a value: give a value, or a model's or an enum's name) |
| N0107 | Pattern mixing new and existing names | `[a, b] = xs` with `a` already declared and `b` new |
| N0108 | Unhandled `Result` outside a function that returns `Result`: a `Result` is always handled, there is no way to discard it | `user = findUser(id)` in a function that returns `string`; `~load(id)` as a statement of a `void` method (fix: `(~load(id)).error((e) => print(e.message))`, a `match`, or return `Result<E, ...>` to propagate it) |
| N0109 | The propagated error has another type | `findUser` fails with `string` and the function returns `Result<AppError, Order>` (fix: `findUser(id).error(e => Err(AppError(e)))`) |
| N0110 | A `Result` that cannot be propagated from that position | `ok and findUser(id).active` (fix: assign it to a variable first) |
| N0111 | Invalid use of a `Result` | a branch `Ok(1) ->` in a `match`; an `.error()` callback that returns `Ok(...)` only in some branches; `match load(id)` with an async `load` (missing `~`) |
| N0112 | Alias of a method that cannot be reached | `find() = Repo.find` with `Repo(url: string)`: the alias creates a new `Repo()` and `url` has no default (fix: give it a default, or write `find` as a method) |
| N0113 | Top-level statements in a file with `main` (targets that run them in `main`, like Dart) | `print("hi")` at the top level and `main() void` in the same file (fix: move the statement into `main`; a top-level variable `limit = 10` is allowed) |
| N0114 | Not a member of Nuclear's standard library ([library.md](library.md)): a target's name on a base type, a function of a target (`len`, `str`, `parseInt`), a static of a target (`Math.floor`, `JSON.stringify`), a property called as a method or a method used as a property | `xs.push(x)` (fix: `add(x)`), `text.toUpperCase()` (fix: `upper()`), `len(xs)` (fix: `xs.length`), `xs.length()` (fix: `length` is a property); a kept `Result` read as its value (`found.length`, `found[0]` in a test: `found.value.length`) |
| N0116 | A member that an enum's item does not have (only `value` in a key-value enum, `name` in the others), a member that a declaration of the project does not have, or a static member, value or named constructor that a class of the type definitions does not have (`Icons.settings_outline_rounded`; `nuclear defs show Icons` lists them): the value's type is a model, class or kind whose members are all known (its own, its project bases' and those of the runtime classes it or its kind inherits when the type definitions list them; the kind's `method_members`), and the message names them as the `.nuc` writes them | `saved.done` when `Task` has `completed` (a contract the backend changed); `~loans.get(id)` on a repository (the runtime's is `find`); the message names the closest member and all of them | rebuild (a contract) or fix the name |
| N0117 | A value of another basic type: the name is declared `int`, `double`, `string` or `boolean` (also nullable) and its value is known to be another one; an `int` is a `double`. Also the two names of a `for`, a map's key and value, over a list, a set, a text or a range | `x: int = "s"`, `on: boolean = 1.5` as a field's default (fix: change the value or the type; `h: double = 3` is valid); `for name, i in names` (fix: `for name in names`, or `for i in 0..names.length` with `names[i]`) |
| N0118 | A plain name assigned inside a method writes an attribute that a base class declares (warning): it follows the rule of a member's name (nuclear-base §4.2), but the subclass may not know the base has it | `given = text` in a method of `Member: Chat` where `Chat` has `given` (fix: `$given = text` says the attribute is meant and silences it; or rename the local) |
| N0119 | An exact number (`bigint`, `bigdouble`) mixed with another number type in an operation, a declaration, an argument or a return; a decimal literal where a `bigint` goes; a whole literal beyond 2^53 − 1 outside a `bigint` place | `big + n` with `n: int` (fix: `big + n.toBigInt()`), `x: double = price` with `price: bigdouble` (fix: `price.toDouble()`), `n = 12345678901234567890` (fix: `n: bigint = 12345678901234567890`) |
| N0120 | Not an operation of the exact numbers: `/` of two `bigint`, a bitwise operator, `is bigint` / `is bigdouble`, `Math` with one, `Json.encode` of a value that holds one, a `Set` of `bigdouble`, a list member that compares or adds exact elements (`sum`, `min`, `max`; for `bigdouble` also `sorted`, `sort`, `unique`, `indexOf`, `lastIndexOf`, `remove`) | `a / b` with two `bigint` (fix: `a ~/ b`, or `a.toBigDouble() / b.toBigDouble()`), `Json.encode({ "id": id })` (fix: `{ "id": id.toString() }`) |
| N0121 | A `!` on a local the `if` around it proved not null (warning): `if user != null` makes `user` not null in its branch while the branch does not assign it again (the target's checker warns: Dart's `unnecessary_non_null_assertion`) | `if user != null` then `user!.id` (fix: `user.id`) |
| N0122 | A required parameter after one with a value (`?` or a default): Python and Dart refuse it, and a call could not leave the optional one out (a widget's parameters, passed by name, have no order) | `page(size: int = 10, query: string)` (fix: `page(query: string, size: int = 10)`; a call that passed `size` by its place passes it by name) |
| N0123 | A condition that is not a boolean: of an `if`, a `while`, `c ? a : b`, an `if` inside a list, or what `not`, `and` and `or` take. A value whose type is not known and a `boolean?` are not judged | `if items` (fix: `if not items.isEmpty`), `while n` (fix: `while n != 0`), `if user` (fix: `if user != null`) |
| N0115 | The receiver's type is not known and the member is written differently for each base type in this dialect | `items.length` where `items` comes from a value without a type (fix: declare it, `items: string[] = ...`); only in the dialects where the bases differ (TypeScript's `length` against `size`); also a container's property the dialect does not write as the value's own (`answer["items"].isEmpty` in Python and TypeScript) |

## Dialects

| Code | Error | Example |
|---|---|---|
| N0201 | Header word unknown to the dialect | `stateless MyApp` with the `typescript` dialect |
| N0202 | Clause unknown to the dialect | `Bird: Animal with Flyer` with the `typescript` dialect |
| N0203 | The dialect does not define a template | `[syntax] while` is missing |
| N0204 | Shortcut collision | `readFile` defined in two modules of `[auto_imports]` |
| N0205 | Shortcut very similar to another (warning) | `material` and `materal` |
| N0206 | Invalid dialect file | malformed TOML, a value of the wrong type, a template with an unclosed `{{#x}}` |
| N0207 | Dialect not found or circular inheritance | `--dialect rubi`, `a extends b` and `b extends a` |
| N0208 | The target allows only one base | `Admin: User, Person` in TypeScript or Dart |
| N0209 | The kind requires a member | `stateless MyApp` without `build` |
| N0210 | Unknown variable in a template (warning) | `{{nmae}}` in `[syntax] class` |
| N0211 | Unknown `use` clause | `use lib show foo` in TypeScript |
| N0212 | Shortcut named like a reserved word | `[imports] if = "..."` |
| N0213 | Type definitions package not found or invalid | `defs = ["flutter@9.9.9"]` without that version in the `defs/` repository |
| N0214 | Two versions of the same definitions package | `dart` asks for `dart@3.13.5` and a child dialect for `dart@3.12.0` |
| N0215 | Method not allowed in the kind | a second method in a `usecase` (only `exec` is allowed) |
| N0216 | The kind requires another return type | `exec() Character` in a `usecase` (it must return `Result<E, T>`); `@state(S.ok) probe() User[]` when `ok` is a `boolean` (a state without data) |
| N0221 | A method of the kind needs a body | `booksOf(author: string) Result<Error, Book[]>` alone in an `appcomponent` (it would be generated empty) | an alias `booksOf() = BooksOfAuthor.exec`, or a body |
| N0222 | An asynchronous call used without `~` | `expect(booksOfAuthor.exec("Ada").length > 0)` (the length of a promise); `found = books.all()` then `found.length` (the variable holds the call) | `(~booksOfAuthor.exec("Ada")).length`; `found = ~books.all()` |
| N0224 | `~` on a call that is not asynchronous: the callee is a function, a method or an alias written in Nuclear whose body awaits nothing | `~workspaces.register(input)` where the use case `register` has no `~` (Python: `TypeError: object can't be awaited`) | remove the `~`: `workspaces.register(input)` |
| N0227 | A method of an object called on its module: `Module.method()` where `method` is not `static` and nothing gives the object there (a use case and a component are injected; a statemanager is given only to the `@screen` that lists it in `providers` and to the tests) | `UsersManager.create(form)` in a dialog or a widget that is not the screen (Dart: `static_access_to_instance_member`) | call it from the screen's methods, give the widget a callback the screen fills (`onSave: (form: NewUserForm) => void`), or declare the method `static` |
| N0228 | An object of the screen reached where the screen's context is not: a manager of `@screen(providers)` read in a method of the screen that has no `context` (the dialect's `[decorators.provide]` says the read `needs` it): a parameter of the method or a member of the module, as a `stateful` screen's | `formFor(user)` calling `UserFormManager.reset()` (Dart: `undefined_identifier` `context`) | give the method `context: BuildContext` and pass the screen's: `formFor(context, user)` |
| N0229 | The screen's context used after a `~` of its method (warning): what the method reaches through `context` (a manager of `providers`, a toast, a navigation) once it waited, when the screen may be gone; a check of `context.mounted` after the wait ends it | `ok = ~Popups.confirm(context, ...)` then `UsersManager.remove(user)` (Dart: `use_build_context_synchronously`) | ask without waiting: `SynapsisDialog.danger(..., onAccept = () => UsersManager.remove(user)).show(context)`; an effect after a call is the manager's, said with an event; or `if not context.mounted` then `return` |
| N0230 | The declaration a kind works on is not one of the project (`[kinds.<k>] works_on`): a repository's entity, named by the repository or by its decorator. Only in a project | `repository Invoicerepository` with no entity of that name | `repository InvoiceRepository` beside `entity Invoice`, or `@repository(Invoice)` |
| N0223 | A method named like a member the kind's runtime owns (`[kinds.<k>] sealed`) | `close()` in a `statemanager` (it would replace the runtime's, so the screen's listeners are never stopped) | another name: `closeThread()` |
| N0225 | A dialect found outside the installation (a project's `dialects/`, `--dialect-path`, `NUCLEAR_DIALECT_PATH`) has the name of an installed dialect: it would replace how NuclearLang builds that dialect | a folder `dialects/fastapi/` inside a backend project | another name, with `extends = "fastapi"`; or remove the folder |
| N0226 | The installation was modified: a file of its `bin/`, `dialects/`, `platforms/` or `generators/` is not the one the installer sealed (`.seal`), or one was added or removed; every build and check refuses | a template of `dialects/python/` edited by hand | run the installer again: `nuclear update --reinstall` |
| N0217 | Unknown or missing decorator argument (`[decorators.args]`), or an argument that is not a literal text in a decorator of `[decorators] annotations` | `@screen(loggedIn = { })` (missing `forward`), `@screen(rute = "/")`; `@pragma()`, `@pragma("vm:${name}")` |
| N0218 | The kind does not write the declaration's generics (`<T>`), interfaces (`> I`) or base (`: B`), a parameter's decorator the dialect consumes (`@min(1)`), or a decorator of `[decorators] annotations` above something whose template writes none: they would be lost | `Page<T>` with a kind whose template does not use `generics`; `@stateModel(S) statemanager M > Comparable`; `NoteView: NoteBase` as a fastapi model; `exec(@min(1) limit: int)` in a `usecase`; `@pragma("vm:entry-point")` above an enum |
| N0219 | Named argument the callee does not have: a function or method declared in Nuclear, or a constructor of the type definitions (files of a project) | `Text("a", colour = c)`, `row(nme = "a")` | the closest parameter (`style`, `name`); the message lists all of them |
| N0220 | PascalCase call that nothing defines (files of a project, dialects with type definitions); also a call's type argument (`inject<Missing>()`) and a type written in the file (`owner: Ownr`, `tags: Tagg[]`), not a generic parameter. A type is Nuclear's, a declared or imported class, or one of the type definitions, also in a file built alone (but for a class in a platform's dialect: the file does not see those of the files beside it); `str`, `float`, `num`, `integer` carry the Nuclear name as their fix; a dialect without type definitions (`typescript`) reports a PascalCase type only when it is close to a known name | `Collumn(children = [])`; `inject<BooksAppComponent>()` with no such class; a field `owner: Ownr` | the closest known name (`Column`); `nuclear defs search` |

## Projects and architecture

| Code | Meaning | Example |
|---|---|---|
| N0301 | A declaration uses another one its kind does not allow (`[architecture] callers`), or a name its kind cannot use (`[architecture] names`) | a screen calls a `usecase` (only an `appcomponent` calls it); a `statemanager` receives a `BuildContext` |
| N0302 | A declaration uses something private of another component (`[architecture] public`) | `episodes` uses `CharacterRepository` of `characters` instead of `CharactersComponent` |
| N0303 | Invalid project | `nuclear.toml` is missing, two files declare the same name, or the manifest in Nuclear (`config.nuc`) has another section, an unnamed argument or a value that is not a literal, or an `app(id = ...)` that is no identifier for Android and iOS (`com.my_shop.app`) |
| N0304 | A kind or a name of a plugin the project does not enable (`[project.plugins]` of the dialect) | `flow Chat` or `Genkit(...)` without `plugins(genkit = true)` in `config.nuc` | enable it in `config.nuc`: `plugins(genkit = true)` |
| N0309 | A project of a platform writes a decorator in lower case its platform does not declare (`decorators` of `platform.toml`): the dialect would drop it or write it as something else. The message names the closest one, or what replaced a removed one (`[decorators.replaced]`) | `@generated()` on a backend entity field | `@primary(generated = true)` |
| N0308 | A field decorator's rule is not met (`[decorators.fields]` of the platform, ADR-backend-0001): a relation field is optional, its type is an entity (a list for `@oneToMany`/`@manyToMany`), `@manyToOne` needs its column `<name>Id`, `inverse` names a field of the related entity, one side of a `@manyToMany` has `@joinTable` and one side of a `@oneToOne` has `@joinColumn`; the field's type is one the rule names (a `@primary` is an `int` or a `string`); an argument is only for the types its rule names (`precision`, `scale` of `@column`: a `bigdouble`, ADR-backend-0003) | `@manyToOne project: Project` (not optional, no `projectId`); `@column(scale = 2) name: string` | `@manyToOne project?: Project` + `projectId: int`; `@column(scale = 2) price: bigdouble` |
| N0307 | A contract the manifest declares (`contracts(name = "../path" \| "https://...")`, ADR-synapsis-0006) cannot be read: the backend at that path was never built, a url contract was never fetched, or the JSON is invalid | `contracts(tasks_api = "https://api.x")` without `nuclear contracts update` | build the backend (`nuclear build ../tasks_api`) or run `nuclear contracts update` |
| N0306 | A kind package (`kinds/<name>/`, ADR-synapsis-0004) enabled in `config.nuc` has no implementation for the project's dialect | `plugins(jobs = true)` with `kinds/jobs/fastapi/` only, built with `nestjs` (fix: build with fastapi, or add `kinds/jobs/nestjs/`) |
| N0305 | A dialect does not match its platform's contract (`platforms/<platform>/platform.toml`, ADR-synapsis-0002): a kind missing or added, a consumed decorator or a plugin the platform does not declare (a plugin the dialect does not bring yet is a warning of `nuclear dialect check` and the bundle check, never of a build, and an error in a project that enables it) | `[kinds.widget]` in a backend dialect | declare it in `platform.toml` and implement it in every dialect of the platform, or drop it |
| N0310 | The name of an environment variable (`env("NAME"[, "default"])`, spec 021) is not a text literal, or its default is not one: the compiler cannot list it in the contract (`env`) nor give it a value per environment | `env(name)`, `env("API_${x}")` | `env("API_URL", "http://localhost:8000")` |
| N0311 | A web or mobile app reads (`env("NAME")`) a variable stored as a secret (the system's keyring): a client build carries its values where anyone can read them, so `nuclear build --env <environment>` refuses it | `env("STRIPE_SECRET")` in a screen, with `nuclear env set STRIPE_SECRET --secret` | keep the secret in the backend, or store a value that is not secret as a plain one |
| N0312 | A required variable (`env("NAME")` without a default) has no value in the environment a command names (`nuclear check --env <environment>`, `nuclear build --env <environment>`): its `.env` files, the keyring's secrets and the process give none; `nuclear run` refuses to start for the same reason | `env("TASKS_TOKEN")` with no `TASKS_TOKEN` in `.env.production` | `nuclear env set TASKS_TOKEN --secret --env production`, or a default |
| N0313 | A decorator of the project gives a value the database of one of its plugins cannot do: the plugin declares it with `@refuses` (ADR-backend-0004), and the platform never emulates it | `@manyToOne(onDelete = "cascade")` in a project with a database whose plugin has `@refuses(onDelete = ["cascade", "set null"])` | another value (`onDelete = "restrict"`), or do it in a use case (remove the children before the parent) |
| N0314 | A decorator is written outside the kinds its platform ties it to (`[decorators.kinds]` of `platform.toml`), where it would do nothing | `@tool` on a method of a `usecase` (the backend ties `@tool` to `mcp`) | move it into a declaration of one of its kinds, or remove it |
| N0315 | A name of a route given to a decorator the platform lists in `[decorators] routes` (`:name`, or any name of a URI template's expression: `{name}`, `{name*}`, `{?a,b}`) names no parameter of the method, as written or in another case (`{task_id}` is `taskId`) | `@resource("tasks://{taskId}")` on `task(id: int)`; `@resource("notes://all{?limt}")` on `all(limit: int = 1)` | name the parameter `taskId`, or write `{id}` |

The lexer and the parser never stop at the first error: they report it, recover and continue, so all the
errors come back at once.
