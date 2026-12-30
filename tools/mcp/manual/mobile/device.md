---
id: mobile/device
title: "the device (mobile): app id, permissions, background, http, address, release"
kinds: [device, permissions, background, id, pragma, android, ios, release, cleartext, address]
budget: 3600
---
# What the device must allow

Check it when a feature or a dependency touches the device, and always before saying a mobile app is done. Never edit
`build/app` (the build writes it again): everything is said in Nuclear.

## 1. Permissions: `config.nuc`

`permissions(camera = "To scan your tickets", cleartext = true)`: each word with the reason the user reads (iOS
shows it). The build writes them in the Android manifest and the iOS Info.plist, and takes out the ones you remove.

| The app or one of its dependencies | Word |
|---|---|
| calls a server (any `Http`, a contract) | none: the network is always granted, release included |
| takes photos, scans codes or documents | `camera` |
| records audio, dictation | `microphone` |
| the user's position, a map centered on them | `location` |
| picks images from the gallery | `photos` |
| reads the address book | `contacts` |
| finds or connects Bluetooth devices | `bluetooth` |
| shows notifications (push or local) | none: the plugin asks for it (`rules("mobile", ["notifications"])`) |
| calls `http://` (a local backend), not `https://` | `cleartext = true`: development only, never production |

Camera, codes and Bluetooth: `rules("mobile", ["hardware"])`. Another word is `N0303`. A dependency added with `install_dependency`: read what it needs on the device in its own
page (`web_read`) and add the words above.

## 2. The backend's address

- Per environment: `baseUrl = env("API_URL", "http://127.0.0.1:8000/")` (`env` tool). The Android emulator reaches
  the machine at `http://10.0.2.2:<port>`, a phone at the machine's LAN address; both are plain http: `cleartext`.
- Chosen by the user (a settings screen): `~Synapsis.connection<Http>("api").changeAddress(url)` points the app at it
  and keeps it on the device; `changeAddress(null)` goes back to the config's; `.address` (not awaited) is the
  current one. The kept one belongs to the config's address: a new `API_URL` starts with that one.
- An error answer's `message` (`{status, message}` of a Synapsis backend) is `HttpError.message`: show it.

## 3. The identifier and the closed app

- `app(id = "com.mycompany.myapp")` in `config.nuc`: the app's identifier on Android and iOS, written at every build. Ask
  the user for it before a store or a push service knows the app; only letters and digits in each part.
- `app(title = "My App")`: the name under the icon on both, any text; `name` stays the package's name.
- `background(voip = true, audio = true, remoteNotification = true)`: iOS's background modes, only the ones needed.
- A function native code calls with the app closed (a push library's background handler) needs, above it,
  `@pragma("vm:entry-point")`: a function of a file or a `static` method, or the release build takes it out.

## 4. What has no Nuclear word yet

An API key in the native project (a maps key), a minimum Android version, code in the app's delegate (PushKit, CallKit): tell the user what the dependency needs and that Nuclear cannot declare it yet; do not
patch the build.

## 5. Before done

`project_cmd {command: "build", target: "apk"}` (a release build) must pass, then run the app against the backend
(`project_run` with a `device` from `devices_list`) and try each feature that asks for a permission.
