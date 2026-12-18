---
status: accepted
date: 2026-12-17
deciders: Julian Molina
---
# ADR-platform-0018: NuclearLang is 100% standalone: every version carries its own runtimes and assets

## Context and problem
A version of NuclearLang was not one thing. Its archive carried the compiler, but a project ran on whatever the
machine had: the Node.js of the PATH, else the newest LTS of that day from nodejs.org; a Python "3.13" of whatever
patch existed when the archive was built; an embeddings model downloaded from Hugging Face with no revision. The same
version behaved differently on two machines, and stopped working when somebody else moved a file. The user's rule:
the installer always has, or downloads from the official repository, its own interpreters and assets, in a closed
environment tied strictly to each version.

## Decision
1. **A version names the exact build of everything it runs.** `installer/release/runtimes.lock` has the version, the
   address and the SHA-256 of Python and Node.js for each system. Changing one is a change of the release. "The
   latest" of anything is never resolved on the user's machine.
2. **They come from the official release.** Python and Node.js are inside the version's archive
   (`<installation>/toolchains/`), on every system; the embeddings model and the vectors are files of the same
   release, checked by SHA-256.
3. **Closed.** An installed `nuclear` never uses the Python or the Node.js of the PATH: without its own it stops and
   says how to repair the installation. The variables that would bring the machine's packages in (`PYTHONPATH`,
   `NODE_PATH`...) are taken away, the services run isolated (`python -I`), and the runtimes are sealed
   (ADR-platform-0016). On Linux Node.js finds the C++ libraries it loads beside it.
4. **The user's explicit word still counts**: `NUCLEAR_PYTHON` and `NUCLEAR_NODE` name another executable. Nothing
   is found by chance. The source tree, which is not an installation, uses the machine's.
5. **Flutter is suggested, never imposed** (the user, 2026-12-17). It is about 2 GB and only mobile needs it, so it is
   not in the archive. When no supported version is on the machine the installer suggests it, and installs it only
   after a yes. Each version of Flutter that NuclearLang supports has its own tag in `runtimes.lock`, and only those:
   the first is the one installed, in `<installation>-flutter/<version>`, and the list is compiled into `nuclear`. The
   user's own Flutter and PATH are never touched. An unsupported Flutter still runs, with a warning, so that an update
   stops nobody's work.

## Options considered
1. Download each runtime in a step of the installer: one more download, check and resume in two installers, and an
   installation that can be left without it.
2. Inside the version's archive (chosen): one file, one checksum, the same on the six systems.
3. One Python for the services and the projects: smaller, but a project would see the services' packages.

## Consequences
- Positive: the same version runs the same everywhere; a machine with nothing installed runs `fastapi`, `nestjs` and
  `react` projects; Windows and an Intel Mac too, which had no Node.js of ours.
- Negative: the archive grows from about 9 MB to about 100 MB, and the installation by about 290 MB.
- A new Python or Node.js, a security fix included, needs a release.
- What is still outside: [spec 027](../04-specs/027-standalone/tasks.md).

## References
- Amends ADR-installer-0003 (the services' Python is the lock's) and ADR-graph-0003 (where the model comes from);
  replaces ADR-cli-0004 for Python and Node.js.
