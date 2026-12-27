---
status: accepted
owner: Julian Molina
updated: 2026-11-17
related: [installer/install.sh, installer/release/stage.sh, installer/release/package.sh, installer/release/install.sh, installer/release/install.ps1, .github/workflows/release.yml, installer/docs/08-guides/ai-setup.md]
---
# The installers: overview

```
 working tree ──► release/build-runtimes.sh ──► release/stage.sh ──► an installation (a folder)
                                                     ▲      ▲
                          install.sh (from source) ──┘      └── release/package.sh ──► dist/nuclearlang-<v>-<os>-<arch>.tar.gz|zip
                                                                                              │  release.yml (tag v<v>)
                                                                                              ▼
                                           release/install.sh, install.ps1 ◄── a GitHub release (or a mirror)
```

## The layout of an installation (`release/stage.sh <dest> <binary>...`)

The binaries find their files from their own location (`nuclear_dialect::install_dir()`: `$NUCLEAR_HOME`, or the
folder above the binary's `bin/`).

| Folder | Holds | From |
|---|---|---|
| `bin/` | `nuclear`, `nuclear-lsp`, `nuc` (the interpreter: alone it opens the interactive console) | the binaries given |
| `toolchains/python/`, `toolchains/node/` | NuclearLang's own Python and Node.js (ADR-platform-0018); on Linux Node.js has in its `lib/` the C++ libraries it loads | `release/runtimes.sh`, from `release/runtimes.lock` |
| `dialects/<language>/` | each language with its frameworks, type definitions and docs | `nuclearlang/dialects/` |
| `platforms/<platform>/` | `platform.toml`, `plugins/` (its plugin packages, the backend's databases: the loader finds them next to the contract, ADR-backend-0004), `docs/07-reference/`, `docs/08-guides/`, `examples/` (only their `.nuc` and `nuclear.toml`, without `build/` nor `expected/`: `nuclear help example/<name>`) | `nuclear-synapsis-framework/platforms/` (each folder with a `platform.toml`; `platforms/docs/` is not one) |
| `generators/<platform>/` | `generators.toml`: what the code generator writes | `tools/code_generator/platforms/` |
| `docs/08-guides/` | the framework's guides | `nuclear-synapsis-framework/docs/08-guides/` |
| `kinds/` | the kind packages of the platforms | `platforms/<platform>/kinds/` |
| `packages/` | every runtime package as it is: `synapsis`, `synapsis_genkit`, `synapsis_notifications`, `synapsis_push_*`, `synapsis-py`, `synapsis-nest`, `synapsis-web` | `platforms/<platform>/packages/` |
| `tools/defs/` | the definitions generator `nuclear flutter add` runs (`bin`, `pubspec.yaml`, `pubspec.lock`, `python`, `typescript`) | `nuclearlang/tools/defs/` |
| `agents/skills/` | the `nuclear` skill | `tools/cli/agent-files/skills/` |

- A staged file (the binaries left out) that names the working tree or the staging machine's home stops the
  staging (root rule 14): what an agent reads on the user's machine never points to this one.
- A JavaScript package whose `main` is in `dist/` and is not built stops the staging (`npm run build` there, or
  `build-runtimes.sh`).
- What a build or a test leaves inside a package is removed (`build`, `.dart_tool`, `node_modules`, `__pycache__`,
  `.pytest_cache`, `*.egg-info`, `dist-test`, `pubspec.lock`): a stale `build/` would make pip reuse an old wheel.
- A release archive also has `VERSION`. Definitions generated for projects go to `~/.cache/nuclearlang/defs`, not
  into the installation.

## From source (`install.sh`)

1. `cargo build --release -p nuclear-cli -p nuclear-lsp -p nuclear-interpreter`.
2. `stage.sh` into `$PREFIX/share/nuclearlang` (`PREFIX` defaults to `~/.local`), links `nuclear`, `nuclear-lsp` and `nuc` in
   `$PREFIX/bin`.
3. `ai/nuclear-agents`, `ai/tools` and `ai/nuclear-chat` are links to the tree's own folders, so the set-up builds
   the MCP server in place and installs it editable (the AI services come in an archive of their own in a release;
   `stage.sh` stages no `ai/`). The set-up itself
   (`extensions/tools/nuclear-builder`, Nuclear: the set-up and the software factory's line) is built and installed
   editable with uv as `nuclear-builder`; Nuclear Chat's command (`nuclear-chat/system`, Nuclear) the same way as
   `nuclear-chat` (its service is built and started by the set-up's last step, `chat-service`). With `--ai`: `nuclear-builder setup --profile remote --yes`. With `--ai-runtime`: the AI archive staged as
   `ai/` and its own `nuclear-builder setup`.
4. The skill copied into `~/.claude/skills`, `~/.agents/skills`, `~/.codex/skills` (`--no-agent` skips it).
5. The VS Code extension: the newest `extensions/vscode/nuclearlang-*.vsix` (`sort -V`), when `code` is on the
   PATH (`--no-vscode`), only when that package is the version of `package.json`: an older one is never installed (it
   would put an older extension back over the published one, unseen), a note says to run `npm run package` there. The Zed extension: `extensions/zed/build.sh`, when Zed is installed and the Rust target
   `wasm32-wasip2` is there (`--no-zed`).
6. A check: the installed `nuclear dialect list` must run. A hint when `$PREFIX/bin` is not on the PATH.

`--uninstall`: the AI services first (`nuclear-builder setup --remove`), the links, `uv tool uninstall nuclear-mcp` and `nuclear-chat-system`, the Zed extension, the installation, the skill,
the intro marker (`$XDG_STATE_HOME/synapsis`), the VS Code extension.

## The release

- `release/build-runtimes.sh`: `npm ci` (or `npm install`) and `npm run build` in every
  `platforms/<platform>/packages/<name>` with a `build` script, then `nuclear-builder` in `extensions/vscode`.
- `release/package.sh [<rust target>]`: builds `nuclear`, `nuclear-lsp` and `nuc` for the target (or this machine; `nuc` compiles C code: SQLite and the
  TLS library, so a musl target needs `musl-gcc` on the machine), stages them,
  writes `VERSION`, and makes `dist/nuclearlang-<version>-<os>-<arch>.tar.gz` (`.zip` for Windows) with its
  `.sha256`, and `dist/latest` (the version a mirror serves). The version is the workspace's (`Cargo.toml`
  `[workspace.package]`); `os` is `linux`, `macos` or `windows`, `arch` `x86_64` or `aarch64`.
- `release/ai-runtime.sh`: the AI archive of this machine (ADR-installer-0003),
  `dist/nuclearlang-ai-<version>-<os>-<arch>.tar.gz` (`.zip` on Windows) and its `.sha256`, unpacked as the
  installation's `ai/`: a python-build-standalone with the MCP server installed from what `nuclear build` writes
  (with Nuclear Builder's set-up and Nuclear Chat's command), pinned by the MCP server's `uv.lock`
  (`uv pip install --no-sources`, or an editable source would install a link to the checkout), the launchers
  `ai/bin/nuclear-mcp`, `nuclear-builder`, `nuclear-chat` (which serves Nuclear Chat's service, copied to
  `ai/nuclear-chat/app`: its package is `app`; each starts its Python with `-X utf8`, so what the services print
  reaches a pipe whole on Windows and under a C locale); and `ai/nuclear-agents/{roles,skills,agents}`, the software factory's rosters with
  their portraits, temperaments and team names and the library of skills and agents, which Nuclear Builder reads
  (the archive is refused when `nuclear-builder team screen`, run from it, finds no roster, library or portraits). Before packing it fails if a `.pth` points into the
  checkout, then tries each launcher. `AI_STAGE=<folder>` only stages it
  (`installer/install.sh --ai`).
- `.github/workflows/release.yml`: on a tag `v<version>` (or by hand). Job `archive`: six targets
  (`x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`, `x86_64-apple-darwin`, `aarch64-apple-darwin`,
  `x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc`), each `build-runtimes.sh` then `package.sh`. Job `vscode`:
  the `.vsix` as `nuclearlang-<version>.vsix` (its bundled server is the Linux one). Job `ai`: `ai-runtime.sh` on a runner of each
  system (Linux x86_64 and arm64, macOS Intel and Apple silicon, Windows x86_64), so each AI archive is tried where it
  runs. Job `publish`: every archive,
  checksum and `.vsix`, plus both installers, as assets of the GitHub release.
  The stores have jobs of their own, whose failure never fails the release: `marketplaces` (the `.vsix`) and
  `jetbrains-marketplace` (the zip of the job `jetbrains`, the workflow `extension-jetbrains.yml`), and, after
  `publish`, the `pub-*` jobs (the Dart packages, on pub.dev, in the order of their dependencies: `pub-package.yml`).
- The website serves both installers at its root (`https://nuclearlang.github.io/install.sh`, `install.ps1`).

## The public installers (`release/install.sh`, `release/install.ps1`)

Both: find the system and the architecture (Linux and macOS: `x86_64` / `aarch64`, an Apple silicon Mac under
Rosetta still gets the native build; Windows: `AMD64` / `ARM64`), find the release (`latest` on Linux and macOS:
the redirect of `/releases/latest`, which has no API limit, else the API; on Windows the API; with a mirror, its
`latest` file), download the archive and its `.sha256`, check it,
replace the installation, link or put `bin` on the PATH, check `nuclear dialect list`, copy the skill, install the
`.vsix` when VS Code is there, then the AI services.

| | Linux, macOS | Windows |
|---|---|---|
| The installation | `~/.local/share/nuclearlang` (`NUCLEAR_INSTALL`) | `%LOCALAPPDATA%\nuclearlang` (`NUCLEAR_INSTALL`) |
| The commands | links in `~/.local/bin` (`NUCLEAR_BIN`) | the installation's `bin` |
| The PATH | a marked line in every file a shell of the user reads (below); a `conf.d` file for fish | the user's `Path` |
| Options | `--version <v>`, `--no-modify-path`, `--no-vscode`, `--no-agent`, `--no-ai`, `--profile <id>`, `--uninstall` | `-Version`, `-NoModifyPath`, `-NoVSCode`, `-NoAgent`, `-NoAi`, `-AiProfile`, `-Uninstall` |

Variables of both: `NUCLEAR_VERSION`, `NUCLEAR_INSTALL`, `NUCLEAR_REPO` (owner/name, default `nuclearlang/nuclearlang`),
`NUCLEAR_DOWNLOAD` (the base url of the files: a mirror), `NUCLEAR_AI_PROFILE`; on Linux and macOS also
`NUCLEAR_BIN` and `NUCLEAR_NO_MODIFY_PATH`.

**The look.** Both open with a box of the header `nuclear` prints (`tools/cli/src/framework/landing.rs`): the
radiation sign (the same 16 × 12 pixels, `▀`/`▄`), the title in pixel letters (INSTALLER, UNINSTALL), NuclearLang in
yellow, Synapsis in purple, the version and the system. Each long task runs while the loading icon turns: the sign in
braille (14 × 12 dots, 12 frames of 10°, the trefoil repeating every 120°) beside its title, a line of what it does,
and a bar of the bytes against the size the server says (or the seconds). Done is one line `✓` (green), a warning `!`
(yellow); a failure is a red box with what was being done, the command's last lines and what to do (a 404 says the
file is not published, not that the connection failed). The sign and the motto are shown once, in the header (the
user, 2026-11-20: no second banner, no intro, no ADR or internal note in what the user reads; a line longer than a box
keeps its text whole without the right border, a note is wrapped to the box). At the end, when an editor got the
extension, a yellow box says how to start in it (reopen the editor, the Workspace, a new project, a `.nuc` file, the theme
Chernobyl Soft, the agent's MCP server); then a green box: the command, the AI services, what to run first. `install.sh` colors
only on a terminal without `NO_COLOR`: 24-bit when `COLORTERM` says so, else the closest of the 256 (macOS Terminal);
piped, it is plain text. `install.ps1` uses the console's colors and builds its symbols from their code points (Windows
PowerShell 5.1 may read the file in another encoding); its downloads read the stream in chunks, so the icon turns
and the bar moves as bytes come. The AI set-up (`nuclear-builder setup`) looks the same (`terminal.nuc`: `paint`,
`box`, `Spinner`): the machine and each profile in boxes, each step with the turning sign, a line of what it does
(`STEP_ABOUT`) and a bar when its output says a percent; everything a step says goes to
`~/.local/state/nuclearlang/setup.log` (`%LOCALAPPDATA%\nuclearlang\setup.log`), and a failed step is a red box with
its last lines, the error and what to do, never a traceback.

**What is required, what is added, a new run** ([ADR-installer-0006](../03-adr/0006-only-nuclearlang-is-required.md),
[the user's list](../08-guides/what-gets-installed.md)). NuclearLang and the MCP server (the AI archive and its
set-up) are required: no question is asked for them, and a missing one ends the run with a red *Not complete*
box and exit code 1 (NuclearLang stays installed; the step log and the cache are kept, so a new run goes on). The
extension is a task whose failure is a warning. The profile is always `remote`: the local models are on standby
(ADR-platform-0013), and a local profile asked or kept becomes `remote` with a note. Windows on ARM downloads the x64 AI archive.
`install.ps1` ends with `Quit`: `exit` when run as a file, `break` under `irm | iex` (so the user's window stays). Both installers write `<installation>/.version` and
**The PATH on Linux and macOS.** The commands must be found by their name from any terminal, so the line is written
in every file a shell of the user reads when it starts, also when the installing terminal already finds them (another
shell of the same user may not): `.bashrc` (a terminal of bash), `.bash_profile` and `.bash_login` (a login of bash,
which then skips `.profile`), `.zshrc`, `.profile` (a login of sh, dash, ash, ksh), `.cshrc` and `.tcshrc`, and
`~/.config/fish/conf.d/nuclearlang.fish`. A file that exists gets the line; a file that does not is made only for the
user's own shell (`$SHELL`: a new account on macOS has zsh and no `.zshrc`) and `.profile` always; fish's when fish is
installed. The line adds the folder only where it is missing, so a shell started from another does not repeat it, and
a second install does not write it twice. On Windows the user's `Path` in the registry is what cmd, both PowerShells,
Windows Terminal and Git Bash start with.

`<installation>/ai/.version`: a run of the same version keeps what is there (nothing downloaded), `--reinstall`
(`-Reinstall`) replaces it; a new core keeps the `ai/` already there (a new AI archive replaces it later). On
Windows the processes running from a folder are stopped before it is replaced (`Stop-Under`). The final box lists
*Required*, *Added when possible* and *Each platform's own*: the toolchains `nuclear doctor --json` finds, or where
to get each; no toolchain is installed by the installers. `--uninstall` also removes the empty line written before
each PATH line, a file the install made and left empty (`.profile`, `.zshrc`), the folders the install made when nothing else is in them, and the
extension's folder an editor only marked removed (Cursor deletes it at its next start).

**An interrupted install goes on** (`install.sh`). Each finished step (`downloaded`, `verified`, `installed`,
`editor-<command>`, `ai-downloaded`, `ai-verified`, `ai-unpacked`) and the answer to the AI question are written to
`~/.local/state/nuclearlang/install.state` (`XDG_STATE_HOME`); the downloads are kept in
`~/.cache/nuclearlang/downloads` (`XDG_CACHE_HOME`). Run again with the same version, it shows a box of what was
finished, skips each step whose result is still there (an installation whose `nuclear` runs, an `ai/` whose
`nuclear-builder` runs), continues a cut download where it stopped (`curl -C -`, `wget -c`) and goes on; a file that fails its checksum
is deleted and its step forgotten, so the next run downloads it anew. Another version starts anew. A finished install
(or one whose only failure is the AI set-up, which resumes on its own) deletes both; `--uninstall` too. On Ctrl+C every
process of the running step (curl, tar) is stopped, so nothing keeps writing a file the next run continues.

## The AI services at the end of an install

The installers do not install the services: they call the set-up (`nuclear-builder setup`), whose engine is the VS
archive's `ai/bin/nuclear-builder` (`extensions/tools/nuclear-builder/setup.nuc`, written in Nuclear). What a user sees is [the guide](../08-guides/ai-setup.md); why it is shaped so is
ADR-installer-0002.

- The profile is always `remote` (ADR-platform-0013): `nuclear-builder setup --profile remote --yes`, no questions.
  A `--profile` / `-AiProfile` / `NUCLEAR_AI_PROFILE` of a local profile, or one the machine kept
  (`NUCLEAR_AI_PROFILE=` in `~/.config/nuclearlang/ai.env`, `%APPDATA%\nuclearlang\ai.env`), becomes `remote` and the
  installer says so; on such a machine the set-up's first step (`standby`) takes away what was local and says the GB
  freed.
- Unpacking the AI archive links `nuclear-builder` to the archive's (`ai/bin/nuclear-builder`; a `.cmd` on Windows),
  so `nuclear-builder setup` works before the set-up ran; its line's commands (`run`, `retry`, `ci`…) are the software
  factory's, in Nuclear too: no node is needed.
- The set-up is given the folders through `NUCLEAR_INSTALL` and `NUCLEAR_BIN`.
- On Linux the service is the systemd user unit `nuclear-chat`
  (`systemctl --user restart nuclear-chat` after a change to its code;
  `journalctl --user -u nuclear-chat -n 50`); `nuclear-builder setup --status` says what is installed and running.

## The seal (ADR-platform-0016)

Each installer's last step on the files is `nuclear doctor --seal`: `.seal` at the root of the installation (the
SHA-256, size and time of every file of `bin/`, `dialects/`, `platforms/` and `generators/`), and those folders
read-only. Before an installer replaces or removes the installation it makes it writable again (`chmod -R u+w`;
`Remove-Item -Force` on Windows). A build refuses a changed installation (N0226) and `nuclear doctor` names each
file that changed. Not sealed: `kinds/` (packages the user adds), `packages/` (setuptools builds `synapsis-py` in
place), `tools/` (the definitions generators fetch their packages on first use) and `ai/`.
