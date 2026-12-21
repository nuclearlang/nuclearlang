# tools/defs

Generates the type definitions packages of the `dart` language (`dialects/dart/defs/<package>/<version>/`), used by
the `dart` and `flutter` dialects. Format and rules:
[docs/07-reference/definitions.md](../../docs/07-reference/definitions.md). Paths here are relative to `nuclearlang/`.

It uses the official Dart analyzer (`package:analyzer`), so the API is exact for the installed versions: the
Dart/Flutter SDK's and those of the packages of `flutter_project/pubspec.yaml`.

## Regenerate everything

```sh
FLUTTER_ROOT=~/develop/flutter tools/defs/generate.sh
```

It writes, with the installed versions:

| Package | Libraries |
|---|---|
| `dart@<Dart version>` | `dart:core` (implicit), `dart:async`, `dart:math`, `dart:convert`, `dart:collection`, `dart:io`, `dart:typed_data`, `dart:isolate`, `dart:developer` |
| `flutter@<Flutter version>` | `package:flutter/{widgets,material,cupertino,services,foundation,painting,rendering,gestures,animation,scheduler,semantics,physics}.dart` (in that order: each name goes to the most basic library) |
| `flutter_test@<Flutter version>` | `package:flutter_test/flutter_test.dart`: the tests' `WidgetTester`, `find` and the finders, the matchers |
| `dio`, `get_it`, `json_annotation`, `bloc`, `flutter_bloc`, `go_router`, `connectivity_plus`, `flutter_secure_storage` | the main library of each package, with the version of `flutter_project/pubspec.lock` |
| `synapsis` | `package:synapsis/synapsis.dart` and `testing.dart` (the runtime of `../nuclear-synapsis-framework/platforms/mobile/packages/synapsis`, a path dependency) |

Then:

1. if a version changed, update `defs` in `dialects/dart/dialect.toml` or `dialects/dart/frameworks/flutter/dialect.toml`;
2. `cargo test` (validates the dialects; the golden files show whether an import changed);
3. `FLUTTER=$FLUTTER_ROOT/bin/flutter ../nuclear-synapsis-framework/platforms/mobile/checks/analyze-flutter.sh`
   (transpiles the examples and checks them with
   `flutter analyze`).

## A new pub.dev package

1. Add it to `flutter_project`: `(cd tools/defs/flutter_project && $FLUTTER_ROOT/bin/flutter pub add go_router)`.
2. Add its line at the end of `generate.sh` (with `--depends`/`--exclude` of the packages it depends on, like
   `flutter_bloc`).
3. Generate it and name it in the `defs` of the dialect that uses it.

## A project's packages

`nuclear add <package>` (ADR-lang-0008) uses these same generators, installed by `../installer/install.sh` in
`~/.local/share/nuclearlang/tools/defs`, on what the project has installed
([docs/07-reference/definitions.md](../../docs/07-reference/definitions.md) §6). There is no need to touch `generate.sh` nor the dialect.

- A mobile app: `bin/defs.dart` with `--project build/app`, the version of its `pubspec.lock` and `--exclude` of the
  dialect's packages, into the cache `~/.cache/nuclearlang/defs/dart/`.
- A backend or web project: the dialect's `[toolchain] package_defs` runs `python/gen.py ... --distribution <package>`
  or `typescript/gen.js ... --package <package> --from .` in the generated project, into the project's `defs/`.

## `bin/defs.dart`

```sh
dart run bin/defs.dart --project <dir> --out <package folder> --name <n> --version <v>
    [--description <text>] [--depends <n@v>]... [--implicit <library>]... [--exclude <folder>]...
    <library>...
```

- `--project`: the folder whose `package_config` resolves the libraries (`.` for Dart's, `flutter_project` for
  `package:flutter/...` and the pub packages).
- `--exclude`: packages already generated (the dependencies): their declarations are not repeated and their
  libraries count for `reexports`.
- `--implicit`: libraries that are always visible (`dart:core`).

`defs.dart` also writes `must_call_super` for a method annotated `@mustCallSuper` (in `api.json`'s member and in
`index.json`'s class): `last` when its documentation says an override ends with the call to it (`dispose`,
`deactivate`), `first` otherwise. The emitter writes that call in an override that lacks it, last for the methods
the dialect's `[options] super_call_last` names (teardown: `dispose`, `close`...), which wins over this position
(ADR-lang-0014).

`flutter_project/` is an empty project that only resolves the packages; it is also where
the mobile platform's `analyze-flutter.sh` writes the generated code (`lib/generated/`).

## Other languages

The same format for every language; only the generator changes:

| Language | Generator | Regenerate |
|---|---|---|
| Python | `tools/defs/python/gen.py` (`inspect` over the installed modules of `tools/python/.venv`) | `tools/defs/python/generate.sh` |
| TypeScript | `tools/defs/typescript/gen.js` (the TypeScript compiler over the `.d.ts` in `tools/node/node_modules`; `--lib es2022` for the standard library) | `tools/defs/typescript/generate.sh` |

Both write `params` (the unnamed constructor) and `results` (methods that return a `Result`) in `index.json`.
`gen.js` also writes `defaults`: a package's default export (`export default`, `export =`), one more symbol called as
the package declares it or, when that is no name to write, like the module. With no module named, `gen.py
--distribution <package>` describes the modules that package installs and `gen.js --package <package>` the package's
own module.
Neither writes `must_call_super`: Python and TypeScript have no annotation that asks an override to call the method
it overrides.
