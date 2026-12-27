# The MCP server of NuclearLang

MCP is the **Model Context Protocol**: an AI client (Claude Code, Codex, Grok Build, Cursor, OpenCode, Gemini CLI,
Antigravity) starts a program and calls the tools it offers. `nuclear-mcp` is that program for NuclearLang, over
stdio. It is **Nuclear's manual, read on demand**: a model reads only what the step in front of it needs, plans
before it writes, and makes the product with the generators and the compiler.

Eight tools are always listed. Every other tool is in a **set** (`cli`, `generators`, `backend`, `run`, `research`,
`workspace`, `builder`, `teams`): `tool_finder` lists them, `tool_run` calls one.

`nuclear-mcp --informs` is the server of an agent that only informs (Nuclear Atlas): `tool_run` runs only what reads
and teaches, and the team tools that ask the user first.

## 1. Set up

The server comes with the AI services ([set them up](../../../../installer/docs/08-guides/ai-setup.md)), which add it
to every client they find. By hand:

```sh
claude mcp add --scope user nuclear -- nuclear-mcp   # Claude Code
codex mcp add nuclear -- nuclear-mcp                 # Codex
agy mcp add nuclear nuclear-mcp                      # Antigravity
```

Cursor reads `~/.cursor/mcp.json` and Gemini CLI `~/.gemini/settings.json` (`mcpServers`), OpenCode
`~/.config/opencode/opencode.json` (`mcp`):

```json
{ "mcpServers": { "nuclear": { "command": "nuclear-mcp" } } }
```

```json
{ "mcp": { "nuclear": { "type": "local", "command": ["nuclear-mcp"], "enabled": true } } }
```

In VS Code, *Settings and integrations* (`Ctrl+Alt+S`) adds it to each client with a button. The server needs the
installed `nuclear` command; the sets `builder` and `teams` need `nuclear-builder`, which the set-up installs;
`research` needs the internet.

## 2. How a model works with it

1. **It asks once.** A request to build software that names no technology: in its first answer the model asks
   whether to use the whole NuclearLang ecosystem. One that names another technology: it does not. The yes (or a
   request that already asks for NuclearLang) covers the session: the model works to the end without asking again
   for a tool, a resource or a plan. `start_build` refuses until `user_chose_nuclear` is true.
2. **It plans.** `start_build(request, platforms, plan, user_chose_nuclear)` answers how to work, the architecture
   of each platform and the steps of the plan the model chose (`system`, `resource-db`, `resource-api`,
   `client-of-backend`, `screen`, `usecase`, `change`, `configuration`, `fix`, `refactor`, `migrate-project`,
   `tests`, `prototype`, `other`), and the signatures of the tools that plan uses. The tools that write a project
   refuse until then.
3. **It generates first**: `tool_run("project_new" | "gen_resource" | "gen_usecase" | "gen_screen" | "make", {...})`.
4. **It reads only the rules of what it writes**: `rules(platform, kinds)` before each kind; `manual(topic)` for the
   rest (`manual()` is the index of every page; a topic of `nuclear help` answers its sections first).
5. **It checks and tests after every change**: `check(project)`, `test(project)`; a backend end to end with
   `project_run` and `http_request`.

A real start (Antigravity, the request "a users CRUD backend and a mobile app"):

```text
nuclear_intro
start_build(plan = "system", platforms = ["backend", "mobile"], user_chose_nuclear = true)
tool_finder(set = "generators")
tool_run("workspace_create", {path, name})
rules("backend", ["config", "entity", "model", "usecase", "controller", "tests"])
tool_run("gen_resource", {project, component: "users", name: "User", fields: "name:string email:string ..."})
check(project) · test(project)
tool_run("project_run", {project}) · tool_run("http_request", {method: "POST", url: "http://127.0.0.1:8420/users", body})
```

**Only a loss is asked**: a delete, a run that undoes the files it wrote, a change of a database (`workspace_delete`,
`app_remove`, `spec_delete`, `spec_discard`, `run_retry`, `run_restart`, `team_delete`, `member_remove`,
`skills_delete`, `migrate`). The client asks the user (MCP elicitation); a client that cannot gets a preview and a `confirm` token, valid once for 5 minutes and for those exact arguments, which the model sends
back only on the user's yes.

## 3. The tools

### Always listed

| Tool | What it answers |
|---|---|
| `nuclear_intro` | What NuclearLang is, its capabilities and how to work with the server (also the resource `nuclear://intro`) |
| `start_build(request, platforms, plan, user_chose_nuclear)` | How to work, the architecture of each platform and the plan's steps |
| `tool_finder(set, tool)` | Every set and its tools; a set's tools with their parameters; one tool whole (`tool` alone finds it in any set) |
| `tool_run(tool, args)` | Runs a tool of a set: one object `{tool, args}`, the tool's parameters by name in `args`; a refused call answers the tool's parameters; a tool always listed named here answers as if called directly |
| `manual(topic, section)` | A page of the manual (by its id, or its name alone); a topic of `nuclear help`, its sections first |
| `rules(platform, kinds)` | The rules of only those kinds; an unknown kind answers the platform's kinds |
| `check(project, code, target)` | The errors of a project or of a piece of Nuclear, each with its fix; `ok` when none |
| `test(project, integration, device)` | `{ok, passed, failed, failed_tests (each with its Expected, Actual, Which), failures (`file.nuc:line`), hint, output (only when no failed test could be read)}`; `integration`: a mobile app's `integration_test/` on `device` (`devices_list`), its backend running |

### `cli`: the compiler and the command line

| Tool | What it does |
|---|---|
| `build_code(code, target)` | What a piece of Nuclear becomes in a platform's or a dialect's language |
| `fmt(code, project)` | A piece of Nuclear in the canonical layout; with `project`, every `.nuc` file of the project |
| `fix(project)` | Applies every exact fix of a project's errors, then says what is left |
| `defs_show(name, dialect, project)`, `defs_search(text, dialect)` | A declaration of the type definitions; the declarations and members whose name holds a text (`byIcon`: `CommonFinders.byIcon`) |
| `kind_help(word, target)` | The documentation of a kind, a decorator or a header word |
| `explain(project, output)` | A run-time error or a test's output at its `.nuc` lines |
| `env(project, action, name, value, env, local)` | The environments of a project and their values (a secret's value is never set here) |
| `run_log(project, lines)`, `monitor(project)` | The tail of the run log; what the app is doing and where it is slow |
| `project_cmd(project, command, target)` | `build`, `install`, `analyze`, `doctor`, `clean`, `repair`; target: with `build` of a mobile app, the release (`apk`, `appbundle`, `ios`) |

### `generators`: what writes a project (after `start_build`)

| Tool | What it does |
|---|---|
| `project_new(folder, name, platform, dialect, backend)` | A new project of a platform in `folder/name` (the project's own folder given as `folder` is taken as its parent; a missing folder is made); a mobile app with `backend` (its backend's folder: absolute, or relative to `folder` or to the new app) gets its contract and the connection at its port, and answers their signatures |
| `gen_inspect(project)` | The project's platform, dialect, components and their declarations, its generators |
| `gen_component(project, component)` | A component with its facade |
| `gen_resource(project, component, name, from_json, from_spec, fields, source, path, actions, screen, plural, dry_run)` | The finished code of a resource, with its tests; `fields` take rules (`email:string@email@unique`); `source: "contract"` writes a mobile app's client of its backend (use cases, screen, form, events, tests, integration test). It answers the signatures it wrote |
| `gen_connection(project, component)` | A mobile app's settings screen: the backend's address, changed and tested |
| `docs_update(project, about)` | The README, the architecture's map and the workspace's README written from the code (between markers) |
| `gen_usecase(project, component, name, calls, route, dry_run)` | A use case wired into its component (and its route) |
| `gen_screen(project, component, screen, route)` | A screen with its state manager and state model |
| `make(project, kind, name, component, screen, route)` | The smallest file of any kind of the platform at its place; `component` only for a kind of a component, `route` for a screen or a page |
| `api_inspect(url, project, component, name)` | The shape of a public API's JSON, and the files `gen_resource` would write |
| `contracts_update(project)` | The contracts of an app's backends fetched again; it answers their signatures |
| `install_dependency(project, packages, module)`, `remove_dependency(project, packages)` | Packages of the target added (with type definitions) or taken out |

### `backend`

| Tool | What it does |
|---|---|
| `migrate(project, action, message, to, confirm, fake, transaction, rename)` | The migrations of the database; a change asks first |
| `mcp_inspect(project)` | The MCP servers a backend declares, where each is served and what it does |

### `run`: the app running

| Tool | What it does |
|---|---|
| `project_run(project, monitor, device, env)` | Starts the app in the background and answers where it serves or why it failed |
| `project_stop(project)` | Stops it |
| `devices_list(project)` | The devices a mobile app can run on |
| `http_request(method, url, body, headers)` | A request to an app on this machine (loopback only): `{request, status, body}`, the body as JSON when it is; the end-to-end test of a backend |

### `research`

| Tool | What it does |
|---|---|
| `web_search(query, pages)`, `web_read(url)` | The internet, as untrusted text without code blocks |
| `migration_inspect(folder)` | The inventory of a project of another technology to rewrite in Nuclear |

### `workspace`: the user's projects (a delete asks first)

`projects_list`, `workspace_create(path, name, description)`, `workspace_show(workspace)`,
`workspace_edit(workspace, name, description)`, `workspace_delete(workspace, delete_folders)`,
`app_add(workspace, app, platform, dialect, existing)` (existing: a project already in the folder), `app_rename(workspace, app, new_name)`,
`app_remove(workspace, app, delete_folder)`. A folder is deleted only when its argument says so.

### `builder`: Nuclear Builder's specs, runs and checks (what deletes or undoes asks first)

Specs: `spec_create`, `spec_list`, `spec_show`, `spec_edit`, `spec_move`, `spec_migrate`, `spec_delete`,
`spec_accept`, `spec_discard`. Runs: `run_start`, `runs`, `run_file`, `run_journal`, `run_answer`, `run_resume`,
`run_retry`, `run_restart`, `run_stop`. QA's checks: `checks`, `check_switch`, `check_add`, `check_mark`. The line
and the reports: `line_show`, `line_set`, `ci_export`, `connections_check`, `metrics` (with no `view`, every report
in a few lines; a `view` gives that report whole).

### `teams`: the teams, their members and their skills (a delete asks first)

`team_list`, `team_show`, `team_create`, `team_edit`, `team_delete`, `team_duplicate`, `team_default`,
`team_export`, `team_import`, `team_logo`, `team_suggest`, `team_name_suggest`, `team_runnable`, `team_roster`,
`team_temperaments`; `member_add`, `member_edit`, `member_remove`, `skills_set`; `skills_list`, `skills_show`,
`skills_clone`, `skills_create`, `skills_update`, `skills_delete`; `agents_list`, `models_list`.

The long lists answer a summary first and the detail on request: `skills_list` gives each skill with the start of
its description (`skills_show(id)`: the skill whole), `team_temperaments` each one's name and description
(`team_temperaments(id)`: its voice and look), `models_list` each provider's model ids (`models_list(provider)`:
that provider's models whole).

## 4. What the editor does and this server does not

Each row is a screen of the editor and what of it a model reaches through `nuclear-mcp`. What it cannot do, the model
says so and tells the user where it is done. The members of a team in Nuclear Chat also have Nuclear Builder's own
server (`nuclear-builder mcp`). **By design** marks what never becomes a tool: a secret, money, the machine.

| Screen of the editor | Through `nuclear-mcp` | Not through it: where |
|---|---|---|
| The workspace strip: create, rename, describe, add / rename / remove an app | `workspace_*`, `app_*` | open a workspace in the editor, the recent list |
| A project's actions: Run, Device, Build, Test, Check | `project_run`, `project_stop`, `devices_list`, `project_cmd`, `test`, `check`, `run_log` | debug and hot reload: the editor's buttons, which the page `manual("editor")` tells the model |
| The file tree: *Make* a part | `make`, `gen_*`; files with the client's own tools | — |
| A backend's scripts | — | the explorer's Nuclear Scripts view, Run Task |
| HTTP Connections: a request sent, contracts updated | `http_request`, `contracts_update`, `api_inspect` | the saved requests and their environments |
| MCP servers of a backend | `mcp_inspect` | their tools, resources and prompts called: HTTP Connections |
| Environments | `env` | a secret's value: `nuclear env set NAME --secret` (**by design**) |
| Nuclear Monitor | `monitor` | — |
| Builder: specs, runs, QA's checks, the line, the CI file, reports | the set `builder` | a paid provider's spending: confirmed twice in the editor (**by design**) |
| The company screen: teams, members, skills, agents and models | the set `teams` | the portrait: the member's card |
| Nuclear Chat and Atlas | — | the chat (`Ctrl+Alt+A`) |
| API keys, settings, the AI set-up, updates | — | the settings page, `nuclear update` (**by design**) |

## 5. When a tool fails

| The tool answers | What to do |
|---|---|
| `... writes the project: call start_build first` | call `start_build` with the request and its plan, then the tool again |
| `ask the user once whether to use NuclearLang` | ask; call `start_build` with `user_chose_nuclear: true` only on their yes |
| `no tool '<name>': tool_finder lists them` | `tool_finder()` names every set and its tools |
| `<tool> does the work: this agent only informs` | the server runs with `--informs`: say who does the work (a team's tech lead) |
| `... is not inside a Synapsis project (no config.nuc)` | give the project's folder: `project_new` creates one |
| `error: ...` and `its parameters: <tool>(...)` | the arguments did not match the tool: call it again with those names |
| `'<command>' is not allowed here` | `project_cmd` runs only its commands; a database's migrations are `migrate` |
| `no run log yet in ...` | the app never ran in that project: `project_run` it once |
| `{"declined": …}` | the user said no: nothing changed; ask what to do instead |
| `{"preview": …, "confirm": …}` | the client cannot ask: show the preview to the user, then call again with `confirm` only on their yes |
| `the confirm token is unknown, expired or used` / `for another change` | nothing changed: call the tool again without `confirm` for a new preview |
| `no page or topic '<x>'` | `manual()` lists the pages; `nuclear help atlas`, the topics |
| a generator refuses | its message says what is missing: [when a generator refuses](../../../../nuclear-synapsis-framework/docs/08-guides/generators.md#4-when-a-generator-refuses) |
