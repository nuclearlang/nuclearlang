---
status: accepted
owner: Julian Molina
updated: 2026-12-01
related: [README.md, findings.md, steps.md, ../design.md]
---
# Token trace: how it was measured, and how to repeat it

## Set-up (2026-12-01)

| Piece | Value |
|---|---|
| Agent | OpenCode 2.4.1, `opencode run --format json --auto`, headless |
| Model | `opencode-go/beam-free` (free); the cheap fallback `opencode-go/qwen3.8-max` was not needed |
| Nuclear | the installed `nuclear` command and `nuclear-mcp`, from the user's OpenCode configuration |
| Folder | an empty folder with `git init` for each run; the main run chose its own, `/tmp/opencode/rick-morty` |
| Runs | one per prompt (main, exp1, exp3); exp2 repeats exp1's prompt to see the variance |

Prompts, sent once each with no follow-up:

- **main**: `has un proyecto en nuclear lang web, mobile y de backend que llame el api de rick and morty`
- **exp1, exp2**: "Using NuclearLang, create in this empty folder a backend REST API for a todo list: create a task,
  list tasks, mark a task done, delete a task, stored in SQLite. I approve in advance creating the workspace and the
  app in this folder; do not ask me, just proceed. Build it and run its tests until they pass, then tell me how to
  run it."
- **exp3**: the same frame for "a web app that lists the characters of the public Rick and Morty API with a detail
  screen for one character".

## What OpenCode records

`--format json` prints one event per line. Three matter:

```mermaid
flowchart LR
    SS["step_start"] --> TU["tool_use<br/>part.tool · state.input · state.output<br/>state.metadata.metadata.toolCalls<br/>(the MCP tools called inside execute)"]
    TU --> SF["step_finish<br/>part.tokens: input · output · reasoning<br/>cache.read · cache.write"]
    SF --> SS
```

- A **step** is the events between `step_start` and `step_finish`; `tokens` is what the provider billed for it.
- `input` is the uncached part; the context the model read is `input + cache.read + cache.write`.
- MCP tools run inside OpenCode's `execute` tool (JavaScript): the real tool names are in
  `state.metadata.metadata.toolCalls[].tool` (for example `nuclear.generate_resource`).

## The attribution

For step *i* of *n*: `ctx[i] = input + cache.read + cache.write`, `gen[i] = output + reasoning`.

- **Step cost** = `ctx[i] + gen[i]`. The sum over the steps is the run's total.
- **Added by step i** = `ctx[i+1] − ctx[i]`: its tool call and result and its text, as the provider counted them
  (exact, no estimate from characters).
- **Carried by step i** = `added[i] × (n − 1 − i)`: what that addition costs in all the later steps.
- Identity checked on all four runs, to the token: `Σ step cost = ctx[1] × n + Σ carried + Σ gen`.

The phase of a step is the phase of the tool it called (`nuclear_project` by its command: build and check, or
install, test and run). The reasons C1-C8 and W of README §4 were assigned by reading each of the 74 calls and
their answers.

## The base

`Reply only: hi`, one step, with `opencode run --standalone` (a private server: the background service ignores
configuration given by environment) and `XDG_CONFIG_HOME` pointing to a folder with:

| Configuration | Context of the step |
|---|--:|
| none (OpenCode alone) | 8 756 |
| only the `nuclear` MCP server | 9 249 |
| the user's (plugins, skills, commands, caveman and nuclear MCP servers) | 11 283 |

## Repeat it

```sh
mkdir run && cd run && git init -q
opencode run --format json --auto -m opencode-go/beam-free "<the prompt>" > run.jsonl
```

The table of steps, from the events (Python, no packages):

```python
import json
steps, cur = [], None
for line in open("run.jsonl"):
    e = json.loads(line); t, p = e["type"], e.get("part", {})
    if t == "step_start": cur = {"tools": []}
    elif t == "tool_use" and cur is not None:
        md = (p["state"].get("metadata") or {}).get("metadata") or {}
        names = [c["tool"] for c in md.get("toolCalls", [])] or [p["tool"]]
        cur["tools"].append((names, len(str(p["state"].get("output", "")))))
    elif t == "step_finish" and cur is not None:
        k = p["tokens"]; cur["ctx"] = k["input"] + k["cache"]["read"] + k["cache"]["write"]
        cur["gen"] = k["output"] + k.get("reasoning", 0); steps.append(cur); cur = None
n = len(steps)
for i, s in enumerate(steps):
    added = steps[i + 1]["ctx"] - s["ctx"] if i + 1 < n else 0
    print(i + 1, s["tools"], s["ctx"] + s["gen"], "carried", max(0, added) * (n - 1 - i))
print("total", sum(s["ctx"] + s["gen"] for s in steps))
```

A second turn of the same session (`opencode run -s <session id> "..."`) prints its own events: each turn is
measured the same way and the turns are added.

## Limits

- One model, the free one; one run per prompt (two for exp1's). exp1 and exp2 show the same prompt can cost
  double: compare changes with several runs of the same prompt, never one against one.
- OpenCode's code mode hides the MCP schemas and makes the agent search them (finding F2). An agent that loads the
  schemas up front (Claude Code) pays them in the base on every step instead: the split moves, the method holds.
- The provider's cache decides how much input is cached; Nuclear does not. The totals here count cached tokens
  as read tokens.
- The headless run cannot answer questions: the agent chose its own folder and approved its own previews.
- The benchmark (spec 020) records the same events for every run (design: "OpenCode with the session export");
  this trace is the way to read them.
