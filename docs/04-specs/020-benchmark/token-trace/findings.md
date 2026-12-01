---
status: accepted
owner: Julian Molina
updated: 2026-12-01
related: [README.md, steps.md, method.md]
---
# Token trace: the findings

What made the four runs of [README.md](README.md) expensive, ranked by the tokens measured, with the project where
each fix belongs. Every number comes from the runs (step cost and carried tokens, defined in README §2). "Carried"
is what a result adds to all the later steps.

## The loop that wastes tokens

```mermaid
flowchart LR
    A["Agent needs to act"] --> K{"Knows the exact<br/>tool, arguments<br/>and order?"}
    K -- yes --> G["One generator call<br/>(the cheap path)"]
    K -- no --> D["Discover:<br/>search · nuclear_doc ·<br/>graph_strategy · cat"]
    D --> T["Try"]
    T -- error --> D
    T -- ok --> V["Verify by reading<br/>the files (shell)"]
    V --> A
    G --> A
    D -. "every result is re-read<br/>by every later step" .-> C(("context<br/>grows"))
    V -.-> C
    C -. "each step costs<br/>the whole context" .-> A
```

The cheap path exists: the backend of the main run came from one `generate_resource` call fed by `api_inspect`
(stage S4: 5 steps, 4.8 % of the run). Everything around it is the agent finding its way.

## F1. Orientation is read early, so it is re-read by every step

| Run | `nuclear_start` carried | `search` carried | `nuclear_brief` carried | `graph_strategy` carried | Orientation total | % of the run |
|---|--:|--:|--:|--:|--:|--:|
| main | 144 936 | 227 635 | — | 122 595 | 495 166 | 23.8 |
| exp1 | 87 330 | 134 446 | — | 62 120 | 283 896 | 27.5 |
| exp2 | 121 304 | 250 688 | 180 012 | 52 595 | 604 599 | 29.4 |
| exp3 | 115 335 | 151 323 | 165 792 | — | 432 450 | 25.1 |

`nuclear_start` returns ≈ 2 000 tokens (8 089 characters), `nuclear_brief` ≈ 3 200-3 500. Both are read in the
first steps, so every byte of them is paid 40-70 times. A quarter of every run is the orientation text being
re-read, not the orientation itself.

**Fix** (`tools/mcp`): a `nuclear_start` that is short and points (the rules and the cycle in a few hundred tokens,
the rest on demand); measure each answer of the server in tokens and give it a budget.

## F2. The agent does not know the tools' signatures (OpenCode code mode)

OpenCode 2 shows MCP servers by name only. Before calling a tool the agent either guesses its arguments or runs
`search`, which returns 1 100-1 700 tokens of signatures, often of unrelated tools (a search for `nuclear_run`
returned `runs`, `checks`... ). Measured:

- exp1: `workspace_show({folder})` and `graph_strategy({text})` failed (`Invalid arguments`), each followed by a
  `search`: 4 `search` calls, 134 446 carried.
- main: 3 `search` calls (227 635 carried, the most expensive results of the run), plus one step of shell commands
  written inside `execute` (`SyntaxError`).

The arguments that name the same thing differ between tools, so a guess from one tool is wrong for the next:
`workspace_create(path)`, `workspace_show(workspace)`, `app_add(workspace)`, `nuclear_check(path)`,
`nuclear_project(project)`, `graph_strategy(request)`.

**Fix** (`tools/mcp`): `nuclear_start` lists the exact signatures of the tools of the work cycle (a dozen lines);
one name for one thing across all tools (a folder is always the same argument name).

## F3. `graph_strategy` matches a word before the meaning

| Run | Request sent | Strategy answered | What the request was |
|---|---|---|---|
| exp1, exp2 | "...a backend REST API for a todo list ... stored in SQLite" | `strategy:configuration` ("it writes SQLite") | a project with one resource |
| main | "has un proyecto ... web, mobile y de backend que llame el api de rick and morty" | `strategy:resource-api` ("it says api") | a whole system (its own second choice: `strategy:system`) |

Each wrong plan costs one or two more `graph_strategy` calls and the plan's text carried to the end
(main: 3 calls, 122 595 carried; exp1: 4 calls, 62 120).

**Fix** (`nuclear-graph-storage`, the strategy classifier): a request that names several platforms or a project is
`strategy:system` before any keyword; a database's name inside a project request does not make it configuration.

## F4. Screens are written by hand, after many doc reads

No generator writes the screens of a resource read from a backend's contract, so the agent learns them from the
examples, one section per call:

- main: 9 `nuclear_doc` calls (`example/characters` section by section, `example/tasks_app`): 268 338 step cost,
  190 673 carried; then 3 `write` for web and 3 for mobile. Stages S6 + S7 (web and mobile screens) = 39.5 % of
  the run.
- exp3: 21 consecutive steps of brief, docs and examples (15 `nuclear_doc`): 589 990 tokens, 34 % of the run.

**Fix** (`tools/code_generator`): the list and detail screens of a contract's resource, for web and mobile, as one
generator call (what `generate_resource` already does for a backend); `nuclear_doc` able to return one example's
whole slice (the screen, its manager, its state) in one call.

## F5. Order traps: the tool said "error", not "do this first"

| Run, step | Call | Answer | Then |
|---|---|---|---|
| main 60 | `nuclear_project test` (backend) | `.venv/bin/python: No such file` | install, then test by hand: 3 more steps |
| main 66 | `nuclear_project test` (web) | `vitest: command not found` | install, test again: 2 more steps |
| main 53 | `generate_usecase` (mobile) | `CharactersRepository is not declared` | build (writes the contract), retry |
| main 30 | `nuclear_project contracts update` | `'contracts' is not allowed here` | `search`, then build |

C4 of README §4: 4 steps, 131 855 tokens; each failure also adds its follow-up steps.

**Fix** (`tools/cli` and `tools/mcp`): `nuclear test` on a project never installed installs it, or answers the one
command to run; a generator that needs the contract says "run `nuclear build` first"; the strategy
`client-of-backend` names the call that writes the contract through the MCP.

## F6. `nuclear install` means two different things

Backend and web: install the dependencies. Mobile (main, step 69): `flutter install`, "Installing mobile to
Linux... Uninstalling old version": it installs the app on a device. An agent that learns `install` on one platform
does something else on the next. This is a parity question of root rule 16, not only a token cost.

**To decide** (`tools/cli`, the platforms): one meaning of `install` on every platform.

## F7. Reading the generated files back with the shell

main: 13 shell steps of `ls`, `cat`, `find` over the project (391 714 tokens, 18.9 %); exp2: 23 shell steps
(860 335, 42 % of that run). The agent checks what the generators wrote because their answer lists file names, not
what to do next.

**Fix** (`tools/mcp`, generators): a generator's answer ends with what is left to write and where (the screen to
fill, the test to add), so reading the files is not the only way to know.

## F8. Two calls for each confirmed change

`workspace_create` and `app_add` answer a preview and a `confirm` code; the change happens on the second call.
main: 4 previews (workspace + 3 apps), 68 810 step cost. This is the consent the user asked for (the MCP's rule:
"every change of a workspace is asked to the user first"); it is listed so its price is known, not to remove it.

**Option** (`tools/mcp`): one preview for a workspace and all its apps, one confirmation.

## F9. Not Nuclear's, but measured

| Cost | Tokens (main) | Whose |
|---|--:|---|
| OpenCode's own prompt and tools, on each step | 647 944 | OpenCode |
| The machine's global plugins (caveman, rtk, ponytail), on each step | 150 516 | this configuration; a fresh machine does not pay it |
| `question` without a terminal (`opencode run` cannot ask) | 16 186 + 28 000 carried | OpenCode headless |
| Steps cached only to 1 920 tokens (21 of 74) | most of the 702 989 uncached | the provider of the free model |
| exp2: a file written to the literal path `/tmp/.../`, 9 steps looking for it | 323 290 | the model, provoked by the 100-character scratch path of this test |

## What to do first

Ranked by the tokens the main run would not have spent (step cost of the steps removed plus what they carried):

| # | Change | Project | Steps it removes (main) | Tokens, about |
|---|---|---|--:|--:|
| 1 | Screens of a contract's resource as a generator (F4) | `tools/code_generator` | 9 doc reads, 6 writes, part of C7 | 500 000-700 000 |
| 2 | Signatures in `nuclear_start`, one argument name per thing (F2) | `tools/mcp` | 4 (C1) | 300 000 |
| 3 | A short `nuclear_start` and a token budget per answer (F1) | `tools/mcp` | 0 (smaller results) | 100 000-140 000 |
| 4 | "Do this first" answers, `test` that installs (F5) | `tools/cli`, `tools/mcp` | 4-7 (C4 and their follow-ups) | 150 000-250 000 |
| 5 | `strategy:system` for multi-platform requests (F3) | `nuclear-graph-storage` | 2 | 100 000 |

The ranges overlap (a removed step also shortens the context of the later ones); they are orders of magnitude to
choose by, to be measured again with the same prompt after each change ([method.md](method.md)).
