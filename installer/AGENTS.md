# The installers and the release

How NuclearLang gets onto a machine: an installer from the source tree, the release archives of every system, the
one-line installers that download them (`curl … | sh`, `irm … | iex`), the workflow that publishes a release, and
the set-up of the AI services the installers call at their end.

## Stack

- POSIX `sh` scripts and one PowerShell script (5.1 or 7); no dependency but `curl` or `wget`, `tar`, a SHA-256 tool.
- GitHub Actions for the release (`.github/workflows/release.yml`); static Linux binaries (musl).
- The AI set-up is not code of this folder: it is `nuclear-builder setup`, written in Nuclear
  (`extensions/tools/nuclear-builder/setup.nuc`, profiles in `setup.json`), which the editors run as a process. The services themselves come in the AI archive
  (`release/ai-runtime.sh`): a Python of their own with the MCP server, Nuclear Builder and Nuclear Chat, unpacked as
  the installation's `ai/` (ADR-installer-0003). The Smart Graph and the Nuclear Developer are archived
  (ADR-platform-0019): the set-up's step `retired` takes an older version's away.
- **The local models are on standby** ([ADR-platform-0013](../docs/03-adr/0013-local-models-on-standby.md)): the
  installers never offer or install Ollama or a local model; they run
  `nuclear-builder setup --profile remote --yes`, and a local profile asked or kept becomes `remote` with a note.

## Commands

```sh
installer/install.sh                     # from source into ~/.local (PREFIX=/usr/local for another prefix)
installer/install.sh --no-vscode | --no-zed | --no-agent | --ai | --uninstall
installer/release/version.sh [<v>|--check [v<v>]]   # one version for every project (ADR-platform-0011): print, write, check
installer/release/delivery.sh <v> [--offline-ok] [--only <step>,...]   # the gate before `git tag v<v>`: every check, in order
installer/release/after-release.sh <v>   # after the tag: workflows, assets, the site's installers, the one-liner, an update
installer/tests/stack.sh                 # on a real machine, after an install: one job and one process of each service, each answering
installer/release/build-runtimes.sh      # a fresh checkout: the JavaScript runtimes' dist/
installer/release/runtimes.sh <dest> [<os>-<arch>] [python|node]   # NuclearLang's own runtimes, unpacked
installer/release/package.sh [<rust target>]   # the archive of one target in installer/dist/, with its .sha256
installer/release/ai-runtime.sh          # the AI services' archive of this machine, beside it
installer/tests/run.sh [<case>...]       # the failure tests of spec 018 on this machine (fake HOME, the archive of dist/), OUT1, UPD1, PRJ1
installer/tests/distros.sh [<distro>...] # the installer on Debian, Ubuntu, Fedora, Arch, openSUSE, Alpine: one container at a time
nuclear-builder setup [--profile remote --yes | --status | --remove]   # the AI services (lite|medium|hard: on standby)
```

After a release, `.github/workflows/installer-windows.yml` installs it on a real Windows and uninstalls it
(`gh workflow run installer-windows -R nuclearlang/nuclearlang -f version=<v>`), and `installer-unix.yml` on a real
macOS (Apple silicon and Intel) and Linux (x86_64 and ARM64); both start a new terminal of each shell and run `nuc`
by its name.

The public one-liners (they need a published release):

```sh
curl -fsSL https://nuclearlang.github.io/install.sh | sh
irm https://nuclearlang.github.io/install.ps1 | iex
```

## Folders

- `install.sh`: the installer from the source tree (builds `nuclear`, `nuclear-lsp` and the interpreter `nuc`, stages, links `nuclear`,
  `nuc`, `nuclear-builder`, `nuclear-chat` and `nuclear-lsp`, installs the skill and the editor extensions).
- `release/stage.sh`: assembles an installation in a folder: the layout the binaries expect. Used by `install.sh`
  and `package.sh`.
- `release/runtimes.lock`, `release/runtimes.sh`: the exact Python and Node.js of every version, by SHA-256, and what
  unpacks them (ADR-platform-0018). To change one: its version, address and SHA-256 for the six systems.
  Also each version of Flutter NuclearLang supports (compiled into `nuclear`; the first is the one it installs): a new
  one only after an app and the mobile runtime pass with it.
- `release/version.sh`: the one version of the platform, written into every manifest and lock file and checked
  (the CI, the release's job `snapshot`).
- `release/package.sh`: the release archive of one target. `release/build-runtimes.sh`: what must be built before.
- `release/ai-runtime.sh`: the AI archive of this machine, built and tried before it is packed.
- `release/install.sh`, `release/install.ps1`: the public installers (Linux and macOS; Windows).
- `release/delivery.sh`: the delivery gate, one command that must pass before a tag (its header lists the steps; logs
  in `target/delivery/`). `release/after-release.sh`: the checks after the tag, where the user gets the release.
- `release/clean-machine/`: a Docker image of a clean Linux machine with systemd, to try an install as a new user;
  `editor.Dockerfile` adds VS Code and a virtual display, to drive the extension there ([the runbook](docs/06-runbooks/release.md)).
- `tests/run.sh`: the installer's failure tests (spec 018): each case a fake `HOME` can hold, against the archive
  `package.sh` wrote; never the real `HOME`, never the AI services; `OUT1` runs the installer in a pseudo-terminal of
  80 and 60 columns and reads the screen as the user does (`tests/screen.py` renders it: boxes, internal text, the
  sign once); `UPD1` updates the previous published release and runs `nuclear update` through its link
  (`NUCLEAR_UPDATE_DRYRUN=1`); `PRJ1` makes a `fastapi` and a `nestjs` backend and a `react` app with that release's
  `nuclear` (a resource generated, installed, tested), updates to this tree's archive, then `check`, `build`, `test`
  and `nuclear run` each until a route of the resource answers 200 (`NUCLEAR_PREVIOUS=<version>` takes another
  release as the previous one); `ALONE` breaks the machine's Python and Node.js and
  installs and tests a project of each dialect with NuclearLang's own; `PATH1` starts a new bash, sh and zsh of the fake user and runs `nuc` by its name, then uninstalls and finds the user's files as they were; `FLU1` answers the Flutter question in a terminal; `PS1` parses `install.ps1` in a PowerShell container.
  `tests/distros.sh`: the installer in a container of each distribution, one at a time (1 CPU, 1 GB, never
  `--privileged`), as a new user, then `nuclear new` + `check`; then a user for each shell (bash, zsh, fish, tcsh)
  installs and a new shell of that user, with an empty environment, runs `nuc` by its name. It needs the static archive:
  `package.sh x86_64-unknown-linux-musl` (a plain `package.sh` links this machine's glibc), or a published release
  as its mirror (`NUCLEAR_DIST=<folder>` with its archive, its `.sha256` and `latest`).
- `dist/`: what `package.sh` writes (ignored by git).
- `docs/`: this project's documents (the table below).

## Rules

1. **One layout, one script.** An installation is what `release/stage.sh` assembles, from source or from an
   archive; a new file an installed binary needs is added there, never in one installer only.
2. **No sudo, no administrator**: everything goes into the user's folders, and the public installers' `--uninstall`
   removes everything an install created, the AI set-up's models, Ollama when it installed it, the data and the
   caches included; what was on the machine before stays (ADR-installer-0005). The source installer's `--uninstall`
   (a developer's machine) keeps the data.
3. **Nothing is downloaded before the user chooses**: no local model is downloaded at all while they are on standby
   (ADR-platform-0013); the required services' archive comes with the install (ADR-installer-0002, ADR-installer-0006).
4. **Never run `--uninstall` or a public installer against the real `HOME` while testing**: use a fake `HOME` and a
   mirror ([the runbook](docs/06-runbooks/release.md)).
5. **`docs/08-guides/ai-setup.md` is held to the profiles by a test** (`extensions/tools/nuclear-builder/tests/test_setup.nuc`
   against `setup.json`): what the profile `remote` says of itself is changed in the data, then in the guide.
6. **The user runs the installed binaries**: after a change to a binary, a dialect, a platform, a runtime package
   or the skill, `installer/install.sh` again.
7. **A tag is pushed only after `release/delivery.sh <version>` passes**, and a release is done when
   `release/after-release.sh <version>` passes ([the runbook](docs/06-runbooks/release.md)).
8. A change to an installer's options updates its own header comment (it is its `--help`), the guide and these
   documents.

## Documents

| Read | When |
|---|---|
| [docs/01-product/roadmap.md](docs/01-product/roadmap.md) | You look for what is half done or untested: macOS and Windows, the local models on standby, what `version.sh` leaves behind |
| [docs/02-architecture/overview.md](docs/02-architecture/overview.md) | You change a script: what each one does, the layout of an installation, the folders and variables, how the AI services are installed |
| [docs/03-adr/README.md](docs/03-adr/README.md) | You need why the release is archives and one-line installers, or why the AI services come with the installer and how their set-up is shaped |
| [docs/06-runbooks/release.md](docs/06-runbooks/release.md) | You publish a release, build an archive by hand, or test an installer without touching your machine |
| [docs/08-guides/what-gets-installed.md](docs/08-guides/what-gets-installed.md) | You need what is required, what is added when possible, each platform's toolchain, what is never installed, and what a new run does |
| [docs/08-guides/ai-setup.md](docs/08-guides/ai-setup.md) | You need what a user reads about the AI services: the steps, the profiles, where things are, update, remove, failures |

Elsewhere:

- The skill the installers copy and the files a project gets:
  [the CLI's agent support](../tools/cli/docs/02-architecture/agent-support.md).
- What the set-up installs: the MCP server ([tools/mcp](../tools/mcp/AGENTS.md)), Nuclear Chat
  ([nuclear-chat](../nuclear-chat/AGENTS.md)) and the teams' roles ([the agents](../nuclear-agents/AGENTS.md)).
- The wizard of the editor and `nuclear-builder`: [the extensions](../extensions/AGENTS.md).
