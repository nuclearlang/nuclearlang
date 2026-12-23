---
status: accepted
owner: Julian Molina
updated: 2026-11-20
related: [installer/docs/03-adr/0006-only-nuclearlang-is-required.md, installer/docs/08-guides/ai-setup.md]
---
# What the installer installs, what is yours to choose, and what it never installs

NuclearLang and the MCP server are required and always installed, without a question: they are what lets your AI
agents know Nuclear. The editor extension is added when an editor is there. The local models are on standby
([ADR-platform-0013](../../../docs/03-adr/0013-local-models-on-standby.md)): no Ollama and no local model is
installed, and an update takes away what an older install put here (the local models, the Smart Graph, the Nuclear
Developer). What could not be added is listed at the end with how to add it.
Running the installer again is safe: what is already there is kept, what is missing is added
([ADR-installer-0006](../03-adr/0006-only-nuclearlang-is-required.md)).

## Required

A missing one ends the install with an error (NuclearLang itself stays installed); run the installer again and it
goes on from there.

| What | Why | Tried on |
|---|---|---|
| NuclearLang: `nuclear`, `nuclear-lsp`, the dialects, the standard library, on your PATH | writes, checks and builds Nuclear for every platform | Linux x86_64, macOS Apple silicon, Windows x64 and ARM64 |
| The interpreter, `nuc`, on your PATH: found by its name from any terminal (bash, zsh, fish, sh, tcsh; cmd, PowerShell, Git Bash) | runs a `.nuc` file with nothing else (`nuc file.nuc`); alone it opens the interactive console, where each line of Nuclear runs as you write it | Linux x86_64 (installed); built and run on macOS and Windows x64 by the `interpreter` workflow |
| Python 3.13.18 and Node.js 26.15.1, inside the installation | run the `fastapi`, `nestjs` and `react` projects; the machine's are never used and never changed ([ADR-platform-0018](../../../docs/03-adr/0018-nuclear-is-standalone.md)) | Linux x86_64 (Debian, Ubuntu, openSUSE, Arch) |
| The MCP server (`nuclear-mcp`), given to every AI client found: Claude Code, Codex, Grok Build, Cursor, OpenCode, Gemini CLI | Nuclear's manual, the generators and the compiler, for your agent | Claude Code, OpenCode and Cursor; Grok Build not yet |
| Nuclear Chat, started at every login | the workplace of Nuclear Builder's teams and Nuclear Atlas | Linux, macOS Apple silicon, Windows x64; Windows ARM64 (the x64 archive) by the release's Windows test |
| The `nuclear` skill | what Nuclear is, for your agent | Claude Code |

Linux aarch64 and macOS Intel get NuclearLang's own build and their own AI archive; neither was tried on a machine
yet.

## Added when possible (never stops the install)

| What | When | If it is not added | Tried on |
|---|---|---|---|
| The editor extension | an editor of the VS Code family is found: VS Code, Insiders, Cursor, VSCodium, Windsurf | install the editor, then run the installer again; or search *NuclearLang* in its extensions | VS Code and Cursor on Linux and macOS |

## On standby

| What | What the installer does |
|---|---|
| Local agents: the Nuclear Developer with Ollama's models (profiles `lite`, `medium`, `hard`) | never offered nor installed: the set-up's profile is always `remote` (a `--profile`, `-AiProfile` or `NUCLEAR_AI_PROFILE` of a local profile, or one an earlier install kept, becomes `remote` and is said). On a machine an earlier version set up with one, the set-up takes away the Developer's service, the models NuclearLang downloaded and Ollama when NuclearLang installed it, and says the GB freed ([the guide](ai-setup.md#2-the-steps)) |

## Suggested: Flutter, only for mobile apps

When no version of Flutter that this NuclearLang supports is on the machine, the installer suggests it and installs it
**only if you say yes** (Enter is a no). Without a terminal, and in an update, it asks nothing: the summary says the
command, `nuclear setup flutter`, which you can run at any time.

- The version is exact: each NuclearLang names the versions of Flutter it supports, by their tag and SHA-256
  ([runtimes.lock](../../release/runtimes.lock)), and installs the first. `nuclear doctor` says which one is used.
- It takes about 1.5 GB of download (2 GB on macOS and Windows) and 2.5 GB on disk, in a folder of its own beside the
  installation (`~/.local/share/nuclearlang-flutter/<version>`; Windows `%LOCALAPPDATA%\nuclearlang-flutter`). A Flutter
  you already have and your PATH stay as they are; the uninstall takes it away.
- A supported Flutter already on the machine (its setting, `FLUTTER_ROOT`, the PATH, the usual folders, your login
  shell's PATH) is used, and nothing is installed. Another version still works, with a warning.
- It needs the system's packages (asked apart, with your administrator's password on Linux), Apple's command line tools
  on macOS and Git on Windows. Linux on ARM has no build of Flutter. Tried on Linux only.

## Never installed (named, with steps, when a platform needs them)

`--no-ai` (`-NoAi`) exists for tests only: it skips the MCP server and Nuclear Chat, and the install ends
incomplete.


| What | Needed for | How |
|---|---|---|
| Xcode (App Store) and CocoaPods | iOS apps | the App Store; `sudo gem install cocoapods` or `brew install cocoapods` |
| Android Studio and an Android SDK | Android apps | [developer.android.com/studio](https://developer.android.com/studio), then `flutter doctor --android-licenses` |

## Run it again

- The same version: NuclearLang and the AI services are kept (nothing downloaded), an editor installed since gets
  the extension, the summary is shown again.
- Interrupted (Ctrl+C, a closed terminal, a lost connection): it goes on from the step it reached, a download from
  where it stopped.
- A new version: replaced, and the AI services set up again with the profile `remote`.
- `--reinstall` (`-Reinstall` on Windows): downloads and replaces even what is there.

## Updates

`nuclear update` runs the installer again for the latest release (NuclearLang and the AI services, profile `remote`). With that release already here (NuclearLang and its AI services) it says so and runs nothing; `nuclear update --reinstall` (the installers' `--reinstall`, or `NUCLEAR_REINSTALL=1`) installs it again.
An update keeps the choices of the last install (`--no-vscode`, `--no-agent`, `--no-modify-path`, `NUCLEAR_BIN`).
A newer release installs itself: while you use NuclearLang (a `nuclear` command, VS Code, an agent through the MCP
server) it is looked for at most once a day (the first command of the day waits at most 3 seconds; offline it goes
on), and when there is one it is installed once you stop working (30 minutes without a use) or within 12 hours, in the
background; VS Code then offers to reload. `nuclear update --auto off` (or the setting `nuclear.update.auto`, or
`NUCLEAR_AUTO_UPDATE=0`) turns it off; never in CI or under `sudo`. A `nuclear` built from source is never updated
this way. One install runs at a time: a second one says so and stops. The set-up of the AI services runs at a low priority, so a
busy machine stays usable while it runs.
