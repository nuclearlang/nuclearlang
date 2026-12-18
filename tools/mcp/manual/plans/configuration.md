---
id: plans/configuration
title: "Plan: configuration: a connection, a plugin, a package, an environment variable"
budget: 1200
---
# Plan: configuration

- `config.nuc`: `plugins(...)`, `contracts(...)`, `dependencies(...)`; `config/project_config.nuc`: connections,
  guards, origins (`rules(platform, ["config"])`).
- A target package: `install_dependency {package}` (typed definitions written); then `defs_show` for its classes.
- A variable: `env {action: "set", name, value, env}`; a secret: the user runs `nuclear env set NAME --secret`; code
  reads `env("NAME", "default")`.
- Then `project_cmd {command: "install"}` (packages changed), `check`, `test`.
