---
status: accepted
owner: Julian Molina
updated: 2026-12-27
related: [../02-architecture/overview.md, ../../../docs/08-guides/README.md, ../../../tools/nuclear-http-connections/docs/08-guides/README.md, ../../../tools/nuclear-builder/docs/08-guides/README.md]
---
# NuclearLang for Android Studio and IntelliJ

The plugin `dev.nuclearlang`, for Android Studio and IntelliJ (build 251 or newer). It includes the language
server, every dialect, the TextMate grammar of the VS Code extension and the Chernobyl themes. What the three
editors share: [the extensions](../../../docs/08-guides/README.md).

## Install

1. Build the zip: `IDE_HOME=/opt/android-studio ./build.sh` in `extensions/jetbrains/` → `build/nuclearlang-<version>.zip`.
   It needs `extensions/vscode/` beside it, node and cargo.
2. *Settings → Plugins → ⚙ → Install Plugin from Disk…* → the zip, then restart the IDE.
3. *Settings → Appearance → Theme* → **Chernobyl** or **Chernobyl Soft**. This also sets the editor's color scheme.
   For the color scheme only: *Settings → Editor → Color Scheme → ⚙ → Import* → `Chernobyl.icls`.

The plugin needs the IDE's LSP support (`com.intellij.modules.lsp`) and the bundled TextMate plugin. For Synapsis
mobile projects it also needs the Flutter and Dart plugins.

## What the plugin adds

| Where | What |
|---|---|
| The editor, in a `.nuc` | the language server: errors with fixes, completion, hover, navigation, rename; code metrics |
| The toolbar | Run and Debug of a mobile app, and the *Synapsis Device* configuration |
| Tool windows | *HTTP Connections* (left), *Nuclear Error* (right, in mobile projects), *Nuclear Builder* (bottom, only with *Experimental*) |
| *Tools → NuclearLang* | the code metrics' toggles and the tool windows |
| *Settings → Tools → NuclearLang* | the settings below |
| *Settings → Appearance → Theme* | Chernobyl and Chernobyl Soft |

## Writing Nuclear

- The language server starts when a `.nuc` opens: diagnostics with quick fixes, semantic highlighting, hover,
  completion, parameter info, go to declaration, find usages, rename and the structure view.
- Enter inside a `//` comment continues it with ` * `; Enter on an empty ` *` line ends it.
- **Code metrics**: a code lens above each function shows its complexity ("Complexity is 3 Everything is cool!"),
  with the details on click and a colored mark per level, also on the error stripe. *Tools → NuclearLang* has the
  two toggles: *Toggle code metrics* and *Toggle code lenses for arrow functions*.

## Settings

*Settings → Tools → NuclearLang*:

- **Dialect**: the dialect of `.nuc` files outside a project.
- **nuclear-lsp path**: empty uses the server bundled with the plugin, then `nuclear-lsp` on the `PATH`. Applying
  restarts the server.
- **Debugging a Synapsis app: show the .nuc line where it pauses**.
- **Dart run-time errors: mark their .nuc line and explain them (Nuclear Error window)**.

*Settings → Tools → NuclearLang → Code Metrics*: the costs and thresholds of the metrics. Only the values you
change are saved.

## Run a mobile app

1. Install the **Flutter** plugin (it brings Dart): *Settings → Plugins → Marketplace*. Only the Synapsis device runs
   without it.
2. *File → Open* → the app's folder (the one with `config.nuc`), or the Nuclear workspace that holds it: with several
   mobile apps in a workspace, the plugin takes the first one by name, so open the app's own folder for another.
3. Wait for *Synapsis: preparing …* in the status bar. The first time it takes up to a minute (the packages), and then the
   project **reopens once by itself**, so the Flutter plugin finds the app.
4. Choose what to run in the toolbar, at the top right, and press **▷ Run** (`Shift+F10`):

| Configuration | Where the app runs | It needs |
|---|---|---|
| `main.dart` | the device of the selector beside it: a phone, an emulator, the desktop | the Flutter SDK and the Flutter plugin |
| `<app> (Synapsis device)` | a [Synapsis device](../../../../device-emulators/docs/08-guides/README.md): a window with the size and touch of a phone | the Flutter SDK and a Chromium browser; no emulator, no phone, no Flutter plugin |

**Debug** (`Shift+F9`) is for `main.dart`; a Synapsis device only runs.

### Create a Synapsis device

*Run → Edit Configurations… → + → Synapsis Device*: choose the device (`pixel7`, `iphone14pro`, `ipadair`…) and
*Landscape*. Each configuration is a device, and several run at once. The square button stops it and closes its window. It is
Flutter web: a plugin with native code (camera, Bluetooth) needs a phone or an emulator.

### While it runs

- **What a save did** is in the status bar: *transpiling…*, *reloaded in 0.4 s*, *transpiled* (no app is running) or *not
  reloaded, 2 errors*. With errors the app keeps running as it was; `Ctrl+S` takes you to the first one, and so does a
  click on the text. A save the IDE does by itself never moves the caret. Nothing reloads while you type.
- **Saving a `.nuc`** builds and hot reloads the app, on every device. For `main.dart`, a rejected hot reload becomes a hot
  restart.
- **Run and Debug** of `main.dart` run `nuclear build` first. If the build fails, a notice shows the end of its output.
- **Repair**: when the build fails for something else than your code, `main.dart` ends with an error you did not cause, or a
  reload gives a compile error, the plugin runs `nuclear repair` and runs the app again, at most once every 5 minutes.

### If Run is disabled

- *main.dart* with no device in the selector: connect a phone, start an emulator, or choose the Synapsis device.
- No configuration at all: the opened folder has no `config.nuc` with `platform = "mobile"`, nor a folder directly in it, or the
  project was opened in safe mode (*Trust Project*).
- *Synapsis: preparing …* failed: the notice says why; `nuclear doctor` in a terminal checks Flutter.

Backend and web projects get the language server and the tool windows, but no Run: use `nuclear run` in the IDE's terminal.

## Debugging a `.nuc`

- A breakpoint in a `.nuc` (type *Nuclear line breakpoints*) gets a mirror Dart breakpoint in the generated file.
- On a pause the `.nuc` opens with the line highlighted.
- A Dart error printed in the console is marked in red on its `.nuc` line. The **Nuclear Error** tool window (on
  the right, in Synapsis projects) explains it, with the stack in Nuclear and the Dart error.
- There is no stepping by Nuclear line: the steps are Dart's.

## The tool windows

| Tool window | Where | Shortcut | Guide |
|---|---|---|---|
| HTTP Connections | left | `Alt+Shift+H` | [HTTP Connections](../../../tools/nuclear-http-connections/docs/08-guides/README.md) |
| Nuclear Builder (with *Experimental* in the settings) | bottom | `Alt+Shift+P` | [Nuclear Builder](../../../tools/nuclear-builder/docs/08-guides/README.md) |
| Nuclear Error | right | — | above |

Both shortcuts are also under *Tools → NuclearLang*. Nuclear Builder runs through the `nuclear-builder` command,
which the installer puts on the `PATH`.

## What it does not have

The Nuclear workspace, the platform and dialect in the status bar, *Show Generated Code*, the devices inside the
editor (a Synapsis device opens its own window), Nuclear Atlas, *Settings and integrations*, the notifications and the *Retry* buttons of Nuclear Builder. They
are in [VS Code](../../../vscode/docs/08-guides/README.md).
