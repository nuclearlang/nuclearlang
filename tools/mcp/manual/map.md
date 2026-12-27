---
id: map
title: "The map: what Nuclear does, where, and what it does not"
budget: 3600
---
# The map

All you need about Nuclear is in this server. Never read the installation (`~/.local/share/nuclearlang`), `build/`,
the runtimes' or the generators' sources, or the web to learn Nuclear: a fact missing here is a limit of Nuclear,
reported to the user with what you looked for. Your project's own files are yours to read (`contracts/`, what a
generator wrote); `build/` is not.

| You need | Where |
|---|---|
| What Nuclear is; the plan of a request | `nuclear_intro`; `start_build` |
| The syntax | `manual("lang")`, `manual("lang-results")` |
| Run a few lines with no project | `nuc`: `manual("interpreter")` |
| A platform's layout and kinds | `manual("arch/<platform>")`; a project's: `gen_inspect {project}` |
| How to write a kind | `rules(platform, [kinds])` |
| A class of the target or the runtime (a widget, `Popups`, `ThemeData`, `Icons.x`) | `defs_show {name, dialect}`, `defs_search {text, dialect}` |
| One word (a kind, a decorator) | `kind_help {word, target}` |
| A project, component, resource, use case, screen, any file | `project_new`, `gen_component`, `gen_resource`, `gen_usecase`, `gen_screen`, `make` |
| An app's models and repositories from its backend | `project_new {backend}` (mobile), or `contracts(api = "../x_api")` in `config.nuc` and `contracts_update` |
| A mobile app's screens, use cases and tests from its backend's contract | `gen_resource {source: "contract", screen}`, `gen_connection` |
| A project's README and the map in its docs, from its code | `docs_update` |
| What a project is made of and calls what | its `.nuclear/diagram.nucd`, written by every check |
| A package of the target | `install_dependency` (never edit pubspec, package.json, pyproject) |
| The errors and their fixes | `check`, `fix` |
| Tests | `test {project}`; a mobile app on a device: `test {project, integration: true, device}` |
| The target's own analyzer | `project_cmd {command: "analyze"}` |
| Run an app; its log; stop it | `project_run`, `run_log`, `project_stop`; devices: `devices_list` |
| The user's editor: Run, keys, hot reload, what fails | `manual("editor")` |
| Call a backend running here | `http_request`; its API's documentation: `GET /openapi.json` |
| A database change | `migrate` |
| Settings per environment | `env` (a secret: the user runs `nuclear env set NAME --secret`) |
| The device: permissions, plain http, release | `rules("mobile", ["device"])`, `project_cmd {command: "build", target: "apk"}` |
| Push or local notifications in a mobile app | `rules("mobile", ["notifications"])` |
| Camera, QR codes, Bluetooth | `rules("mobile", ["hardware"])` |
| A workspace and its apps | `workspace_show {workspace}`, `workspace_create`, `app_add` |
| A project of another technology | `migration_inspect`, `manual("plans/migrate-project")` |
| A public API's shape; a web page | `api_inspect`; `web_search`, `web_read` |
| An error you do not understand | `explain {project, output}`, `manual("troubleshoot")` |
| Long work: specs, runs, teams | the `builder` and `teams` sets |

A tool's parameters: `tool_finder(set)`; a wrong call answers them.

## What Nuclear does not do (say so; never work around it)

- Target code (`.py`, `.ts`, `.dart`) for a feature, or anything in `build/`: the transpiler writes them.
- A change to the installation, a dialect, a template, a runtime or this server: it is sealed.
- A secret through this server: the user types it in a terminal.
- A native setting with no Nuclear word yet (a maps key): `rules("mobile", ["device"])`.
