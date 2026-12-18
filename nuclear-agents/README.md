# The agents

The software factory's roles and a library of skills and agents ready to use, read by every AI provider that plays
a member of a team in [Nuclear Builder](../extensions/tools/nuclear-builder/README.md).

## Why

- One source per role: what an analyst, an architect, a developer, a QA or a DevOps is for, what it delivers and what
  it never does, the same for Claude, Codex, Gemini or a local model.
- Skills an agent reads only when it needs them, instead of one long prompt.

## What is here

- [`roles/`](roles/README.md): Analyst, Architect, Developer, QA and DevOps, each a folder with its skills,
  templates, checks and a roster of 40 employees to hire, with painted faces and temperaments.
- [`skills/`](skills/README.md) and `agents/`: payments, bank accounts, authentication, offline sync, the Synapsis
  backend, mobile and web, TDD, an OWASP review… as `SKILL.md` files any agent reads, and five `agent.md` (backend,
  mobile and web engineers, a QA security tester, a tech writer). A team in Nuclear Builder picks them, previews them,
  clones and changes them, or writes its own.

## Read next

- [Nuclear Builder](../extensions/tools/nuclear-builder/README.md) · [Nuclear Atlas](../extensions/tools/nuclear-atlas/README.md)
- [The decisions](docs/03-adr/README.md)
- [AGENTS.md](AGENTS.md) to change a role or a skill
