<div align="center">

<img src="https://nuclearlang.github.io/favicon.svg" alt="NuclearLang" width="96" height="96">

# NuclearLang

**Write only the logic. Ship it anywhere.**

A small language that AI agents write without guessing and people read at a glance. One codebase becomes TypeScript,
Dart or Python; its framework, **Synapsis**, makes mobile apps, APIs and web apps from it.

[Website](https://nuclearlang.github.io) · [Tutorial](nuclear-synapsis-framework/docs/08-guides/tutorial.md) ·
[VS Code extension](https://marketplace.visualstudio.com/items?itemName=nuclearlang.nuclearlang) ·
[Español](README.es.md)

[![ci](https://github.com/nuclearlang/nuclearlang/actions/workflows/ci.yml/badge.svg)](https://github.com/nuclearlang/nuclearlang/actions/workflows/ci.yml)
[![release](https://img.shields.io/github/v/release/nuclearlang/nuclearlang?color=a7ff00&label=release)](https://github.com/nuclearlang/nuclearlang/releases/latest)
[![license](https://img.shields.io/badge/license-Apache--2.0-a7ff00)](LICENSE)

</div>

## Install

Linux and macOS:

```sh
curl -fsSL https://nuclearlang.github.io/install.sh | sh
```

Windows (PowerShell):

```powershell
irm https://nuclearlang.github.io/install.ps1 | iex
```

One command installs the compiler, the language server, the editor extension (VS Code, Cursor, VSCodium, Windsurf,
Zed) and the MCP server for your AI agents. `nuclear update` keeps every part at one version.

## Thirty seconds

```sh
nuclear new todos_api -p backend && cd todos_api            # a backend: only .nuc files
nuclear gen resource todos Todo --fields "id:int title:string completed:boolean"
nuclear run                                                 # FastAPI at http://localhost:8000/openapi.json
```

What `nuclear gen` wrote, and what you would change, is short Nuclear (`components/todos/`):

```nuc
// Changes a todo; NotFound (404) when there is none.
usecase UpdateTodo(repository: TodoRepository)
  exec(id: int, input: NewTodo) Result<Error, Todo>
    found = ~repository.find(id)
    found.title = input.title
    found.completed = input.completed
    Ok(~repository.save(found))
```

The same Nuclear builds a NestJS backend instead (`dialect = "nestjs"`); a Flutter app with `-p mobile`; a React
app with `-p web`.

## How it fits together

```mermaid
flowchart LR
  nuc["Your .nuc files<br/><small>only the logic</small>"] --> cli["nuclear<br/><small>the compiler and a dialect</small>"]
  cli --> mobile["Synapsis · mobile"] --> flutter["Flutter"]
  cli --> backend["Synapsis · backend"] --> python["FastAPI"]
  backend --> node["NestJS"]
  cli --> web["Synapsis · web"] --> react["React"]
```

A **dialect** is data, not code: it says how each target is written. Change it and your `.nuc` stays the same.
**Synapsis** gives the three platforms the same architecture and the same words.

## The extension

[<img src="docs/assets/extension.webp" alt="The Nuclear workspace in VS Code: a strip with the apps and the tools, a use case with a mistake underlined, and the fix the compiler proposes">](https://nuclearlang.github.io)

One extension for VS Code and Cursor, with plugins for Android Studio, IntelliJ and Zed. Its tools, in VS Code:

| Tool | Key | What it does |
|---|---|---|
| [Workspace](extensions/vscode/docs/08-guides/workspace.md) | `Ctrl+Alt+N` | your apps, their files and actions; every error with its fix as you type |
| [HTTP Connections](extensions/tools/nuclear-http-connections/docs/08-guides/README.md) | `Ctrl+Alt+H` | an API client that fills itself from your code; it also calls MCP tools |
| [Devices](extensions/tools/nuclear-device-manager/docs/08-guides/README.md) | `Ctrl+Alt+V` | your app in a phone or a tablet beside its code, with no emulator |
| [Monitor](extensions/tools/nuclear-monitor/docs/08-guides/README.md) | `Ctrl+Alt+F` | each request, each error with its line, and which function is slow |
| [Environments](extensions/tools/nuclear-environments/docs/08-guides/README.md) | `Ctrl+Alt+Y` | each variable in each environment; secrets in the system's keyring |
| [Nuclear Builder](extensions/tools/nuclear-builder/docs/08-guides/README.md) (experimental) | `Ctrl+Alt+P` | a spec worked by your team of agents, with your approval; its team (`E`) and reports (`K`) |
| [Nuclear Atlas](extensions/tools/nuclear-atlas/docs/08-guides/README.md) (experimental) | `Ctrl+Alt+A` | questions about your project, answered from its map and Nuclear's manual |

The experimental tools are hidden until you turn on **Experimental** in the header of *Settings and integrations*
(`Ctrl+Alt+S`); the same button hides them again, and nothing is deleted.

## Why

- **Agents spend their tokens on code that is always the same.** In Nuclear only the business logic is written:
  imports, boilerplate and wiring come from the dialect.
- **One way to write each thing**, errors that come with their fix, and type definitions of every library, so an
  agent checks names instead of inventing them.
- **Made for agents from the start:** an MCP server that is Nuclear's manual (a plan for each request, then only the
  rules each step needs), a skill for Claude Code, Codex and Cursor, and `llms.txt`.
- **The output is what an expert would write**: plain FastAPI, NestJS, Flutter or React, readable and fast
  ([0.98× to 1.11×](nuclear-synapsis-framework/eval/thesis/results/REPORT.md) the time of two hand-written programs in
  each language); Nuclear never replaces the target's own tools.

## What is inside

| Folder | What it is |
|---|---|
| [nuclearlang/](nuclearlang/README.md) | the language: the compiler (Rust), the language server, the dialects |
| [nuclear-synapsis-framework/](nuclear-synapsis-framework/README.md) | Synapsis: the framework and its three platforms (mobile, backend, web) |
| [tools/](tools/README.md) | the `nuclear` command, the code generator, the MCP server |
| [extensions/](extensions/README.md) | the editors (VS Code, Cursor, Android Studio, IntelliJ, Zed) and their tools |
| [device-emulators/](device-emulators/README.md) | the devices that run your app inside the editor |
| [nuclear-agents/](nuclear-agents/README.md) | the software factory's roles, skills and agents |
| [installer/](installer/README.md) · [website/](website/README.md) | the installers and the website |

## Learn

- [The tutorial](nuclear-synapsis-framework/docs/08-guides/tutorial.md): an app from scratch.
- [The language guide](nuclearlang/docs/08-guides/README.md) and [the dialects](nuclearlang/dialects/README.md).
- [The platforms](nuclear-synapsis-framework/platforms/README.md).
- [AGENTS.md](AGENTS.md) and [docs/README.md](docs/README.md): the map and the rules, for contributors and agents.

## Community

Questions and ideas: [GitHub Discussions](https://github.com/nuclearlang/nuclearlang/discussions). How to contribute:
[CONTRIBUTING.md](CONTRIBUTING.md). Code of conduct: [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md). Security:
[SECURITY.md](SECURITY.md). How decisions are made: [GOVERNANCE.md](GOVERNANCE.md).

Free and open source under the [Apache License 2.0](LICENSE).
