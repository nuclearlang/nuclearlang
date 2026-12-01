---
status: accepted
owner: Julian Molina
updated: 2026-12-01
related: [findings.md, steps.md, method.md, ../design.md, ../tasks.md]
---
# Token trace: where the tokens go when an agent makes a Nuclear project

A measurement, not a rule: which steps of an agent's work on a Nuclear project consume tokens, how many, and why.
Four real runs with OpenCode (free model `opencode-go/beam-free`, the installed `nuclear` MCP server). The main one
is the user's own prompt, sent as is:

> `has un proyecto en nuclear lang web, mobile y de backend que llame el api de rick and morty`

| What | Main run |
|---|---|
| The prompt itself | **≈ 20 tokens** |
| What the prompt cost in total | **2 077 060 tokens** |
| Turns (messages of the user) | 1 |
| Steps (calls to the model, "round trips") | **74** |
| Tool calls | 75 (6 failed) |
| Read by the model (input) | 2 065 421, of them 1 362 432 from cache (66 %) and 702 989 uncached |
| Written by the model (output + reasoning) | 11 639 (5 596 + 6 043): **0.56 %** of the total |
| Context at the first and at the last step | 11 300 → 42 583 |
| Wall time | 724 s |
| Result | 3 apps (backend `fastapi`, web `react`, mobile `flutter`), `nuclear check` clean on all three; backend 1 test, mobile 9 tests pass, web builds (no tests) |

Every step's row is in [steps.md](steps.md), the causes and the fixes in [findings.md](findings.md), how it was
measured and how to repeat it in [method.md](method.md).

## 1. The words: turn, step, tool call, context

- **Turn**: one message of the user and everything the agent does until it answers. The main run is one turn.
- **Step**: one call to the model. The agent sends the **whole context**, the model answers with text and usually
  one tool call. 74 steps = 74 calls billed.
- **Tool call**: what the model asks for in a step (`nuclear_doc`, `shell`, `write`...). Its result is appended to
  the context, so **every later step reads it again**.
- **Base**: what every step carries before any work: OpenCode's system prompt, its tool definitions, the user's
  global plugins and skills, the MCP servers' entry, the prompt.

```mermaid
sequenceDiagram
    participant U as User
    participant OC as OpenCode
    participant M as Model (beam-free)
    participant X as execute (code mode)
    participant N as nuclear MCP
    U->>OC: prompt (≈20 tokens)
    loop 74 steps
        OC->>M: the whole context: base 11 300 + history (grows to 42 583)
        M-->>OC: reasoning + text + one tool call (≈157 tokens on average)
        OC->>X: the tool call (JavaScript)
        X->>N: tools.nuclear.TOOL(args)
        N-->>X: result text
        X-->>OC: result appended to the history (re-read by every later step)
    end
    OC-->>U: final answer
```

## 2. The formula: where 2 077 060 comes from

A step costs the context it reads plus what it writes. Over the run, that splits exactly (to the token) into three
parts:

```
total = base × steps          +  Σ (tokens a step adds × steps after it)  +  Σ output and reasoning
      = 11 300 × 74           +  1 229 221                                +  11 639
      = 836 200 (40.3 %)      +  carried (59.2 %)                         +  generated (0.56 %)
      = 2 077 060
```

```mermaid
pie showData
    title Main run: 2 077 060 tokens
    "Base re-sent on each of the 74 steps" : 836200
    "Tool results and history re-read (carried)" : 1229221
    "Written by the model" : 11639
```

Two consequences drive everything else:

1. **The number of steps is the multiplier.** Total ≈ steps × average context (74 × 27 911 = 2.07 M). One avoided
   step saves the whole context of that moment (11 k at the start, 43 k at the end).
2. **A result read early costs the most.** `nuclear_start` returned ≈ 2 000 tokens at step 2; 72 steps re-read
   them: 144 936 tokens. The same text at step 70 would have cost 8 000.

The model's own writing is irrelevant (0.56 %): the tokens go to **re-reading**.

### The base, 11 300 tokens per step

Measured with `Reply only: hi` and a private OpenCode server (`--standalone`), turning parts off one at a time:

| Part of the base | Tokens per step | × 74 steps | Whose |
|---|--:|--:|---|
| OpenCode's system prompt and built-in tools | 8 756 | 647 944 | OpenCode |
| The user's global plugins, skills, commands (caveman, rtk, ponytail) and the caveman MCP | 2 034 | 150 516 | this machine's configuration |
| The `nuclear` MCP server (code mode lists it by name only) | 493 | 36 482 | Nuclear |
| The prompt and the session | ≈ 17 | ≈ 1 258 | the user |
| **Total** | **11 300** | **836 200** | |

OpenCode 2 calls MCP tools through one `execute` tool that runs JavaScript (`tools.nuclear.workspace_show(...)`):
the 120 tool schemas of the server are **not** in the base. The price is paid later: the agent must `search` the
catalog to learn a tool's signature (finding F3).

## 3. The flow of the main run, stage by stage

```mermaid
flowchart TD
    P["Prompt ≈20 tokens"] --> S1
    S1["S1 Start<br/>search, nuclear_start, graph_strategy<br/>3 steps · 39 625"] --> S2
    S2["S2 Ask the folder<br/>question fails: no terminal<br/>1 step · 16 186"] --> S3
    S3["S3 Workspace + 3 apps<br/>each one preview + confirm<br/>8 steps · 138 706"] --> S4
    S4["S4 Backend resource<br/>api_inspect, generate_resource ×2<br/>5 steps · 99 413"] --> S5
    S5["S5 Contracts + config<br/>strategy, cat config, docs, 4 edits<br/>16 steps · 392 617"] --> S6
    S6["S6 Web screens<br/>9 doc reads, generators, 3 writes<br/>16 steps · 478 785"] --> S7
    S7["S7 Mobile screens<br/>usecase before build fails, 3 writes<br/>10 steps · 341 414"] --> S8
    S8["S8 Install + tests<br/>test before install fails ×2<br/>11 steps · 400 341"] --> S9
    S9["S9 Run the backend<br/>3 steps · 127 074"] --> S10["S10 Answer<br/>1 step · 42 899"]
    style S6 fill:#f66,color:#fff
    style S8 fill:#f96
    style S5 fill:#f96
    style S7 fill:#fa6
```

| Stage | Steps | Tokens | % | Context at start → end |
|---|--:|--:|--:|---|
| S1 Start | 3 | 39 625 | 1.9 | 11 300 → 15 003 |
| S2 Ask the folder | 1 | 16 186 | 0.8 | 15 840 |
| S3 Workspace + 3 apps | 8 | 138 706 | 6.7 | 16 240 → 17 980 |
| S4 Backend resource | 5 | 99 413 | 4.8 | 18 203 → 21 198 |
| S5 Contracts + config | 16 | 392 617 | 18.9 | 21 271 → 26 543 |
| S6 Web screens | 16 | 478 785 | **23.1** | 26 683 → 32 329 |
| S7 Mobile screens | 10 | 341 414 | 16.4 | 32 397 → 35 207 |
| S8 Install + tests | 11 | 400 341 | 19.3 | 35 275 → 37 361 |
| S9 Run the backend | 3 | 127 074 | 6.1 | 41 556 → 42 508 |
| S10 Answer | 1 | 42 899 | 2.1 | 42 583 |
| **Total** | **74** | **2 077 060** | 100 | |

The backend, made by one generator from the API's real answer, cost 5 % of the run. The screens of web and mobile,
which no generator writes, cost 40 %.

### The cost of each step

Each bar is one call to the model: it rises because the context only grows.

```mermaid
xychart-beta
    title "Main run: tokens of each of the 74 steps"
    x-axis "step" 1 --> 74
    y-axis "tokens" 0 --> 45000
    bar [11403,13041,15181,16186,16499,16878,17043,17278,17430,17663,17838,18077,18309,18585,20244,21018,21257,21442,21938,22054,22556,22843,24311,24427,24807,25401,25563,25700,25980,26130,26347,26501,26617,26958,27698,28241,28759,29046,29158,29243,29439,29733,30439,30746,31026,31749,31909,32258,32383,32520,33076,33643,33846,34039,34404,34648,34840,35137,35261,35358,35607,35770,35893,36270,36410,36521,36678,37082,37319,37433,42154,42362,42558,42899]
```

## 4. Why each step happened

Each of the 74 steps sorted by its reason. "Step cost" is a partition (it adds up to the total); "carried" is what
the step's result added to all the later steps (already inside their cost; it measures how much a step makes the
rest more expensive).

| # | Reason for the step | Steps | Step cost | % | Carried into later steps |
|---|---|--:|--:|--:|--:|
| W | **Productive work**: generators, `.nuc` written, check, build, tests, answer | 33 | 995 579 | 47.9 | 232 204 |
| C7 | Exploring files with the shell (`ls`, `cat`, `find`) | 13 | 391 714 | 18.9 | 127 257 |
| C6 | Reading docs and examples (`nuclear_doc`, 9 calls) | 9 | 268 338 | 12.9 | 190 673 |
| C4 | Wrong order, then the retry (test before install ×2, usecase before build, `contracts` refused) | 4 | 131 855 | 6.3 | 16 450 |
| C1 | Learning tool signatures (`search`, malformed code) | 4 | 78 273 | 3.8 | 236 545 |
| C8 | Mandatory start (`nuclear_start`, `graph_strategy` ×3) | 4 | 76 622 | 3.7 | 267 531 |
| C2 | Two-call confirmations (preview, then `confirm`) | 4 | 68 810 | 3.3 | 71 074 |
| C5 | `dry_run` preview before the real generator | 2 | 49 683 | 2.4 | 59 487 |
| C3 | Asking the user without a terminal (`question` fails) | 1 | 16 186 | 0.8 | 28 000 |
| | **Total** | **74** | **2 077 060** | 100 | |

**Half the tokens (52 %) went to finding the way, not to making the project.** The orientation steps are few but
early, so their results are the most re-read: C1 + C8 (8 steps, 7.5 % of the step cost) carry 504 076 tokens into
the rest of the run.

### By tool

| Tool | Steps | Step cost | Its results re-read later |
|---|--:|--:|--:|
| `shell` | 16 | 513 044 | 128 918 |
| `nuclear_project` (build, install, test) | 11 | 367 265 | 61 831 |
| `nuclear_doc` | 9 | 268 338 | 190 673 |
| `write` (`.nuc` by hand) | 4 | 134 144 | 20 758 |
| `generate_usecase` | 4 | 127 666 | 28 284 |
| `app_add` | 6 | 105 329 | 81 795 |
| `edit` | 4 | 102 644 | 40 384 |
| `nuclear_check` | 3 | 88 901 | 6 881 |
| `graph_strategy` | 3 | 63 581 | 122 595 |
| `generate_component` | 2 | 62 801 | 7 330 |
| `search` (OpenCode's catalog of MCP tools) | 3 | 56 335 | **227 635** |
| `generate_resource` | 2 | 41 262 | 67 323 |
| `workspace_create` | 2 | 33 377 | 47 657 |
| `nuclear_start` | 1 | 13 041 | **144 936** |
| `api_inspect`, `question`, malformed code, final answer | 4 | 99 332 | 52 221 |

## 5. The four runs side by side

| Run | Request | Steps | Tool calls (failed) | Total tokens | Base × steps | Carried | Generated | From cache | Last context | Wall |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| **main** | web + mobile + backend over the Rick and Morty API | 74 | 75 (6) | **2 077 060** | 836 200 | 1 229 221 | 11 639 | 66 % | 42 583 | 724 s |
| exp1 | backend: todo list in SQLite | 42 | 41 (4) | 1 032 226 | 476 994 | 547 245 | 7 987 | 62 % | 35 949 | 264 s |
| exp2 | the same prompt as exp1 | 61 | 60 (3) | 2 055 012 | 692 777 | 1 351 682 | 10 553 | 68 % | 49 171 | 748 s |
| exp3 | web: characters list + detail | 56 | 57 (3) | 1 721 454 | 636 384 | 1 076 051 | 9 019 | 76 % | 44 749 | 313 s |

- **The same prompt cost 1.03 M once and 2.06 M the next time** (exp1, exp2): one lost file sent exp2 into a
  9-step loop (323 290 tokens) and a usecase into 8 more (306 715). Variance comes from loops, not from the task.
- **A two-screen web app (exp3) cost 1.7 times the todo backend of exp1**: 21 consecutive steps (12-32) of reading
  the brief, docs and examples, with two `api_inspect` (589 990 tokens, 34 % of the run), before it wrote one
  `.nuc` file and edited another.
- In every run the model wrote less than 0.6 % of the tokens; the base was 34-46 %.

The causes, ranked by the tokens they cost, and the project each fix belongs to: [findings.md](findings.md).
