---
id: editor
title: "the editor (VS Code, Android Studio, Zed): Run, keys, hot reload, Run disabled"
budget: 5600
---
# The user's editor

What the user does in their editor and you cannot do for them: tell them the button or the key. What you do yourself:
`project_run`, `run_log`, `project_stop`, `devices_list`, `check`, `test`. Ask which editor they use if you do not know.
To install an extension: `manual("editors")`.

| | VS Code | Android Studio / IntelliJ | Zed |
|---|---|---|---|
| Errors with their fixes, completion, hover, rename | yes | yes | yes |
| Run a mobile app | `Ctrl+Alt+R` | ▷ Run (`Shift+F10`) | task *Synapsis: run* |
| Run a backend or a web app | `Ctrl+Alt+R` (▷ Serve) | `nuclear run` in the terminal | `nuclear run` in the terminal |
| Save a `.nuc` → build and hot reload | yes | yes, mobile | tasks *watch* and *run*, then `r` |
| Breakpoints in a `.nuc` | every platform, steps by Nuclear line | mobile, steps by Dart line | no |
| Synapsis device | inside the editor | in its own window | task *Synapsis: device* |
| HTTP Connections (requests to the project's endpoints) | `Ctrl+Alt+H` | `Alt+Shift+H` | no |
| Diagrams, Monitor, Environments, Playground | yes | no | no |

A **Synapsis device** is the app in a window with the size and touch of a phone, with no emulator: it needs the Flutter SDK
and a Chromium browser. It is Flutter web: a plugin with native code (camera, Bluetooth, push) needs a phone or an emulator.
In a terminal, for any editor: `nuclear device pixel7`.

## Android Studio and IntelliJ

Install: *Settings → Plugins → ⚙ → Install Plugin from Disk…* → the zip. `main.dart` also needs the **Flutter** plugin
(it brings Dart); a Synapsis device does not.

Run a mobile app (plugin 0.110.0 or newer):
1. *File → Open* → the folder with `config.nuc`. In a workspace with several mobile apps, open the app's own folder.
2. Wait for *Synapsis: preparing …*: up to a minute the first time; then the project reopens once by itself.
3. At the top right choose `main.dart` (with the phone, emulator or desktop beside it) or `<app> (Synapsis device)`; press ▷.

- Another device: *Run → Edit Configurations… → + → Synapsis Device*. Several run at once. Debug is only for `main.dart`.
- **A save says what it did** in the status bar, at the bottom right (newer than 0.110.0): *transpiling…*, *reloaded in 0.4 s*,
  *transpiled* (no app is running), *not reloaded, 2 errors*. With errors the app stays as it was and `Ctrl+S` goes to the
  first one; an autosave never moves the caret. Nothing reloads while typing.
- A `.nuc` breakpoint stops the app and opens the `.nuc` at its line; the *Nuclear Error* window (right) explains a Dart error.

| It happens | Do |
|---|---|
| Run is disabled on `main.dart` | no device in the selector: connect a phone, start an emulator, or choose the Synapsis device |
| There is no configuration | the folder has no `config.nuc` with `platform = "mobile"`, or the project is in safe mode (*Trust Project*) |
| *Synapsis: preparing …* failed | read its notice; `nuclear doctor` in a terminal checks Flutter |
| *not reloaded, N errors* | you: `check`, then fix the `.nuc` |
| *not reloaded, the app did not answer* | read the Run console; stop it and run it again |
| The app does not compile and the `.nuc` have no errors | the plugin runs `nuclear repair` and the app again, once every 5 minutes |
| HTTP Connections does not reach the backend | its first environment is `http://localhost:3000`: write the backend's port (`fastapi`: 8000) |

## VS Code (and Cursor)

`Ctrl+Alt+N` opens the Nuclear workspace: the user's apps in a strip, the tools under them. `nuclear code` opens a project.

| Key | What |
|---|---|
| `Ctrl+Alt+R` / `G` / `L` | Run or Serve / Debug / Hot reload |
| `Ctrl+Alt+B` / `T` / `C` | Build / Test / Check |
| `Ctrl+Alt+H` / `V` / `F` / `Y` | HTTP Connections / Devices / Monitor (time, calls and memory of each function) / Environments |
| `Ctrl+Alt+D` | Nuclear Diagrams: the screens and their flows, the architecture down to the code; exports PNG, PDF, slides, HTML |
| `Ctrl+Alt+I` | Nuclear Playground: exercises with tests, and Nuclear run with no project |
| `Ctrl+Alt+S` | Settings and integrations; *Experimental* there shows Nuclear Builder and Nuclear Atlas |

Run is not offered: `nuclear build` once. The first run of a mobile app may ask *Reload Window*: accept it.

## Zed

*task: spawn* (`alt-shift-t`) lists the tasks. The ▷ beside `main(` and each `@test` runs it. Zed has no panels, no `.nuc`
breakpoints and nothing on save.
