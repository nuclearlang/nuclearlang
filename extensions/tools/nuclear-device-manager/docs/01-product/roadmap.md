---
status: accepted
owner: Julian Molina
updated: 2026-11-23
related: [../02-architecture/overview.md, ../../../../vscode/docs/01-product/roadmap.md]
---
# Roadmap of the devices in the editor

The CLI's devices (`nuclear device`, a real phone, macOS and Windows) are the pending work of
[`device-emulators/`](../../../../../device-emulators/AGENTS.md).

## Untested

- **Its texts in Spanish** (spec 011, T4.2) and its settings section: written and compiled, never seen in a
  running VS Code in Spanish.
Never tried in a running VS Code:

- Hot reload of each device, the 30-minute idle auto-stop, two devices with two signed-in users. (Park / unpark
  across the Devices tool, a backend and back, with the device's width kept, was seen in a real VS Code.)
- 0.36.1–0.36.3: the device keeping its own group across a workspace round-trip, the monitor-aware sharp streaming.
- The web device panel (only its engine ran).
- The Flutter app as a folder of the window (2026-12-02): a bare folder reopening on its `.code-workspace`, a run
  waiting for the Flutter extension and going on after the reopen, with Dart-Code 3.148 and with 3.146; held only by
  `vscode/test/workspaces.test.ts`'s model of both searches.

## To decide with the user

- **The sharpness of the device.** Open with the user: run the device once more after 0.36.3 and say whether it is
  sharp. If it is still soft, the next suspect is the webview's `devicePixelRatio` or VS Code's zoom, not the
  capture.

## Pending

- `reap` has no Windows version, and the watchdog's search of orphan processes (`pgrep`) does not run on Windows.
- After a window reload a device's locked editor group stays standing empty (its webview is not restored): the
  next device opens beside it.
