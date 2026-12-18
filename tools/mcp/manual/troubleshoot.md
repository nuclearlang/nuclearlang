---
id: troubleshoot
title: When a tool fails: what the message means and what to do
budget: 2500
---
# When something fails

| It says | Do |
|---|---|
| `call start_build first` | `start_build` with the request and its plan, then the tool again |
| `{preview, confirm}` | the client cannot ask: show the preview; call again with `confirm` only on the user's yes |
| `declined` | the user said no: nothing changed; ask what instead |
| a diagnostic `Nxxxx` | apply its `fix` (`fix` applies all); `explain` or `manual("diagnostics")` for the code |
| not a Synapsis project | run it in a project, or `project_new` |
| a package is missing (`ModuleNotFoundError`, `Cannot find module`) | `project_cmd {command: "install"}` (after a `config.nuc` change, build first) |
| the generator refuses | it wrote nothing and says why: an undeclared field type, a name another file declares, a missing use case |
| the API answers 400, 404, 409 | the code working: 400 an invalid body (its reasons), 404 `NotFound`, 409 `Conflict` or a database refusal |
| a call timed out, 429, 5xx | a service is busy or down; retry, then start it |
| the target's analyzer rejects `build/` while `check` is clean | a value without a type in the `.nuc`; else a limit to report |
| a test fails | `plans/fix` |
| the port is busy | `project_run` names the process holding it; `env {action: "set", name: "PORT", value}` for another |
| a browser app says no connection | CORS: run the backend with `project_run` (development allows local addresses) or list the origin in `origins` |
| N0226 (the installation changed) | it is sealed: the user installs NuclearLang again; never patch it |
| a capability Nuclear lacks | say it, with what is possible instead; never write target code around it |
