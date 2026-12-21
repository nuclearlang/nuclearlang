# Set up the AI services

NuclearLang comes with the **Nuclear MCP server** (Nuclear's manual and its tools, for the agent you use: `nuclear-mcp`,
started by the agent itself, nothing runs at login for it) and **Nuclear Chat**, a service on your machine (the
factory's workplace, where Nuclear Builder's teams and Nuclear Atlas answer you). Both are required: every install has
them, with no question ([what gets installed](what-gets-installed.md)).

The AI work is done by the agents and API providers you choose (Claude Code, Codex, Gemini CLI, Cursor, OpenCode,
Grok Build; Anthropic, OpenAI, Google, OpenRouter). **The local models are on standby** (ADR-platform-0013): no
Ollama and no local model is offered or installed, and the set-up has one profile, `remote`.

## 1. Start it

| Where | How |
|---|---|
| The installer | `curl -fsSL https://nuclearlang.github.io/install.sh \| sh` runs it at its end, with no question |
| VS Code | the offer the first time the extension starts, or *Nuclear: Set Up the AI Services* in the command palette, or *Set-up…* in *Settings and integrations* (`Ctrl+Alt+S`) |
| A terminal, any time | `nuclear-builder setup --profile remote --yes` |

The same steps run in the three. Run it again at any time: what is installed is kept.

## 2. The steps

1. **What it needs.** NuclearLang (the `nuclear` command, the code of the services); from the source tree also
   [uv](https://docs.astral.sh/uv/) (the Python environments of the services). A release's archive brings its own
   Python: nothing else is needed.
2. **What an older version left.** On a machine an older version set up, a first step takes away its Smart Graph and
   Nuclear Developer (their services, launchers and ports; the graph's data stays, and the step says where), and
   another what NuclearLang put there for the local models: the models it downloaded, and Ollama when NuclearLang
   installed it (what was on the machine before stays, ADR-installer-0005). `ai.env` becomes `remote`, and the step
   says what it removed and how many GB were freed.
3. **Install.** The MCP server, added to every AI client on this machine (Claude Code, Codex, Grok Build, Cursor,
   OpenCode, Gemini CLI: an agent opened in any of them finds Nuclear with no step of yours), and Nuclear Chat
   started. A step that fails says why and is tried again from there.

## 3. The profile

| Profile | Models | Downloads | Memory | Measured |
|---|---|---|---|---|
| `remote` | none | none | 1 GB | only Nuclear Chat runs on this machine |

**`remote`: Remote agents.**

- Works: the generators (a resource, a use case, a screen) from your agent.
- Works: the compiler's checks and fixes, the documentation of every kind and decorator.
- Works: nuclear build, test and migrate from your agent.
- Works: the MCP server's manual: the plan of each request and only the rules it needs, for your agent.
- Works: Nuclear Builder and Nuclear Atlas in the editor, worked by the agents and API providers you choose, in Nuclear Chat.
- Does not, or less: your agent writes every line the generators do not: all of it is paid tokens.
- Does not, or less: no model of this machine answers.

In VS Code, Nuclear Builder, its company, the reports, Nuclear Atlas and the chat are **experimental**: they are shown
once *Experimental* is on in Settings and integrations (the setting `nuclear.experimental`, off by default). The MCP
server and everything your agent does through it need no switch.

### On standby

The profiles `lite`, `medium` and `hard` (local models through Ollama) stay in Nuclear
Builder's data and code but are not offered nor installable: `nuclear-builder setup --profile lite` says they are on
standby, and an installer given one (`--profile`, `-AiProfile`, `NUCLEAR_AI_PROFILE`, or a profile an earlier install
kept in `ai.env`) takes `remote` and says so. Turning them on again is a decision of the user: the switch
`localModels` of Nuclear Builder's `setup.json`, with their own tests on each system that day.

## 4. After the set-up

Nuclear Chat starts at every login and is started again if it fails (its token is made the first time and kept in
your keyring; the editors get it from `nuclear-chat connect --json`).

| | Linux | macOS | Windows |
|---|---|---|---|
| What starts it | a systemd user unit | a launch agent | a script of the Startup folder |
| State | `systemctl --user status nuclear-chat` | `launchctl print gui/$UID/io.github.nuclearlang.chat` | `nuclear-builder setup --status` |
| Restart | `systemctl --user restart nuclear-chat` | `launchctl kickstart -k gui/$UID/io.github.nuclearlang.chat` | sign out and in |
| Its output | `journalctl --user -u nuclear-chat -n 50` | `~/Library/Logs/nuclear-chat.log` | |

`nuclear-builder setup --status` says on every system what is installed and running. In VS Code, *Settings and
integrations* shows the same.

| What | Where |
|---|---|
| Your choice (the mode, the profile, the ports) | `~/.config/nuclearlang/ai.env` (`%APPDATA%\nuclearlang\ai.env`) |
| The code of the services | `~/.local/share/nuclearlang/ai/` (`%LOCALAPPDATA%\nuclearlang\ai\`) |
| The Smart Graph's data an older version left | `~/.local/share/nuclear-graph/` (delete it when you no longer need it) |

To give your agent the MCP server: the buttons of *Settings and integrations*, or
`claude mcp add --scope user nuclear -- nuclear-mcp` ([every client](../../../tools/mcp/docs/08-guides/mcp.md#1-set-up)).

## 5. Update and remove

- **Update:** run the installer again, or `nuclear update` (in a terminal `nuclear` also asks when a new release is
  out). It brings the new version and sets the services up again with the profile `remote`, without questions; a
  machine that had a local profile loses what NuclearLang put there for it (step 2 above).
- **A client installed later** (Claude Code, Codex, Grok Build, Cursor, OpenCode, Gemini CLI): `nuclear-builder setup --clients`
  adds the MCP server to it.
- **Remove:** `nuclear-builder setup --remove` takes the services away, and the MCP server out of each AI client;
  `--remove --all` also takes away everything the set-up installed and made: the models an
  earlier version downloaded, Ollama when it installed it (on Linux it says the commands: they need your password),
  the chat's data and secrets, the data of an older version's Smart Graph, and its folder (Nuclear Builder's teams, keys and runs). What was on
  your machine before the set-up stays. The installer's `--uninstall` runs `--remove --all`, and also takes away the
  compiler's cache and the editors' extension: nothing of NuclearLang is left.
- **In a script or CI:** `--no-ai` skips the set-up, and without a terminal nothing is asked.

## 6. When a step fails

A step that fails is a red box: what it was doing, the last lines it said, the error and what to do. Everything the
steps said is in `~/.local/state/nuclearlang/setup.log` (Windows: `%LOCALAPPDATA%\nuclearlang\setup.log`). Run
`nuclear-builder setup --profile remote --yes` again: what is done stays, and it goes on from the step that failed.
While a step runs, the NuclearLang sign turns beside it with what it does.

| It says | What to do |
|---|---|
| Nuclear Chat on a port other than 7880 | another program held it: the set-up took the next free one and wrote it to `ai.env` (`NUCLEAR_CHAT_PORT`); the tools and the editor read it there. The ports are checked again at every login, before the services start (`nuclear-builder setup --ports`): a program that took one since gets the service moved. Nothing to do |
| `the Nuclear Chat does not answer at ...`, with its last lines | the set-up waited, started it again and, when another program held its port without answering, moved it to a free port; the lines it shows are the service's own (`~/Library/Logs/nuclear-chat.log` on macOS, `journalctl --user -u nuclear-chat` on Linux): fix what they say, then run the installer again |
| `stopped another copy of the Nuclear Chat (process …)` | a copy of an older version, of a source install or started by hand was still running: one runs now, the one of this installation |
| `no Python 3.12 or newer, and uv could not install one` | (from the source tree) install Python 3.12 or newer and try again |
| Ollama was installed by the set-up; to take it away ... | on Linux without a terminal the set-up cannot ask for your password: run the commands it gives |

## 7. From the source tree

`installer/install.sh --ai` runs the same set-up over the tree's own folders: the MCP server is installed editable,
so a change to it is live the next time an agent starts it (after `nuclear build tools/mcp`).
