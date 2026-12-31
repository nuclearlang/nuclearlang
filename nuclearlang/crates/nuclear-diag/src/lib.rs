//! NuclearLang diagnostics.
//!
//! Every error has a stable code (`N0009`), a position and, when possible, the exact fix.
//! They are rendered as text for people or as JSON for agents (nuclearlang/docs/07-reference/nuclear-base.md, section 9).
//! The list of codes is documented in nuclearlang/docs/07-reference/diagnostics.md (a test checks they match).

use serde_json::json;
use std::fmt::Write;

/// Byte range `[start, end)` in the source file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Span { start, end }
    }
}

/// Stable error code. `explanation` is the context given to agents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Code {
    pub id: &'static str,
    pub title: &'static str,
    pub explanation: &'static str,
}

pub mod codes {
    use super::Code;

    pub const TAB_INDENT: Code = Code {
        id: "N0002",
        title: "tab in indentation",
        explanation: "NuclearLang indents with exactly 2 spaces; tabs are not allowed.",
    };
    pub const BAD_DEDENT: Code = Code {
        id: "N0004",
        title: "indentation does not match any block",
        explanation: "When a block ends, the line must return to the indentation of an enclosing block.",
    };
    pub const ODD_INDENT: Code = Code {
        id: "N0005",
        title: "indentation is not a multiple of 2",
        explanation: "Each indentation level is exactly 2 spaces.",
    };
    pub const UNEXPECTED_CHAR: Code = Code {
        id: "N0006",
        title: "unexpected character",
        explanation: "This character is not part of NuclearLang syntax.",
    };
    pub const UNTERMINATED_STRING: Code = Code {
        id: "N0007",
        title: "unterminated string",
        explanation: "A \"...\" or '...' string must close on the same line; use \"\"\"...\"\"\" or '''...''' for multi-line text.",
    };
    pub const BRACKET: Code = Code {
        id: "N0008",
        title: "unmatched bracket",
        explanation: "Every ( [ { must be closed by its matching ) ] }.",
    };
    pub const FOREIGN_SYNTAX: Code = Code {
        id: "N0009",
        title: "syntax from another language",
        explanation: "NuclearLang uses `and`, `or`, `not`, `==`, `!=` and has no `;`.",
    };
    pub const BAD_INTERPOLATION: Code = Code {
        id: "N0010",
        title: "invalid interpolation",
        explanation: "Interpolation is written \"${expr}\" with a non-empty expression and a closing }.",
    };
    pub const BAD_ESCAPE: Code = Code {
        id: "N0011",
        title: "invalid escape sequence",
        explanation: "Valid escapes: \\n \\t \\r \\0 \\\\ \\\" \\' \\$ \\u{hex}.",
    };
    pub const BAD_NUMBER: Code = Code {
        id: "N0012",
        title: "invalid number",
        explanation: "Numbers are 42, 1_000, 3.14 or 0xff, with no letters after them.",
    };

    pub const RESERVED_NAME: Code = Code {
        id: "N0001",
        title: "reserved word used as a name",
        explanation: "Reserved words of the base language (if, for, use, match...) cannot be names.",
    };
    pub const UNEXPECTED_TOKEN: Code = Code {
        id: "N0013",
        title: "unexpected token",
        explanation: "The parser expected a different token here; see the message for what was expected.",
    };
    pub const RANGE_NEEDS_PARENS: Code = Code {
        id: "N0014",
        title: "range followed by a method needs parentheses",
        explanation: "Write (1..10).map(...) instead of 1..10.map(...).",
    };
    pub const LAMBDA_NEEDS_BLOCK: Code = Code {
        id: "N0015",
        title: "typed lambda parameter without a block",
        explanation: "list.map(x: T) declares lambda parameters, so the call must be followed by an indented block. For a one-line lambda write list.map((x: T) => expr).",
    };
    pub const NESTED_FUNCTION: Code = Code {
        id: "N0016",
        title: "function declared inside a body",
        explanation: "Functions cannot be declared inside another function. Assign an anonymous function: name = (params) Type, followed by its block.",
    };
    pub const STATEMENT_IN_MODULE: Code = Code {
        id: "N0017",
        title: "statement in a module body",
        explanation: "A module body holds fields (name: Type = value), methods and the constructor. Code that runs on construction goes in the constructor block: (params) followed by an indented block.",
    };
    pub const NESTED_MODULE: Code = Code {
        id: "N0018",
        title: "module declared inside a module",
        explanation: "Modules are declared at the top level of a file.",
    };
    pub const BAD_ASSIGN_TARGET: Code = Code {
        id: "N0019",
        title: "invalid assignment target",
        explanation: "Only names, $fields, members (a.b) and indexes (a[i]) can be assigned.",
    };
    pub const VOID_ONE_LINER: Code = Code {
        id: "N0020",
        title: "one-line function returning void",
        explanation: "A function that returns void must be written with an indented block.",
    };
    pub const COMMENT_LINE: Code = Code {
        id: "N0021",
        title: "comment line without ` * `",
        explanation: "Each line that continues a `//` comment starts with ` * `: the `*` goes right under the second `/` of the `//`.",
    };
    pub const FOREIGN_HABIT: Code = Code {
        id: "N0022",
        title: "habit of another language",
        explanation: "A form of TypeScript, Dart, Python or Java (`{ }` blocks, `await`, `const x =`, `new`, `class`, `def`, `elif`, `None`, `#` comments, the return type first). The message gives the NuclearLang form and, when it is exact, a fix.",
    };
    pub const TOO_DEEP: Code = Code {
        id: "N0023",
        title: "nesting too deep",
        explanation: "Expressions, blocks or types are nested more than 200 levels: the rest of the file is not read. Name the inner parts (a variable, a function) so each line stays shallow.",
    };
    pub const DUPLICATE_DECL: Code = Code {
        id: "N0102",
        title: "duplicate declaration",
        explanation: "Two declarations in the same file produce the same name.",
    };
    pub const BRANCHING_VALUE: Code = Code {
        id: "N0103",
        title: "if/match inside an expression needs one expression per branch",
        explanation: "Branches of several lines are allowed when the if/match is the value of an assignment or of a return; inside a larger expression every branch must be a single expression.",
    };
    pub const ENUM_SYNTAX: Code = Code {
        id: "N0104",
        title: "invalid enum item",
        explanation: "An enum block only holds items written as name or name(value).",
    };
    pub const OUT_OF_SCOPE: Code = Code {
        id: "N0105",
        title: "name used outside the block that created it",
        explanation: "A variable created inside a block (if, for, while, match, try) exists only in that block. To take a value out of an if or match, use it as a value: x = if cond ...",
    };
    pub const UNDEFINED_NAME: Code = Code {
        id: "N0106",
        title: "undefined name",
        explanation: "The name is not a variable, parameter, member, declaration or import of this file.",
    };
    pub const MIXED_PATTERN: Code = Code {
        id: "N0107",
        title: "destructuring pattern mixes new and existing names",
        explanation: "A pattern either declares new variables or assigns existing ones: [a, b] = xs with a and b both new, or both already declared.",
    };
    pub const UNHANDLED_RESULT: Code = Code {
        id: "N0108",
        title: "result that can fail is not handled",
        explanation: "A Result is always handled: there is no way to discard it. A call that returns Result<E, T> propagates its error automatically inside a function that also returns a Result. Elsewhere, handle its error: f(x).error((e) => ...) as a statement ((~f(x)).error((e) => ...) when f is async), a match (Ok(x) -> ... / Err(e) -> ...), or declare the function's return type as Result<E, T> to propagate it.",
    };
    pub const RESULT_ERROR_TYPE: Code = Code {
        id: "N0109",
        title: "propagated error has another type",
        explanation: "An error propagates only to a function whose Result has the same error type. Convert it first: call(x).error(e => Err(MyError(e))).",
    };
    pub const RESULT_NOT_HOISTABLE: Code = Code {
        id: "N0110",
        title: "result cannot propagate from this position",
        explanation: "A Result is unwrapped before its statement runs. Inside a branch that may not run (the right side of and, or, ??, a ternary, an else if or while condition, an if in a list) assign it to a variable first.",
    };
    pub const RESULT_PATTERN: Code = Code {
        id: "N0111",
        title: "invalid use of a Result",
        explanation: "A match on a Result has arms Ok(name) ->, Err(name) -> and _ ->, one pattern per arm. A callback of .ok()/.error() returns Ok(...)/Err(...) in every branch (it transforms) or in none (it only observes). An async function gives its Result with ~: match ~load(id).",
    };
    pub const ALIAS_TARGET: Code = Code {
        id: "N0112",
        title: "alias of a method that cannot be reached",
        explanation: "name() = Module.method makes name the same function as method. A method that is not static is called on a new Module(), so every constructor parameter of Module needs a default.",
    };
    pub const STATEMENTS_AND_MAIN: Code = Code {
        id: "N0113",
        title: "top-level statements in a file with main",
        explanation: "In a target where top-level statements run inside main (Dart), a file cannot have both: move the statements into main(). Top-level variables (`limit = 10`) are allowed.",
    };
    pub const LIBRARY_NAME: Code = Code {
        id: "N0114",
        title: "not a member of Nuclear's standard library",
        explanation: "The members of string, lists, maps, sets, numbers, Bytes, DateTime, Duration, Regex and Match are Nuclear's own (`nuclear help library`), the same in every dialect: a target's name (push, len, toUpperCase, contains) is replaced by the Nuclear one given in the message.",
    };
    pub const RECEIVER_TYPE: Code = Code {
        id: "N0115",
        title: "the receiver's type is not known",
        explanation: "A member of the standard library is written differently for each base type in this dialect, and the type of the value before the dot is not known: declare it (`items: string[] = ...`, a typed parameter) or build the value from a literal or a typed call.",
    };
    pub const CONTRACT: Code = Code {
        id: "N0307",
        title: "contract not available",
        explanation: "The manifest declares a contract (contracts(name = \"../path\" | \"https://...\")) that cannot be read: build the backend project at that path first, or fetch a url contract with `nuclear contracts update` (it keeps a copy in contracts/<name>/contract.json).",
    };
    pub const FIELD_RULE: Code = Code {
        id: "N0308",
        title: "a field decorator's rule is not met",
        explanation: "A decorator of a field has rules of its platform ([decorators.fields] of platform.toml): the field is optional, its type is a list or not, its type is a declaration with a decorator (an @entity), a sibling field exists (`projectId` for `@manyToOne project`), an argument names a field of the field's type (`inverse`). The message says which rule and the fix.",
    };
    pub const PLATFORM_DECORATOR: Code = Code {
        id: "N0309",
        title: "not a decorator of the platform",
        explanation: "A project of a platform (backend, mobile, web) writes only the decorators its platform declares (`decorators` of platform.toml): one that is not there would be dropped or written as something else by the dialect. The message names the closest one, or what replaced a removed decorator (`@generated` → `@primary(generated = true)`, ADR-backend-0001). Decorators in PascalCase (a converter, a target's own decorator) are not checked.",
    };
    pub const UNKNOWN_MEMBER: Code = Code {
        id: "N0116",
        title: "unknown member of a declaration of the project or of a class of the type definitions",
        explanation: "The value's type is a declaration of this project whose members are all known (its fields, methods and constructor parameters, its project bases, and the runtime classes it or its kind inherits when the type definitions list their members), and it has no member with that name. A model generated from a contract changes when the backend changes: rebuild and read the generated file. Written on a class of the type definitions (`Icons.settings_outline_rounded`), the class has no static member, value or named constructor of that name: `nuclear defs show <Class>` lists them.",
    };
    pub const WRONG_TYPE: Code = Code {
        id: "N0117",
        title: "a value of another type",
        explanation: "The value given to a name declared with a basic type (`int`, `double`, `string`, `boolean`) is known to be another basic type: `x: int = \"s\"`. An `int` is a `double` (`h: double = 3`); every other pair is an error, because each target would keep or reject the value differently. Change the value, or the type. Also `for a, b in` over a list, a set, a text or a range: its two names are a map's key and value (`for a in xs`, or `for i in 0..xs.length`).",
    };
    pub const BIG_MIX: Code = Code {
        id: "N0119",
        title: "an exact number mixed with another number type",
        explanation: "A `bigint` or a `bigdouble` (the exact numbers) meets a number of another type in an operation, a declaration, an argument or a return: `big + n` with `n: int`, `x: bigint = n`, `total: double = price` with `price: bigdouble`. Nothing converts silently, because a conversion can lose digits: write it (`n.toBigInt()`, `price.toDouble()`). A literal takes the exact type of its place (`big + 1`, `x: bigdouble = 0.1`), except a decimal literal where a `bigint` goes. A whole literal beyond 2^53 − 1 outside an exact place is the same error: an `int` does not hold it exactly in every target; declare it `bigint`.",
    };
    pub const BIG_UNSUPPORTED: Code = Code {
        id: "N0120",
        title: "not an operation of the exact numbers",
        explanation: "The exact numbers (`bigint`, `bigdouble`) have their own rules: `/` of two `bigint` has no exact result (write `~/` for the whole quotient, or convert to `bigdouble`); the bitwise operators, `x is bigint` / `x is bigdouble`, `Math` functions, `Json.encode` of a value that holds one, a `Set` of `bigdouble` and the list members that compare or add the elements (`sum`, `min`, `max`, and for `bigdouble` also `sorted`, `sort`, `unique`, `indexOf`, `lastIndexOf`, `remove`) are not theirs. In JSON an exact number travels as the text of `toString()`, read back with `toBigInt()` / `toBigDouble()`.",
    };
    pub const INHERITED_ASSIGN: Code = Code {
        id: "N0118",
        title: "a plain name writes an inherited attribute (warning)",
        explanation: "Inside a method, a name assigned that is a member of the module is that member, also when a base class declares it: `given = x` in a method of `Member: Chat` writes Chat's `given`. The subclass may not know the base has it. Write `$given = x` to say the attribute is meant (it silences the warning), or rename the local.",
    };
    pub const NEEDLESS_NON_NULL: Code = Code {
        id: "N0121",
        title: "a `!` on a value already known not to be null (warning)",
        explanation: "Inside `if user != null`, `user` is not null: `user!.id` asserts what is already known, and the target's checker warns about it (Dart's analyzer). Write `user.id`. It holds while the branch does not assign the name again; inside a lambda the check does not reach.",
    };
    pub const REQUIRED_AFTER_OPTIONAL: Code = Code {
        id: "N0122",
        title: "a required parameter after one with a value",
        explanation: "The parameters with a value (`name?: Type`, `name: Type = value`) go after the required ones: Python and Dart refuse `page(size: int = 10, query: string)`, and a call could not leave `size` out. Write `page(query: string, size: int = 10)`; a call that passed `size` by its place (`page(20, \"ana\")`) passes it by name (`page(\"ana\", size = 20)`). The parameters are not moved for you: a call in another file that passes them by their place would change its meaning without a word.",
    };
    pub const NOT_A_BOOLEAN: Code = Code {
        id: "N0123",
        title: "a condition that is not a boolean",
        explanation: "The condition of an `if`, a `while` or `c ? a : b`, and what `not`, `and` and `or` take, is a boolean: nothing else is true or false by itself. An empty list is true in one target, false in another and refused by a third. Say what is asked: `not items.isEmpty`, `not text.isEmpty`, `n != 0`, `user != null`. For a value or another one, `name ?? \"nobody\"`.",
    };
    pub const CONTEXT_AFTER_AWAIT: Code = Code {
        id: "N0229",
        title: "the screen's context used after a `~` (warning)",
        explanation: "A method of a screen that waits (`ok = ~Popups.confirm(context, ...)`) may go on after the screen is gone, and what it reaches through the screen's `context` then (a manager of its `providers`, a toast, a navigation) fails; the target's checker warns about it (Flutter's use_build_context_synchronously). Do not wait in the screen: a confirmation calls on its answer (`SynapsisDialog.danger(..., onAccept = () => UsersManager.remove(user)).show(context)`), and an effect after a call is the manager's, said with an event (`Events.publish`, `EventListener`). Where waiting is needed, check the screen first: `if not context.mounted` then `return`.",
    };
    pub const INSTANCE_ON_MODULE: Code = Code {
        id: "N0227",
        title: "a method of an object called on its module",
        explanation: "`Module.method()` written on the module itself is a call of a `static` method: any other method needs an object, and the target would refuse the call (Dart, TypeScript) or fail when it runs (Python). Call it on a value of the module, declare the method `static`, or reach the object the platform gives: a use case or a component is injected, and a statemanager is given only to the @screen that lists it in `providers` (and to the tests), never to another widget or a dialog: call it from the screen's methods, or give the widget a callback the screen fills.",
    };
    pub const PROVIDED_WITHOUT_CONTEXT: Code = Code {
        id: "N0228",
        title: "an object of the screen reached where the screen's context is not",
        explanation: "A statemanager or a form manager listed in the @screen's `providers` is read through the screen's `context` (Flutter's `context.read`). `build` has it; any other method of the screen that reaches a manager takes it as a parameter, `formFor(context: BuildContext, user: User?)`, and the screen passes its own: `formFor(context, user)`.",
    };
    pub const NOT_ASYNC: Code = Code {
        id: "N0224",
        title: "`~` on a call that is not asynchronous",
        explanation: "The callee is written in Nuclear and is not asynchronous (nothing in it waits with `~`), so the target cannot wait for its value: Python raises `TypeError: object can't be awaited`. Remove the `~`; if the callee should wait, give its body a `~` call (or `~` before its name).",
    };
    pub const ENV_NAME: Code = Code {
        id: "N0310",
        title: "the name of an environment variable is not a literal",
        explanation: "`env(\"NAME\")` and `env(\"NAME\", \"default\")` declare a variable of the project (spec 021): the compiler lists it in the contract and the tools give it its value per environment, so the name is a text written as it is, without interpolation, and the default too. Write the name in quotes: `env(\"API_URL\", \"http://localhost:8000\")`.",
    };
    pub const ENV_SECRET_CLIENT: Code = Code {
        id: "N0311",
        title: "a secret read by a client",
        explanation: "A web or mobile app carries the values its code reads inside the build, where anyone who has the app can read them, so a variable stored as a secret (`nuclear env set NAME --secret`, the system's keyring) cannot be read by `env()` in it. Keep the secret in the backend and call the backend, or store the value as a plain one when it is not secret (`nuclear env set NAME value --env <environment>`).",
    };
    pub const ENV_MISSING: Code = Code {
        id: "N0312",
        title: "a required variable without a value in the environment",
        explanation: "`env(\"NAME\")` without a default is a required variable of the project (spec 021): `nuclear check --env <environment>` and `nuclear build --env <environment>` report each one the environment does not give a value (its .env files, the keyring's secrets, the process), and `nuclear run` does not start without them. Give it one: `nuclear env set NAME <value> --env <environment>` (`--secret` for a secret), or a default: `env(\"NAME\", \"default\")`.",
    };
    pub const REFUSED_BY_PLUGIN: Code = Code {
        id: "N0313",
        title: "a value the project's database cannot do",
        explanation: "A plugin of the project (a database, ADR-backend-0004) declares with @refuses what its database cannot do: `@refuses(onDelete = [\"cascade\", \"set null\"])`. A decorator of the project that gives one of those values (`@manyToOne(onDelete = \"cascade\")`) is refused at compile time instead of failing in the database, and the platform never emulates it. Give another value the plugin accepts (`onDelete = \"restrict\"`), or do it in a use case (remove the children before the parent).",
    };
    pub const DECORATOR_KIND: Code = Code {
        id: "N0314",
        title: "a decorator written outside the kinds it belongs to",
        explanation: "A platform's contract ties some decorators to the kinds where they mean something (`[decorators.kinds]` of its platform.toml: `tool = [\"mcp\"]`). Written on a declaration, a method, a field or a parameter of another kind, it would do nothing, so it is refused. Move it into a declaration of one of its kinds, or remove it.",
    };
    pub const ROUTE_PARAM: Code = Code {
        id: "N0315",
        title: "a parameter of a route that the method does not have",
        explanation: "A decorator whose first argument is a route (`[decorators] routes` of the platform: `@resource(\"tasks://{taskId}\")`) passes each `{name}` of it to the method's parameter of that name. The name is matched as written or in another case (`{task_id}` is the parameter `taskId`), so the target's naming never needs to be repeated. Give the method the parameter, or correct the name in the route.",
    };
    pub const KIND_PACKAGE: Code = Code {
        id: "N0306",
        title: "kind package without an implementation for the dialect",
        explanation: "A package of extension kinds (kinds/<name>/, ADR-synapsis-0004) implements some dialects of its platform; enabling it in config.nuc ties the project to those dialects. Build with one of them, or add a folder for this dialect to the package.",
    };
    pub const UNKNOWN_HEADER_WORD: Code = Code {
        id: "N0201",
        title: "unknown header word for the dialect",
        explanation: "Words before a declaration's name must be kinds or modifiers defined by the active dialect (dialect files: [kinds.*], [modifiers.*]).",
    };
    pub const UNKNOWN_CLAUSE: Code = Code {
        id: "N0202",
        title: "unknown clause for the dialect",
        explanation: "Words after a declaration's name (on String, with Flyer) must be clauses defined by the active dialect ([clauses.*]).",
    };
    pub const MISSING_TEMPLATE: Code = Code {
        id: "N0203",
        title: "the dialect does not define a template",
        explanation: "The active dialect (or the dialect it extends) has no [syntax] template for this construct.",
    };
    pub const SHORTCUT_COLLISION: Code = Code {
        id: "N0204",
        title: "shortcut collision",
        explanation: "Two shortcuts, kinds or auto-imports define the same name. Each name must be defined once across a dialect and the dialects it extends; to replace a parent entry, list it in [dialect] replaces.",
    };
    pub const SIMILAR_SHORTCUT: Code = Code {
        id: "N0205",
        title: "shortcut very similar to another",
        explanation: "Two shortcut names differ by one character or only by case, which invites typos.",
    };
    pub const BAD_DIALECT_FILE: Code = Code {
        id: "N0206",
        title: "invalid dialect file",
        explanation: "The dialect file is not valid TOML, has a value of the wrong type, or a template with invalid syntax.",
    };
    pub const DIALECT_NOT_FOUND: Code = Code {
        id: "N0207",
        title: "dialect not found",
        explanation: "No dialect with that name was found in the dialect search path, or `extends` forms a cycle.",
    };
    pub const SINGLE_BASE: Code = Code {
        id: "N0208",
        title: "the target allows a single base",
        explanation: "The target language of this dialect supports extending only one base.",
    };
    pub const KIND_REQUIRES_MEMBER: Code = Code {
        id: "N0209",
        title: "kind requires a member",
        explanation: "This dialect kind requires a member (for example stateless requires build).",
    };
    pub const UNKNOWN_TEMPLATE_VAR: Code = Code {
        id: "N0210",
        title: "unknown template variable",
        explanation: "A dialect template uses a variable that the transpiler does not provide for that template.",
    };
    pub const UNKNOWN_USE_CLAUSE: Code = Code {
        id: "N0211",
        title: "unknown use clause",
        explanation: "Words after a use path (show, hide, deferred) must be listed in the dialect's [use] clauses.",
    };
    pub const SHORTCUT_IS_KEYWORD: Code = Code {
        id: "N0212",
        title: "shortcut named like a base keyword",
        explanation: "Shortcut names cannot be reserved words of the base language.",
    };
    pub const KIND_METHOD_NOT_ALLOWED: Code = Code {
        id: "N0215",
        title: "method not allowed in this kind",
        explanation: "The kind declares the only methods it can have ([kinds.<k>] methods); a usecase has a single exec method.",
    };
    pub const KIND_RETURN_TYPE: Code = Code {
        id: "N0216",
        title: "the kind requires another return type",
        explanation: "Every method of this kind must return the type its dialect names ([kinds.<k>] returns), for example Result<E, T> in a usecase; a method with @state(S.field) gives what that field holds, and nothing for a boolean field ([kinds.<k>] state_value).",
    };
    pub const DECORATOR_ARGS: Code = Code {
        id: "N0217",
        title: "unknown or missing argument of a decorator",
        explanation: "The dialect lists the arguments of the decorator ([decorators.args]): each named argument, each field of an object argument, and the ones that are required (!). A decorator of `[decorators] annotations` (`@pragma(\"vm:entry-point\")`) takes only literal texts, one at least: the target reads them when it compiles.",
    };
    pub const KIND_IGNORES: Code = Code {
        id: "N0218",
        title: "the kind does not write that part of the declaration",
        explanation: "The template of the kind never writes the generics (<T>) or the interfaces (> I) of the declaration, so they would be lost: remove them or use a kind (or a plain declaration) that writes them. The same for a decorator of `[decorators] annotations` (`@pragma`) above something whose template writes no decorator (an enum, a repository's method).",
    };
    pub const UNKNOWN_NAMED_ARG: Code = Code {
        id: "N0219",
        title: "named argument the callee does not have",
        explanation: "A function or method declared in Nuclear, or a constructor of the type definitions, has no parameter of that name; the message names the closest one and all of them. `nuclear defs show <Class> --dialect <d>` prints the constructor.",
    };
    pub const UNKNOWN_CONSTRUCTOR: Code = Code {
        id: "N0220",
        title: "unknown class or type",
        explanation: "A PascalCase call, or a type written in the file, that nothing defines. A type is Nuclear's (`string`, `int`, `double`, `boolean`, `DateTime`...) or a class declared in the file or the project, imported (`use`) or of the dialect's type definitions. `bool` is `boolean`; what other languages call `str`, `float` or `num` has the Nuclear name as its fix. `nuclear defs search <text> --dialect <d>` finds the real name.",
    };
    pub const KIND_METHOD_BODY: Code = Code {
        id: "N0221",
        title: "a method of this kind needs a body",
        explanation: "The kind's methods do something ([kinds.<k>] needs_body): an appcomponent method is an alias of a use case (`find() = GetOne.exec`) or has a body. A method without one would be generated empty.",
    };
    pub const NOT_AWAITED: Code = Code {
        id: "N0222",
        title: "an asynchronous call used without `~`",
        explanation: "A member or an index of what an asynchronous call returns (`books.exec(a).length`) reads a value that is not there yet: await the call, `(~books.exec(a)).length`.",
    };
    pub const SHADOWS_INSTALLED: Code = Code {
        id: "N0225",
        title: "a dialect that replaces an installed one",
        explanation: "A dialect found outside the installation (a project's `dialects/`, `--dialect-path`, `NUCLEAR_DIALECT_PATH`) has the name of a dialect NuclearLang installed, so it would change how every program of that dialect is built. An installed dialect is never replaced: give yours another name and `extends` the installed one, or remove the folder.",
    };
    pub const INSTALL_MODIFIED: Code = Code {
        id: "N0226",
        title: "the installation of NuclearLang was modified",
        explanation: "A file of the installation (the compiler, the dialects, the platforms, the generators) is not the one the installer sealed: it was edited, added or removed. NuclearLang does not build with a changed compiler. Run the installer again (`nuclear update --reinstall`); a limit of the compiler is reported, never patched.",
    };
    pub const KIND_SEALED_MEMBER: Code = Code {
        id: "N0223",
        title: "a method named like a member the kind's runtime owns",
        explanation: "The class the kind extends keeps that member for itself ([kinds.<k>] sealed): a method of that name would replace it silently (a state manager's `close`, which stops its listeners when the screen leaves). Give the method another name.",
    };
    pub const KIND_WORKS_ON: Code = Code {
        id: "N0230",
        title: "the declaration this one works on does not exist",
        explanation: "A declaration of this kind works on another of the project ([kinds.<k>] works_on): a repository on its entity, named by the repository (`UserRepository` works on `User`) or by its decorator (`@repository(User)`). The project declares none of that name and kind, so the generated class would name a type that does not exist. Only in a project.",
    };
    pub const ARCH_CALLER: Code = Code {
        id: "N0301",
        title: "architecture: this declaration cannot use that one",
        explanation: "The dialect's [architecture] callers says which kinds can use each kind (a usecase only from an appcomponent, a service only from a usecase or an aggregate), and [architecture] names which kinds can use a name (BuildContext only in views).",
    };
    pub const ARCH_PRIVATE: Code = Code {
        id: "N0302",
        title: "architecture: private to its component",
        explanation: "Only the kinds listed in [architecture] public (the appcomponent) are visible from other components; use the component through its appcomponent.",
    };
    pub const PLATFORM_CONTRACT: Code = Code {
        id: "N0305",
        title: "a dialect does not match its platform",
        explanation: "A dialect in dialects/<platform>/ must implement that platform's contract (platform.toml, ADR-synapsis-0002): the same kinds, and no consumed decorator or plugin the platform does not declare, so the Nuclear of a project never changes with its dialect. A platform plugin the dialect does not bring yet is a warning of `nuclear dialect check` (a build is silent), and an error in a project that enables it.",
    };
    pub const PLUGIN_DISABLED: Code = Code {
        id: "N0304",
        title: "a plugin the project has not enabled",
        explanation: "The kind or the name belongs to an optional plugin of the dialect (Genkit, Kafka, LangChain...). A project carries a plugin only when its config.nuc enables it: plugins(name = true). The message gives the exact line.",
    };
    pub const PROJECT: Code = Code {
        id: "N0303",
        title: "invalid project",
        explanation: "The project has no nuclear.toml, the manifest is invalid (config.nuc: only its sections, with named literal values), or two files declare the same name.",
    };
    pub const DEFS_NOT_FOUND: Code = Code {
        id: "N0213",
        title: "type definitions package not found",
        explanation: "A package of [dialect] defs (name@version) or one of its depends is not in the definitions repository (--defs-path, $NUCLEAR_DEFS_PATH, the defs/ folder of the language's dialect), or its files are invalid. Generate it with nuclearlang/tools/defs.",
    };
    pub const DEFS_VERSION_CONFLICT: Code = Code {
        id: "N0214",
        title: "two versions of the same type definitions package",
        explanation: "A dialect and the dialects it extends (or the depends of their packages) ask for two versions of the same definitions package. Use one version.",
    };

    pub const ALL: &[Code] = &[
        ENV_NAME,
        ENV_SECRET_CLIENT,
        ENV_MISSING,
        REFUSED_BY_PLUGIN,
        DECORATOR_KIND,
        ROUTE_PARAM,
        TAB_INDENT,
        BAD_DEDENT,
        ODD_INDENT,
        UNEXPECTED_CHAR,
        UNTERMINATED_STRING,
        BRACKET,
        FOREIGN_SYNTAX,
        BAD_INTERPOLATION,
        BAD_ESCAPE,
        BAD_NUMBER,
        RESERVED_NAME,
        UNEXPECTED_TOKEN,
        RANGE_NEEDS_PARENS,
        LAMBDA_NEEDS_BLOCK,
        NESTED_FUNCTION,
        STATEMENT_IN_MODULE,
        NESTED_MODULE,
        BAD_ASSIGN_TARGET,
        VOID_ONE_LINER,
        COMMENT_LINE,
        FOREIGN_HABIT,
        TOO_DEEP,
        DUPLICATE_DECL,
        BRANCHING_VALUE,
        ENUM_SYNTAX,
        OUT_OF_SCOPE,
        UNDEFINED_NAME,
        MIXED_PATTERN,
        UNHANDLED_RESULT,
        RESULT_ERROR_TYPE,
        RESULT_NOT_HOISTABLE,
        RESULT_PATTERN,
        ALIAS_TARGET,
        UNKNOWN_HEADER_WORD,
        UNKNOWN_CLAUSE,
        MISSING_TEMPLATE,
        SHORTCUT_COLLISION,
        SIMILAR_SHORTCUT,
        BAD_DIALECT_FILE,
        DIALECT_NOT_FOUND,
        PLATFORM_CONTRACT,
        CONTRACT,
        FIELD_RULE,
        PLATFORM_DECORATOR,
        UNKNOWN_MEMBER,
        WRONG_TYPE,
        BIG_MIX,
        BIG_UNSUPPORTED,
        INHERITED_ASSIGN,
        NEEDLESS_NON_NULL,
        NOT_A_BOOLEAN,
        REQUIRED_AFTER_OPTIONAL,
        CONTEXT_AFTER_AWAIT,
        NOT_ASYNC,
        INSTANCE_ON_MODULE,
        PROVIDED_WITHOUT_CONTEXT,
        SINGLE_BASE,
        KIND_REQUIRES_MEMBER,
        UNKNOWN_TEMPLATE_VAR,
        UNKNOWN_USE_CLAUSE,
        SHORTCUT_IS_KEYWORD,
        KIND_METHOD_NOT_ALLOWED,
        KIND_RETURN_TYPE,
        KIND_METHOD_BODY,
        NOT_AWAITED,
        KIND_SEALED_MEMBER,
        KIND_WORKS_ON,
        SHADOWS_INSTALLED,
        INSTALL_MODIFIED,
        DECORATOR_ARGS,
        KIND_IGNORES,
        UNKNOWN_NAMED_ARG,
        UNKNOWN_CONSTRUCTOR,
        ARCH_CALLER,
        ARCH_PRIVATE,
        PROJECT,
        PLUGIN_DISABLED,
        DEFS_NOT_FOUND,
        DEFS_VERSION_CONFLICT,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// Exact fix: replace the text at `span` with `replacement` (empty = delete).
#[derive(Debug, Clone, PartialEq)]
pub struct Fix {
    pub span: Span,
    pub replacement: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Diagnostic {
    pub code: Code,
    pub severity: Severity,
    pub message: String,
    pub span: Span,
    pub fix: Option<Fix>,
}

impl Diagnostic {
    pub fn error(code: Code, span: Span, message: impl Into<String>) -> Self {
        Diagnostic { code, severity: Severity::Error, message: message.into(), span, fix: None }
    }

    pub fn warning(code: Code, span: Span, message: impl Into<String>) -> Self {
        Diagnostic { code, severity: Severity::Warning, message: message.into(), span, fix: None }
    }

    pub fn with_fix(mut self, span: Span, replacement: impl Into<String>) -> Self {
        self.fix = Some(Fix { span, replacement: replacement.into() });
        self
    }

    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }
}

/// Source file with its line index, to map byte offsets to line/column.
#[derive(Debug, Clone)]
pub struct SourceFile {
    pub name: String,
    pub text: String,
    line_starts: Vec<usize>,
}

impl SourceFile {
    pub fn new(name: impl Into<String>, text: impl Into<String>) -> Self {
        let text = text.into();
        let mut line_starts = vec![0];
        line_starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
        SourceFile { name: name.into(), text, line_starts }
    }

    /// Line and column (1-based; the column counts characters, not bytes).
    pub fn line_col(&self, offset: usize) -> (usize, usize) {
        let offset = offset.min(self.text.len());
        let line = match self.line_starts.binary_search(&offset) {
            Ok(i) => i,
            Err(i) => i - 1,
        };
        let col = self.text[self.line_starts[line]..offset].chars().count() + 1;
        (line + 1, col)
    }

    /// Text of line `line` (1-based), without the line break.
    pub fn line_text(&self, line: usize) -> &str {
        let start = self.line_starts[line - 1];
        let end = self.line_starts.get(line).copied().unwrap_or(self.text.len());
        self.text[start..end].trim_end_matches(['\n', '\r'])
    }
}

/// Output for people.
pub fn render_text(diags: &[Diagnostic], file: &SourceFile) -> String {
    let mut out = String::new();
    for d in diags {
        let (line, col) = file.line_col(d.span.start);
        let (end_line, end_col) = file.line_col(d.span.end);
        let src_line = file.line_text(line);
        let w = line.to_string().len();
        let width = if end_line == line {
            end_col.saturating_sub(col)
        } else {
            src_line.chars().count().saturating_sub(col - 1)
        }
        .max(1);
        let kind = match d.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        let _ = writeln!(out, "{kind}[{}]: {}", d.code.id, d.message);
        let _ = writeln!(out, "{:w$}--> {}:{line}:{col}", "", file.name);
        let _ = writeln!(out, "{:w$} |", "");
        let _ = writeln!(out, "{line} | {src_line}");
        let _ = writeln!(out, "{:w$} | {}{}", "", " ".repeat(col - 1), "^".repeat(width));
        if let Some(fix) = &d.fix {
            let old = &file.text[fix.span.start..fix.span.end];
            let action = if fix.replacement.is_empty() {
                format!("delete `{old}`")
            } else {
                format!("replace `{old}` with `{}`", fix.replacement)
            };
            let _ = writeln!(out, "{:w$} = fix: {action}", "");
        }
        out.push('\n');
    }
    out
}

/// Output for agents (`nuclear check --json`).
pub fn render_json(diags: &[Diagnostic], file: &SourceFile) -> String {
    serde_json::to_string_pretty(&json_items(diags, file)).expect("serialize diagnostics")
}

/// Diagnostics as JSON values, to combine diagnostics of several files in one list.
pub fn json_items(diags: &[Diagnostic], file: &SourceFile) -> Vec<serde_json::Value> {
    diags
        .iter()
        .map(|d| {
            let (line, col) = file.line_col(d.span.start);
            let (end_line, end_col) = file.line_col(d.span.end);
            let fix = d.fix.as_ref().map(|f| {
                let (fl, fc) = file.line_col(f.span.start);
                json!({
                    "line": fl,
                    "col": fc,
                    "replace": &file.text[f.span.start..f.span.end],
                    "with": f.replacement,
                })
            });
            json!({
                "code": d.code.id,
                "severity": match d.severity { Severity::Error => "error", Severity::Warning => "warning" },
                "message": d.message,
                "file": file.name,
                "line": line,
                "col": col,
                "end_line": end_line,
                "end_col": end_col,
                "fix": fix,
                "explanation-context": format!("Line {line}, column {col}: {}", d.code.explanation),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_col_counts_chars() {
        let f = SourceFile::new("a.nuc", "ab\nñx = 1\n");
        assert_eq!(f.line_col(0), (1, 1));
        assert_eq!(f.line_col(3), (2, 1));
        assert_eq!(f.line_col(5), (2, 2)); // 'ñ' takes 2 bytes
        assert_eq!(f.line_text(2), "ñx = 1");
    }

    #[test]
    fn every_code_is_documented() {
        let doc = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/07-reference/diagnostics.md"))
            .expect("docs/07-reference/diagnostics.md");
        for code in codes::ALL {
            assert!(doc.contains(code.id), "{} is missing from docs/07-reference/diagnostics.md", code.id);
        }
    }
}
