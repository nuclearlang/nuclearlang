---
status: accepted
owner: Julian Molina
updated: 2026-11-21
related: [coding.md, ../02-architecture/emitter.md, ../../../docs/05-standards/testing.md]
---
# Testing

Read this when you add a test, a golden file changed, or generated code must be checked against the real target.
The levels of the whole platform are in [`../docs/05-standards/testing.md`](../../../docs/05-standards/testing.md).

## The tests

| Test | What it covers |
|---|---|
| `crates/nuclear-syntax/tests/lexer.rs`, `parser.rs` | tokens, indentation, the AST of each construct |
| `crates/nuclear-syntax/tests/fmt.rs` | every `.nuc` under `examples/`, `dialects/`, `packages/`, `kinds/` of the language and of each platform is a fixed point of `nuclear fmt` |
| `crates/nuclear-syntax/src/habits.rs` (unit tests) | the habits scan (N0022) |
| `crates/nuclear-dialect/tests/loader.rs` | dialect validation and type definitions (package order, import priority, full API, errors, project packages); `every_dialect_word_has_editor_docs` |
| `crates/nuclear-diag/src/lib.rs` (`every_code_is_documented`) | every diagnostic code is in `docs/07-reference/diagnostics.md` |
| `crates/nuclear-transpile/tests/golden.rs` | each example `.nuc` against its expected file: `examples/examples-nodejs/chat`, `examples/examples-python/tour`, `examples/spec/base` (to TypeScript and to Dart), and from the platforms' examples `examples-nestjs/users` and `examples-flutter-dialect/{flutter_app,dart_extension,widgets_tour,framework_libs}`; `stdlib_programs_transpile_in_both_targets` and `semantics_and_conformance_programs_transpile_in_the_three_targets`: every program of `examples/stdlib/`, `examples/semantics/` and `examples/conformance/` has its expected output and transpiles in TypeScript, Dart and Python |
| `crates/nuclear-transpile/tests/rules.rs` | one test per language rule |
| `crates/nuclear-transpile/tests/projects.rs` | each `examples/projects/<p>/` against `examples/expected/<p>/`, and the platforms' example projects (`clean-flutter-project`, `genkit-assistant`, `rick_api`, `tasks_api`, `characters`) against their `expected/`; architecture rules, kind by folder, `[project.files]`, duplicate names, contracts, the project map; `synapsis_spec_shows_the_real_output` (the blocks captioned `Output (` / `Generated (` in the `flutter` reference) |
| `crates/nuclear-lsp/tests/server.rs` | the server end to end with the examples (no prefix of any example panics; a project's packages bring their definitions) |

- The tests find the examples in the language's folder and in each platform's
  (`nuclear_dialect::Home::tree().roots()`); a test that cannot find a folder of the tree fails.
- `UPDATE_GOLDEN=1 cargo test` regenerates the expected files (golden examples and projects); the diff is reviewed.
- `widgets_tour.nuc` (flutter) is a tour of Flutter patterns (routes, async, `ListView.builder`, form, `GlobalKey`,
  getter, mixin, JSON with `as`, `!`); its output passes `flutter analyze` without warnings.
- `framework_libs.nuc`: Cubit, Dio, GetIt and BlocBuilder imported only from the type definitions.

## Which test to add

| Change | Test |
|---|---|
| A rule of the language or of the emitter | a test in `rules.rs`; the golden files show the side effects |
| A token, a construct of the grammar | `lexer.rs` / `parser.rs` |
| A dialect validation, a definitions rule | `loader.rs` |
| Something of projects (several files, `[project]`, `config.nuc`) | `projects.rs`, with an example under `examples/projects/` when it needs files |
| A feature of the server | `tests/server.rs` |
| A new diagnostic | its test where it is raised, and its entry in `docs/07-reference/diagnostics.md` |

## Checking against the real target

From `nuclearlang/`:

- **Equivalences of a reference:**
  `tools/spec-check/check.py dialects/<language>/docs/07-reference/<dialect>.md <dialect> <language>` must give 0
  problems; the briefs the same way (`.../07-reference/brief/<dialect>.md`). On the guide when the output changes:
  `tools/spec-check/check.py docs/08-guides/<chapter>.md typescript typescript --fix`. A Nuclear block whose first
  line is `// config.nuc: plugins(x = true)` is built with those plugins, one with `// nuclear.toml: lazy_imports = true`
  as a file of a project with lazy imports (each followed by an empty line).
- **The standard library in the three targets:** `tools/stdlib-check.sh [area...]` builds each program of
  `examples/stdlib/`, checks it with the target's own tools and no warning allowed (`tsc --strict` with no unused
  name and no missing return, `dart analyze --fatal-warnings`, pyright), runs it (node, `dart run`, python) and
  compares what it prints with `<area>.out`. `UPDATE=1` makes the TypeScript output the expected one: read the new
  `.out` before keeping it. It needs node, dart, TypeScript and `tools/python/.venv`; a Dart program that uses a
  `Result` takes fpdart from `tools/defs/flutter_project` (`flutter pub get` there once). The cargo test only checks
  that the programs transpile.
- **Every feature of the language:** `DIR=examples/conformance tools/stdlib-check.sh` the same way, over the
  conformance programs ([below](#the-conformance-programs)).
- **The exercises for scripts:** `DIR=examples/scripting tools/stdlib-check.sh` the same way: algorithms that read
  `<name>.in`, with the official answers of Exercism (`examples/scripting/README.md`).
- **The rules a target could break:** `DIR=examples/semantics tools/stdlib-check.sh` the same way, over the programs
  of `examples/semantics/`: a name that a target's function has, a lambda made in a loop, a default list, a static
  field, `~/` with negatives, a chain after `?.`, a variable of the file a function changes, `==` of two lists or
  maps, a decimal and a missing value printed, named arguments, a function type of types only, an argument or a
  spread next to an operator (`operands`). Each passed
  `nuclear check` and was wrong in a target once; a fix of that kind adds its case here.
- **TypeScript by hand:** `tools/node/node_modules/.bin/tsc --strict --noEmit --target es2022 --lib es2022,dom x.ts`.
- **Dart and Flutter:** the mobile platform's
  `../nuclear-synapsis-framework/platforms/mobile/checks/analyze-flutter.sh [file.nuc...]` (its host project is
  `tools/defs/flutter_project`; `flutter_lints`, 0 warnings).
- **A platform with a dialect** (the example built, the analyzer in strict mode, its tests, a live run):
  `../nuclear-synapsis-framework/platforms/<platform>/checks/`.
- **Agents:** `../nuclear-synapsis-framework/eval/agent-eval/run.py --mode agent` spends the user's Claude quota:
  ask first.

## The conformance programs

`examples/conformance/` is the language's own test suite, as other languages have theirs: one program per feature,
each printing a labelled line per case, with the text every target must print in `<name>.out`.

| Programs | What they cover |
|---|---|
| `op_arithmetic`, `op_comparison`, `op_logical`, `op_bitwise`, `op_assignment`, `op_null`, `op_conditional` | every operator: precedence, associativity, short circuit, compound assignment, patterns, `??`, `?.`, `!`, `? :` |
| `flow_if`, `flow_match`, `flow_loops` | `if` and `match` as statements and as values, `for` over ranges, lists and maps, `while`, `break`, `continue` |
| `fn_basics`, `fn_lambdas` | defaults, optional and named parameters, early and implicit return, recursion, functions as values, closures that keep and change state, currying, lambdas made in loops |
| `mod_basics`, `mod_inheritance`, `mod_enums`, `mod_generics` | both constructor forms, attributes, `$field`, static members, getters, cascades, `super`, interfaces, overriding, `is` and `as`, enums, generic modules and functions |
| `err_try`, `err_results` | `try`/`catch`/`finally` and their order, nesting, custom errors, `Result` propagation, kept results, `match` on `Ok`/`Err`, callbacks |
| `async_basics`, `gen_basics` | `~`, `awaitAll`, errors through an await, asynchronous methods, lambdas and loops, generators and `yield ...` |
| `big_numbers`, `big_lambdas` | the exact numbers (`bigint`, `bigdouble`): literals, operators, division, conversions, parsing and text; one reached through a lambda whose parameter's type is inferred |
| `flow_match_enum`, `flow_union_is`, `err_arm_values` | a `match` that names every item of an enum, a union narrowed by `is` in an arm and in an `if`, the name an arm binds with the Result's type |
| `flow_optional_once`, `flow_optional_library` | the receiver of a `?.` evaluated once; a member of the library after a `?.` |
| `scope_member_names`, `scope_strict_words` | a member named like a function of a target's library, a name TypeScript reserves in strict mode |
| `async_pipeline` | a whole program of jobs: asynchronous steps, retries through closures, results that propagate, generators, events, `groupBy`, what `awaitAll` gives used as a list |
| `lib_dates` | a date local or in UTC: its members, the instant (`millis`, `difference`, `==`), `toIso()`, every text `DateTime.parse` reads or refuses; the same in every time zone |
| `str_basics`, `coll_lists`, `coll_maps`, `scope_vars` | texts and their members, lists, maps and sets with their edge cases (empty, missing, nested, a stable sort by key), block scope, values and references |
| `lib_helpers` | the helpers of the language (ADR-lang-0013) called with no `use`: only the ones used are written, a name the file declares stays its own, a helper another helper calls gives way to it |
| `str_escapes` | a text is data, never code: quotes, back-ticks, braces, `$`, `%`, `\` and `#` in plain, interpolated, multi-line and raw texts, as map keys, in JSON, and as the replacement of `replace` / `replaceAll` (no `$&` of JavaScript, no `\1` of Python) |

Rules:

- **Every change to the transpiler, a dialect or the library runs the three folders and the library of helpers**
  before it is done: `tools/stdlib-check.sh`, `DIR=examples/semantics tools/stdlib-check.sh`,
  `DIR=examples/conformance tools/stdlib-check.sh` and `../nuclear-synapsis-framework/lodash/check.sh` (the helpers of
  the language, twice: as a project's own files, and brought by the compiler with no source of them in the project),
  every line `ok`.
- A case reads its values at run time (a function's result, a parameter), never a constant the target's checker
  folds: `true and false` written as literals is dead code for Dart and an error for TypeScript, and proves nothing.
- A new feature of the language adds its cases to the program of its area, or a new program; a bug found in a
  target adds the case that shows it (to `examples/semantics/` when it is one rule a target broke).
- The CI runs the three folders on every change of the language (`.github/workflows/language.yml`).
- A case that cannot print the same in every target is not written here: it is recorded in the
  [roadmap](../01-product/roadmap.md) with what each target does.

The base words live in `base/nuclear.toml` (its `source` is `docs/07-reference/nuclear-base.md`) and
`base/docs.toml`; the lexer test and the loader test name those files in their messages. A test that cannot find a
folder of the tree fails; none skips itself.
