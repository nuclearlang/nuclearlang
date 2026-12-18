---
status: in-progress
owner: Julian Molina
updated: 2026-12-17
related: [../../03-adr/0018-nuclear-is-standalone.md, tasks.md]
---
# Spec 027: NuclearLang, 100% standalone

The rule is [ADR-platform-0018](../../03-adr/0018-nuclear-is-standalone.md). What it must give:

1. On a machine with no Python, no Node.js, no compiler and no library beyond the system's C library, the one-line
   installer leaves a NuclearLang that makes, builds, tests and runs a project of each platform.
2. Two installations of one version run the same bytes: the compiler, the runtimes, the model.
3. Everything the installer and the set-up download comes from the release of that version.
4. A Python or a Node.js of the machine, older, newer or broken, changes nothing.
5. An update replaces everything together; the projects made before keep working.
