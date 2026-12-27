---
status: accepted
owner: Julian Molina
updated: 2026-12-27
related: [../01-product/roadmap.md, ../../../docs/02-architecture/overview.md, ../../../docs/02-architecture/language-server.md]
---
# The JetBrains plugin: its classes

The plugin's own classes are in `src/dev/nuclearlang/editor/`; the tool windows' classes are in
`../tools/<tool>/jetbrains/src/dev/nuclearlang/editor/`, compiled with them by `build.sh`. The plugin is built into a zip by `build.sh` and installed unpacked
in `~/.local/share/Google/AndroidStudio2026.2.1/nuclearlang`.

## The base

| Class | What it does |
|---|---|
| `NuclearLspServerSupportProvider`, `NuclearLspServerDescriptor` | start `nuclear-lsp` when a `.nuc` opens; the server finds the dialects shipped next to its binary |
| `NuclearSettings`, `NuclearConfigurable` | the application's settings and the files the plugin ships (server, dialects, TextMate bundle); *Settings → Tools → NuclearLang*: dialect and server path (applying restarts the server) |
| `NuclearTextMateBundleProvider` | registers the TextMate grammar of the VS Code extension (shipped in `textmate/nuclear`) |
| `NuclearFileIconProvider` | the `.nuc` icon, also as an `IconProvider` ordered `first` (`$Psi`: tabs, search, navigation) and a project view decorator ordered `last` (`$Tree`), so it beats icon plugins such as Atom Material Icons, which maps `.nuc` to Nuclide |
| `NuclearCommentEnter` | Enter inside a `//` comment continues it with ` * `; Enter on an empty ` *` line ends the comment |
| `NuclearCodeMetrics`, `NuclearCodeLensSupport`, `NuclearCodeMetricsMarkers`, `NuclearCodeMetricsConfigurable`, `NuclearCodeMetricsActions` | the code metrics the server computes: the code lens and its list of entries, the colored mark per level and on the error stripe, *Settings → Tools → NuclearLang → Code Metrics*, the two toggles; only the values the user changed are stored |

## Synapsis projects (`NuclearSynapsis.java`)

A Synapsis mobile project is the opened folder, or a folder directly in it (a Nuclear workspace), whose `config.nuc` says
`platform = "mobile"` (`find`). The command is always the installed `nuclear` (`NuclearSettings.findInstalled`), never one a
project names in its files; from `build/<name>.code-workspace` only Flutter's folder is read. An untrusted project runs nothing.

- `Startup`, in a background task: adds the *Synapsis Device* configuration, runs `nuclear build`, creates the project
  library *Dart SDK* and loads `build/app/<name>_flutter_app.iml`. If it added something, it saves the project and reopens it
  (by itself only once; later it offers *Reopen Project*). On reopening, the Flutter plugin gives the device picker, the
  `main.dart` configuration, Run / Debug, hot reload and DevTools. The library must exist before the reopen, or the Flutter
  plugin starts no device service; the save too, or the IDE reads the old modules from `.idea` and drops the new one.
  A project the IDE knew opens from a cache and reads `.idea` again seconds later; until then a save writes nothing and what
  was added is dropped. So the plugin adds and saves until `.idea/modules.xml` names the module, and only then reopens.
- `OnSave` of a `.nuc` → build + `Flutter.Toolbar.ReloadAllAction`.
- `OnSave` also sends `r` to the running Synapsis devices.
- `NuclearReload`: the status bar's widget with what the last save did. The errors, and where the first one is, come from the
  build's own output, not from the language server; *reloaded* is said when Flutter's answer is in the console, and *the app did
  not answer* after 30 s. It goes to the first error only after the actions `SaveAll` / `SaveDocument` (`SaveListener`), never
  after an autosave. The Flutter plugin's own *hot reload on save* also runs at `Ctrl+S`: with errors it reloads the Dart of
  before ("0 libraries"), which changes nothing.
- `BeforeRun` (an `ExecutionListener`, only for the Flutter plugin's configurations) → `nuclear build` with a modal progress; `repair` if it failed with a code
  other than 2.
- `processTerminated` with a code other than 0 and without `TERMINATION_REQUESTED`, or a compile error after a
  reload → `repairAndRestart` (at most once per 5 minutes).
- `Hot reload was rejected` → `Flutter.Toolbar.RestartAllAction`.

## The Synapsis device (`NuclearDevice.java`)

A run configuration type (`NuclearSynapsisDevice`): `nuclear device <preset> [--landscape]` in a pseudo-terminal, because
`flutter run` reads its keys only in one. Its editor takes the presets from `nuclear device list`.

`check/Check.java` checks what the plugin reads of a project and of the command's output; `build.sh` runs it.

## Debugging a `.nuc` (`NuclearDebug.java`)

On top of the Dart plugin, with the line map `build/app/.dart_tool/nuclear_lines.json`:

- a `BreakpointType` (`nuclear-line`) with `Dart` mirrors in the generated file (`Breakpoints`, `MapWatcher`);
- `Sessions`: a pause shows the `.nuc` line with `EXECUTIONPOINT_ATTRIBUTES`;
- `OutputErrors`: a Dart error in the console → `nuclear explain --json` → a red line at the `.nuc` and the tool
  window *Nuclear Error*.

Mixed stepping is not done here.

## The tool windows

| Tool window | Class | Shortcut | Project |
|---|---|---|---|
| *HTTP Connections* (left) | `../tools/nuclear-http-connections/jetbrains/src/…/HttpConnections.java` | `Alt+Shift+H` | [`tools/nuclear-http-connections`](../../../tools/nuclear-http-connections/docs/02-architecture/overview.md) |
| *Nuclear Builder* (bottom) | `../tools/nuclear-builder/jetbrains/src/…/NuclearBuilder.java` | `Alt+Shift+P` | [`tools/nuclear-builder`](../../../tools/nuclear-builder/docs/02-architecture/overview.md) |
| *Nuclear Error* (right) | `NuclearDebug.java` | — | above |

## What the build changes

`build.sh` packs the grammar without the patterns of `@example` (JetBrains cannot dim code by context: there it
stays comment gray) and the `language-configuration.json` without `onEnterRules` (the Enter inside comments is
`NuclearCommentEnter`'s, so they never apply twice).

## What the plugin does not have

- The Nuclear workspace: it has tool windows and actions with shortcuts instead (ADR-extensions-0002).
- The project card in the status bar: only the tool windows read `.nuclear/project.json`, to find the projects.
- The devices inside the editor: a Synapsis device opens its own window, and it has no debugger.
- Run for backend and web projects.
- Nuclear Atlas, the settings page, the notifications, and Nuclear Builder's diagram, avatars and checks' console (its
  tool window is a tree, with dialogs for what a station asks).

A decision cited by its old platform-wide number (`ADR-00NN`, in code or commits before 2026-11-16): see
[the table of old numbers](../../../../docs/03-adr/old-numbers.md).
