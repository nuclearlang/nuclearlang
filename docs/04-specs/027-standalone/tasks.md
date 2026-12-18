---
status: in-progress
owner: Julian Molina
updated: 2026-12-17
related: [requirements.md]
---
# Spec 027: tasks

## Phase 1: the runtimes (done 2026-12-17, not released)

- [x] T1.1 `runtimes.lock` and `runtimes.sh`; `stage.sh` puts both in every installation, `ai-runtime.sh` takes the
      same Python.
- [x] T1.2 `nuclear` uses only its own; `nuclear setup node|python` says which, and installs nothing.
- [x] T1.3 The seal covers `toolchains/` (compared by `nuclear doctor`, not by every build).
- [x] T1.4 The editor and the installers' summaries say that they come with the version.

## Phase 2: the embeddings model

- [x] T2.1 The graph takes its model from the release, by SHA-256; the same revision at its source when the release
      does not have it yet.
- [ ] T2.2 The first release that publishes it (`nuclearlang-model-*`, with Gemma's notice). The user accepts first
      that the project redistributes the model under Gemma's terms.

## Phase 3: Flutter (done 2026-12-17, not released)

- [x] T3.1 The supported versions, each with its tag and the SHA-256 of every system, in `runtimes.lock` (3.47.8, 3.47.9:
      an app made, built, tested and analyzed, and the mobile runtime's tests, with each).
- [x] T3.2 `nuclear setup flutter` installs the first one, in a folder of its own; a cut download goes on.
- [x] T3.3 Both installers suggest it when no supported version is there, and install it only after a yes.
- [x] T3.4 `nuclear doctor` and the editor say an unsupported version; the CI Nuclear Builder writes installs the
      supported one.
- [ ] T3.5 Try it on macOS and Windows. Linux aarch64 has no build of Flutter's.

## Phase 4: the packages of a project

- [ ] T4.1 `nuclear install` still asks PyPI, npm and pub.dev for the libraries of a project (FastAPI, NestJS, React).
      To decide: the packages a new project needs, carried by the version as a local store, so it installs offline.

## Not ours to carry

- `git`, a browser, Docker, Xcode, the Android SDK: the system's or under licences that do not allow it.
- Alpine (musl): the runtimes are built for glibc 2.28 or newer; `nuclear` itself runs there.

## Untested

- macOS, Windows and Linux aarch64: the archives of those systems have not been built yet with the runtimes.
