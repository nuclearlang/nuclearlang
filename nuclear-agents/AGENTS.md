# The agents

The software factory's roles and the library of skills and agents: the texts every provider's agent and model reads
when it plays a member of a team in Nuclear Builder. No program runs here; the local agents (the Nuclear Developer)
are archived with the Smart Graph in the branch `archive/smart-graph` (ADR-platform-0019).

The roles (spec 011, ADR-platform-0005) are [`roles/`](roles/README.md): one folder per role (`analyst`,
`architect`, `developer`, `qa`, `devops`) with its `role.md`, skills, templates, checks and roster, the one source
every provider reads (ADR-developer-0002), with each employee's gender, LinkedIn-like profile, face (painted on this
machine by a local image model, driven by `roles/faces.nuc`: ADR-developer-0003) and temperament (the compendium
`roles/temperaments.json`). Its checks are `roles/tests/` (each folder complete, the rosters, the faces and
temperaments: [`roles/README.md`](roles/README.md)).

The library of skills and agents (spec 011 requirement 34) is [`skills/`](skills/README.md) and `agents/`: a
`SKILL.md` per skill (Claude Code's format: domains such as payments or offline sync, technologies such as the
Synapsis backend, practices such as TDD) and an `agent.md` per agent a team member takes as their base. A team and a
member attach them, clone them and write their own in Nuclear Builder; these files are never changed by a team. Its
checks are `roles/tests/test_library.nuc` (the front matter, the Spanish, the sections, every command real) and
Nuclear Builder's `tests/test_skills.nuc` (each skill reaches every provider whole).

## Commands

```sh
cd nuclear-agents/roles
nuclear check . && nuclear build .     # the faces' generator and the checks → build/nuclear_roles
uv run --no-project --with pytest python -m pytest -q
```

## Rules

- Every text a model reads is a skill of a role or of the library: never a text inside a tool's code.
- A skill names only what an agent on a fresh machine has: the `nuclear` commands, `nuclear-builder` and the MCP
  server's tools (root rule 14).
- The decisions are [`docs/03-adr/`](docs/03-adr/README.md) (key `developer`).

## Related projects

| Need | Project |
|---|---|
| The tools a model calls to work with Nuclear | [`tools/mcp/`](../tools/mcp/AGENTS.md) |
| The Builder and Nuclear Atlas of the editors, `nuclear-builder` | [`extensions/`](../extensions/AGENTS.md) |
