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

- **A model with its fields in parentheses is an empty class** (found 2026-12-26): in `domain/models`, `Device(id: string,
  name: string)` builds a class without fields and no diagnostic; one field per line is right. Wanted: the same
  meaning, or an error on the line.

- **A `match` on a `Result` whose `Err` arm does not use the error leaves a warning** (found 2026-12-23):
  `match fresh` with `Ok(todos) -> Ok(todos)` and `Err(e) -> ~repository.allAsLocal()` in a use case writes a
  private `_resultError` that nothing reads (`flutter analyze`: `unused_element`). `if fresh.isOk` builds clean.
- **Flutter 3.50 deprecates `package:flutter/material.dart`** for `package:material_ui/material_ui.dart` (seen on a new
  machine where `nuclear setup` downloaded 3.50, 2026-11-18): the generated app still builds, `flutter analyze` says
  `info • deprecated_member_use`. The type definitions are of Flutter 3.47; the `flutter` dialect's imports and
  definitions move when the new package is stable.

- **3 infos of `flutter analyze`** in `character_list_screen` of the user's project `rick_and_morty`
  (`use_build_context_synchronously`, `unintended_html_in_doc_comment`).
- A field named `math` in a class that uses `Math` hides the prefix `dart:math` is written through (a local is
  renamed, a field is the API); the names of `dart:io` and `dart:convert` the dialect writes (`exit`, `utf8`,
  `File`) have no prefix: a member named like one hides it inside its class.
