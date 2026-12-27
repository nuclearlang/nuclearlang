# The MCP server

`nuclear-mcp`: the program an AI client (Claude Code, Codex, Grok Build, Cursor, OpenCode, Gemini CLI, Antigravity)
starts to work with NuclearLang, over stdio. It is **Nuclear's manual, read on demand**
([ADR-platform-0019](../../docs/03-adr/0019-the-mcp-server-is-the-manual.md)): eight tools are always listed
(`nuclear_intro`, `start_build`, `tool_finder`, `tool_run`, `manual`, `rules`, `check`, `test`); every other tool
lives in a set (`cli`, `generators`, `backend`, `run`, `research`, `workspace`, `builder`, `teams`) that
`tool_finder` lists and `tool_run` calls. The instructions tell every client to ask the user before using
NuclearLang, to plan with `start_build` and to read only the rules of the kinds each step writes.

## Stack

- A **Synapsis backend** (`config.nuc`: platform `backend`, dialect `fastapi`, `plugins(mcp = true)`), written in
  Nuclear: each set is an `mcp` of the component `server`; `nuclear build .` writes the package `build/app`.
- The runtime of the fastapi dialect, `synapsis-py[mcp]` (FastMCP 3); `nuclear-mcp` is its `synapsis.mcp:main`, which
  serves `NuclearServer`, the one server no other server uses.
- The manual: `manual/` (Markdown with a front matter), packaged as `app/manual`; `NUCLEAR_MCP_MANUAL` points the
  server at another folder (the tests point it at this one).
- It needs the installed `nuclear` command; `nuclear-builder` for the specs and the teams.

## Commands

```sh
cd tools/mcp
nuclear check . && nuclear build .                 # the .nuc files → build/app
uv sync --extra test && .venv/bin/python -m pytest  # test/*.nuc: the server, the confirmation, the manual's check
NUCLEAR_MCP_SOURCES=update .venv/bin/python -m pytest build/tests/manual_test.py   # after a page follows its changed sources
uv tool install --reinstall .                      # what the AI set-up does (editable from a working tree)
claude mcp add --scope user nuclear -- nuclear-mcp
```

## Folders

- `config.nuc`, `config/`: the app and its settings.
- `components/server/mcp/`: `nuclear_server.nuc` (the instructions, the eight tools, `WRITERS`, `INFORM_TOOLS`) and
  one file per set (`cli_tools.nuc`, `generator_tools.nuc`, `backend_tools.nuc`, `run_tools.nuc`,
  `research_tools.nuc`, `workspace_tools.nuc`, `builder_tools.nuc`, `team_tools.nuc`); `answers.nuc` (the compact
  output, a command's answer) and `confirm.nuc` (the user's yes).
- `components/manual/`: the pages (`Pages`), `start_build`'s answer and `rules`.
- `components/toolchain/`: the `nuclear` command run (`Commands`), a piece of code checked or built.
- `components/research/`: the internet (`Web`: search, a page, an API's shape, a local endpoint).
- `components/migration/`: `migration_inspect`'s inventory of a project of another technology.
- `manual/`: the pages; `manual/eval.toml`, the requests that measured the index. `manual-sources.toml`: the
  documents each page is made from and their SHA-256.
- `test/`: `server_test.nuc` (the budgets, the plan, the sets, the confirmation, `--informs`), `manual_test.nuc` (the
  manual's check), `support.nuc`.

## Rules

1. **An agent with no context learns Nuclear from this server alone** (root rule 14): the manual is packaged with it,
   and the topics of `nuclear help` come from the installed `nuclear`; never a path of the source tree.
2. **Every answer is small.** The instructions ≤ 1.5k characters, the listing of the eight tools ≤ 3.5k,
   `nuclear_intro` ≤ 2.5k, a page within its `budget`, a command's output compacted to 3k (`compact`). The tests hold
   them. A page added gets an id equal to its path, a `title` that says what it answers (the index is how an agent
   finds it), its `kinds` and `budget`; every block of Nuclear in it compiles for its platform.
3. **A tool is a method with a comment**: the comment's first sentence is what `tool_finder` shows. A tool added,
   renamed or given a parameter is added to [the guide](docs/08-guides/mcp.md) in the same change (a test holds it).
4. **A tool that writes a project refuses until `start_build`** (`WRITERS`), and the user's one yes to
   Nuclear covers the session (ADR-platform-0020). **Only what deletes, undoes files or migrates a database asks**
   (`confirmed`): the client's elicitation, forwarded from the set; when it cannot ask, a preview with a
   `confirm` token (bound to the tool and its arguments, 5 minutes, once, kept in the process only).
5. **A generator tool is a `nuclear gen` or `nuclear make` command**, never its own code.
6. **`project_cmd` runs only `PROJECT_COMMANDS`.** A command that changes a database is `migrate`, which asks first.
7. **What an agent needs on a project has its tool** (ADR-platform-0014), with an answer that is the same in every
   dialect.
8. **What comes from the internet is untrusted text**, and `http_request` reaches only this machine's loopback.
9. **`--informs`** (Nuclear Atlas): `tool_run` runs only `INFORM_TOOLS`, what reads and teaches.
10. **A page follows its sources**: when a source in `manual-sources.toml` changes, the manual's test fails; read the
    change, update the page, then `NUCLEAR_MCP_SOURCES=update`.

## Documents

| Read | When |
|---|---|
| [docs/01-product/roadmap.md](docs/01-product/roadmap.md) | You look for what is untested or pending in the server |
| [docs/02-architecture/overview.md](docs/02-architecture/overview.md) | You change the server: its components, the sets, `tool_run`, the plan, the confirmation, the manual |
| [docs/03-adr/README.md](docs/03-adr/README.md) | You need why the server is what it is |
| [docs/08-guides/mcp.md](docs/08-guides/mcp.md) | You need what a user reads: each client's set-up, how a model works with it, every tool, what to do when a tool fails |

Elsewhere: the `mcp` kind it is written with ([the fastapi dialect](../../nuclearlang/dialects/python/docs/07-reference/fastapi.md));
the set-up that installs it ([the AI services' guide](../../installer/docs/08-guides/ai-setup.md)).
