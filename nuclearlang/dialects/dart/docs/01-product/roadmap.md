---
status: accepted
owner: Julian Molina
updated: 2026-12-17
related: [../02-architecture/flutter.md, ../05-standards/testing.md, ../06-runbooks/type-definitions.md]
---
# Roadmap of the `dart` dialect

The pending work of `dart` and of its framework dialect `flutter`: only what is about how the output is written in
Dart. A done item is deleted. What is pending of the mobile platform itself (its kinds, its Dart package, its
commands, its devices) is in that platform's roadmap.

## Half done

- **The library for scripts** (library.md §14): `docs/07-reference/dart.md` has no equivalences of `Console`, `Files`,
  `Program` and `EventEmitter`. `Console.readAll` was not measured with an input of many MB.

## To decide with the user

- **Moving to `material_ui`.** The mobile platform's CI is red since 2026-11-12: the Flutter stable after 3.47.0
  deprecates `package:flutter/material.dart` and `GlobalMaterialLocalizations` for the `material_ui` package.
  `flutter analyze` of `nuclear-synapsis-framework/platforms/mobile/packages/synapsis` reports 9 infos
  (`deprecated_member_use`) and exits 1. It comes from the Flutter release, not from a change in this tree; the
  local Flutter is older and does not show it. The right fix is moving the runtime, the `flutter` dialect's
  automatic imports, its templates and the Dart type definitions to `material_ui`. Hiding it with
  `--no-fatal-infos` would be a shortcut. Until the move, the CI (`platform-mobile.yml`, `website.yml`) runs Flutter
  3.47.8, the version the type definitions come from; a newer Flutter on a user's machine shows the same 9 infos.

## Pending

- **`flutter_test` has no type definitions.** `find`, `tester`, `findsOneWidget` and the finders are checked by name
  only: `defs_search byIcon` answers nothing, and an agent took that as "it does not exist" (GLM run of 2026-12-21).
  Generating `package:flutter_test/flutter_test.dart` with `tools/defs` makes test code checked like the app's;
  every test set runs first, since a member a test uses today could then be N0116.

- **Flutter 3.50 deprecates `package:flutter/material.dart`** for `package:material_ui/material_ui.dart` (seen on a new
  machine where `nuclear setup` downloaded 3.50, 2026-11-18): the generated app still builds, `flutter analyze` says
  `info • deprecated_member_use`. The type definitions are of Flutter 3.47; the `flutter` dialect's imports and
  definitions move when the new package is stable.

- **`hide Page` is written on the wrong import.** It is written on `package:flutter/foundation.dart`: 5
  `flutter analyze` warnings in the example `clean-flutter-project`
  (`nuclear-synapsis-framework/platforms/mobile/examples/examples-flutter-dialect/`); the output did not change
  with the backend data work (ADR-backend-0001). Cause: `hidden_from`
  (`nuclearlang/crates/nuclear-transpile/src/emit.rs`) uses every library of a definitions package
  (`def_libraries`), not the library that exports the name. Fix: the symbol's own library plus `reexports`.
- **`unnecessary_cast` on a typed `Result`.** A `match` over a typed `Result` writes
  `(result as Right<E, T>).value`, which `flutter analyze` reports as `unnecessary_cast`: 6 warnings in
  `character_list_screen` of the user's project `rick_and_morty`. Also 3 infos there
  (`use_build_context_synchronously`, `unintended_html_in_doc_comment`).
