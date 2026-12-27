---
status: accepted
date: 2026-12-27
deciders: Julian Molina
---
# ADR-0020: The agent asks once, in the first prompt, and then works to the end

## Context and problem
The MCP server asked before every change: whether to use Nuclear, the inventory of a build, and each workspace, app,
spec, run, team or skill made or edited. An agent stopped many times in one request for a yes the user had already
given, and a client that cannot ask needed two calls for each change.

## Decision
1. **One question a session.** The agent asks once, in its first answer, whether to use the whole NuclearLang
   ecosystem. The user's yes (or their own request for Nuclear) covers every tool and resource of the session.
2. **A build needs a plan, not an approval.** The tools that write refuse until `start_build`; the inventory is a
   checklist the agent shows and closes with evidence.
3. **Only a loss is asked**: what deletes (a workspace, an app, a spec or its draft, a team, a member, a skill), what
   undoes written files (a run started again) and what changes a database (`migrate`). The way of asking does not
   change: the client's elicitation, or a preview with a token.
4. A paid provider's spending is confirmed in the editor, as before.

## Options considered
1. Ask per kind of change: the same interruptions, fewer.
2. Ask nothing at all: a delete the user did not mean cannot be undone.

## Consequences
- Positive: a request runs from the first yes to its evidence without stopping.
- Negative: a workspace, a spec or a team made by mistake is removed by hand or by its own tool.

## References
- Amends: ADR-platform-0019 (point 4).
