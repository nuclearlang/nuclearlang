---
status: accepted
owner: Julian Molina
updated: 2026-11-23
related: [installer/release/delivery.sh, installer/release/after-release.sh, installer/tests/screen.py, installer/release/package.sh, installer/release/clean-machine/Dockerfile, .github/workflows/release.yml, installer/docs/02-architecture/overview.md]
---
# Release, and test an installer

## Publish a release

Before step 1 (the user, 2026-11-23): a release carries a batch, never one fix; **one large change at a time**, each
finished and proved end to end before the next starts; and **the user validates first**: the batch is installed on
the developer's machine (`installer/install.sh --ai`, the `.vsix` into the editor), the user is told what to try, and
the release starts only after the user says it works. Every change is also proved in the real editor on a real
workspace (backend, web, mobile on the Synapsis device: the data shows, Serve and Stop work, the layout holds) before it
is called done; that check is being built into the delivery gate (`installer/docs/01-product/roadmap.md`).

1. One version for the whole platform (`version` of `[workspace.package]` in the root `Cargo.toml` and every other
   manifest), raised by Semantic Versioning: a fix
   PATCH, a new feature MINOR, a breaking change MAJOR (MINOR while it is `0.x`) ([coding.md](../../../docs/05-standards/coding.md#git)).
   A release is one snapshot ([ADR-platform-0011](../../../docs/03-adr/0011-one-version-one-release.md)):
   `installer/release/version.sh <version>` writes it into every project and lock file, and into what a
   build generates with the version inside (the copy of Nuclear Chat's contract in its UI, the lock of the
   definitions' project);
   `installer/release/version.sh --check v<version>` must say *every project is at <version>*. The CI checks it on
   every push and the job `snapshot` of the release before anything is built.
2. **The delivery gate**: `installer/release/delivery.sh <version>` must pass; no tag before it. It runs, in order and
   stopping at the first failure (its log in `target/delivery/<step>.log`, with how to fix it): `version.sh --check
   v<version>`; `cargo test`; `cargo clippy --all-targets -- -D warnings`; this tree's `nuclear` staged in a temporary
   installation and put first on `PATH`; `extensions/vscode` `npm run compile` and `npm test` (every text has its
   Spanish, no local-model setting); Nuclear Builder (`nuclear check`, `nuclear build`, pytest); the MCP server
   (`nuclear check`, build, pytest); the backend runtimes (synapsis-py pytest, synapsis-nest `npm test`); the AI archive
   of this machine, built and tried as the release's job `ai` does (`installer/release/ai-runtime.sh`: its services share
   one Python, so one version of each package); both backend dialects on the four databases in
   Docker, every pair at the same time (`database-check/check.sh --parallel`; Docker must be running); the website
   exactly as `.github/workflows/website.yml` (`node tools/content.mjs` without `UPDATE_EXAMPLES`, so an onboarding
   example that is no longer what `nuclear new` writes fails here, then `nuclear build`, `install`, `test`, the bundle);
   `package.sh` and every case of `installer/tests/run.sh`. Among them `OUT1`,
   what the user reads (the installer in a pseudo-terminal of 80 and 60 columns with colors, rendered by
   `installer/tests/screen.py`: no `ADR-`, `spec 0`, `standby` or `TODO`, the motto once, no `nuclear intro`, every
   box's right border at its column or absent, no box line wrapped, no frame of the turning sign left), and `UPD1`, an
   update from the previous published release with `nuclear` through its link (`NUCLEAR_UPDATE_DRYRUN=1 nuclear
   update`), and `PRJ1`, the projects that release made: a `fastapi` and a `nestjs` backend and a `react` app (when
   Node.js is there), each with a generated resource, installed and tested by the previous release, then, after the
   update, `nuclear check`, `build`, `test` and `nuclear run` with the new `nuclear` until a route of the resource
   answers 200 (about 1.5 minutes, 350 MB in `TMPDIR` while it runs; pip and npm use the user's caches). `UPD1` and
   `PRJ1` need the network: skipped offline, the gate fails unless `--offline-ok`. `--only <step>,...` runs
   some steps, to try them; never before a tag. Each check was added after a release that shipped without it: a
   website that had failed three releases (the site kept an old `install.sh`), a tag with a failing `cargo test`,
   internal text and cut boxes in the installer's output, `nuclear update` broken on macOS by the installer's link,
   `nuclear run` failing on every backend project 0.95 had installed (`No module named synapsis.server`), the AI archives
   of 0.104.0 (the MCP server's path dependency taken for a constraint; Nuclear Builder on `mcp` 2 beside FastMCP 3).
3. Push the tag `v<version>`. `.github/workflows/release.yml` builds the six archives (and with each the interpreter
   alone, `nuc-<os>-<arch>.tar.gz` or `.zip`, with no version in its name: the website's badge downloads it from the
   latest release), the AI archives, the VS Code
   extension, and publishes them, with `install.sh` and
   `install.ps1`, in the GitHub release of that tag. It can also be started
   by hand (`workflow_dispatch`).
4. The job `marketplaces` publishes the same `.vsix` on the Visual Studio Marketplace (Trusted Publishing: no token;
   the publisher `nuclearlang` has a policy for owner `nuclearlang`, repository `lang`, workflow `release.yml`, no
   environment) and on Open VSX (namespace `nuclearlang`, verified: Trusted Publishing with the trusted publisher
   nuclearlang/nuclearlang, `release.yml`, registered on open-vsx.org; the secret `OVSX_PAT`, a token scoped to the namespace
   with *Publishing only*, is used instead only while it exists). The stores read the `version` of
   `extensions/vscode/package.json`: bump it for the release, or that store skips the upload. A failure there does not
   stop the GitHub release.
   After the release is out, the `pub-*` jobs publish `synapsis`, `synapsis_genkit`, `synapsis_notifications`, the four
   `synapsis_push_*` and `nuclearlang` on pub.dev with its automated publishing (no token; a package's first version
   is published by hand). Each package's Admin page on pub.dev has it enabled for the
   repository `nuclearlang/nuclearlang` and the tag pattern `v{{version}}`, for push events; without that the job fails and
   the release does not. The `CHANGELOG.md` of `synapsis` needs its `## <version>` before the tag.
5. The public one-liners download from that release: without a release they fail with a clear error.
6. Once the release is published, `.github/workflows/installer-windows.yml` installs it on a real Windows (Windows
   PowerShell 5.1 with the AI services' profile `remote`, PowerShell 7, and arm64), checks that `nuclear` runs and
   Nuclear Chat answers, and uninstalls it leaving nothing. By hand: `gh workflow run installer-windows -R
   nuclearlang/nuclearlang -f version=<version>`.

7. **After the tag**: `installer/release/after-release.sh <version>` waits for every workflow of the tag and its
   commit (release, ci, website, platform-*, the extensions') and fails when one did not succeed (a run with a job
   GitHub never gave a runner, cancelled with no step, as macOS runners short of capacity do, is run again once
   first); says which store was not reached (their jobs never fail a release); checks that the
   GitHub release has every asset `release.yml` publishes (the six archives, the interpreter alone for the six, the five AI archives, each `.sha256`, the
   `.vsix` and its `.sha256` (the extension checks a copy it downloads against it), `install.sh`, `install.ps1`); that `https://nuclearlang.github.io/install.sh` and `install.ps1`
   are byte-identical to the tag's (retried for 10 minutes: the site publishes after the website workflow); and runs
   the user's path in a fake `HOME`: the public one-liner, and the previous release installed by its own installer and
   updated as `nuclear update` does. The release is done only when it passes; a failure is fixed by a PATCH release.
   `AFTER_RELEASE_WAIT` and `AFTER_RELEASE_SITE` change the minutes it waits.
8. **On a real Mac and a real Linux** (the services cannot start in a fake `HOME`): the public one-liner on a machine
   that never had NuclearLang, again on the same machine, and an update over the previous release; after each,
   `installer/tests/stack.sh` must pass: one job and one process of each service (Nuclear Chat), each answering on the port
   of `ai.env`, nothing left of an older version's Smart Graph and Developer, the MCP server in an AI client, the editor extension installed.

6b. The same on a real macOS and Linux: `.github/workflows/installer-unix.yml` installs the release without the AI
   services on macOS (Apple silicon, Intel) and Linux (x86_64, ARM64), starts a new terminal of zsh, bash, sh, fish
   and tcsh with an empty environment and runs `nuc` by its name in each, then uninstalls and checks no PATH line is
   left. By hand: `gh workflow run installer-unix -R nuclearlang/nuclearlang -f version=<version>`.

## Build an archive by hand

```sh
installer/release/build-runtimes.sh                        # only on a fresh checkout
installer/release/package.sh                               # this machine
installer/release/package.sh x86_64-unknown-linux-musl     # another target (rustup target add it first; a musl target also needs musl-gcc: the interpreter compiles C code)
```

It prints the archive's path: `installer/dist/nuclearlang-<version>-<os>-<arch>.tar.gz` (`.zip` for Windows), with
its `.sha256` and `installer/dist/latest`.

## Test an installer without touching your machine

**Never run `--uninstall` or a public installer against your real `HOME`.** First `installer/tests/run.sh`: the
failure cases of spec 018 (fresh, same version, an update keeping the choices, the lock, sudo, interrupted, a broken
binary, uninstall), what the user reads (`OUT1`), an update from the previous release (`UPD1`) and the projects it made, run after the
update (`PRJ1`), in three minutes, against `package.sh`'s archive; and `installer/tests/distros.sh`, the installer on
six distributions one container at a time, against `package.sh x86_64-unknown-linux-musl` (the release's static
build: a plain `package.sh` links this machine's glibc and does not run on an older distribution). Then, for the AI services, two ways:

- **A fake `HOME` and a mirror.** Serve `installer/dist/` over HTTP on this machine and run the installer with
  `HOME=<an empty folder>` and `NUCLEAR_DOWNLOAD=<the url of that server>`: it reads `latest`, the archive and the
  checksum from there instead of a GitHub release.
- **A clean machine in Docker** (`installer/release/clean-machine/`): nothing of NuclearLang inside, a user `dev`
  who can sudo, systemd as on a real machine (so the AI set-up registers its services the usual way), git as on any developer's machine, and no Python and no Node.js (the AI services and their set-up bring their own
  Python). The installer reads the archive mounted at
  `/mirror` (`NUCLEAR_DOWNLOAD=file:///mirror`).

  ```sh
  installer/release/package.sh x86_64-unknown-linux-musl
  installer/release/ai-runtime.sh
  docker build -t nuclear-clean installer/release/clean-machine
  docker run -d --name nuclear-clean --cgroupns=private --security-opt writable-cgroups=true \
    --tmpfs /run --tmpfs /run/lock --tmpfs /tmp -v "$PWD/installer/dist:/mirror:ro" nuclear-clean
  docker exec -it nuclear-clean su - dev      # a terminal of the new user
  docker rm -f nuclear-clean                  # the machine is gone: run it again for a new one
  ```

  Never `--privileged`, `--cgroupns=host` or a bind of `/sys/fs/cgroup`: the container's systemd then takes the
  host's cgroups, ttys and devices and brings the desktop session down. `writable-cgroups` gives it only its own.

- **The clean machine with an editor** (`clean-machine/editor.Dockerfile`, on top of the image above): VS Code and a
  virtual display, the public installer from the internet; the extension is driven over VS Code's debugging port,
  published to the host through `socat` (Electron listens only on the container's own `127.0.0.1`). Start Electron
  itself (`/usr/share/code/code`, not the `code` launcher, which returns and takes `xvfb-run`'s display with it), and
  set `"security.workspace.trust.enabled": false` and `"window.dialogStyle": "custom"` before it starts (the trust
  question and VS Code's dialogs are native windows a debugging port cannot reach).

  ```sh
  docker build -t nuclear-clean-editor -f installer/release/clean-machine/editor.Dockerfile installer/release/clean-machine
  docker run -d --name nuclear-editor --cgroupns=private --security-opt writable-cgroups=true --cpus 2 --memory 4g \
    --tmpfs /run --tmpfs /run/lock --tmpfs /tmp -p 127.0.0.1:9444:9444 nuclear-clean-editor
  docker exec nuclear-editor su - dev -c 'curl -fsSL https://nuclearlang.github.io/install.sh | sh'
  docker exec -d nuclear-editor su - dev -c 'xvfb-run -a -s "-screen 0 1600x1000x24" /usr/share/code/code \
    --no-sandbox --disable-gpu --remote-debugging-port=9443 ~/projects'
  docker exec -d nuclear-editor socat TCP-LISTEN:9444,fork,reuseaddr TCP:127.0.0.1:9443   # apt-get install socat first
  ```

## After a change in the tree

`installer/install.sh` again: the user runs the installed binaries (`~/.local/bin/{nuclear,nuclear-lsp,nuc,nuclear-builder}`,
files in `~/.local/share/nuclearlang`). `cargo install` puts binaries in `~/.cargo/bin`, which is not on the user's
PATH. After a change to a service's code on Linux: `systemctl --user restart nuclear-chat`; its output: `journalctl --user -u nuclear-chat -n 50`.
