---
id: dialects/flutter
title: "flutter: the mobile platform in Dart"
budget: 1500
---
# flutter

`build/app` is the Flutter app (never edited): Android, iOS, desktop and web. Flutter is installed by the
user (`nuclear setup flutter`, their yes); `project_cmd {command: "doctor"}` says what is missing. UI classes are
Flutter's (`Scaffold`, `Text`, `Icons.add`), written with `name = value` arguments: `defs_show {name, dialect:
"flutter"}` before an unknown constructor or argument (an invented class is N0220, an invented argument N0219).
`project_cmd {command: "analyze"}` runs the analyzer on the generated app; `devices_list` and `project_run` run it. Topics of
its reference: `manual("flutter")` lists the sections (screens, routes, forms, dialogs, translations, startup,
tests, splash).
