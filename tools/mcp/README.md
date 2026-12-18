# `nuclear-mcp`, the MCP server

[![ci](https://github.com/nuclearlang/nuclearlang/actions/workflows/ci.yml/badge.svg)](https://github.com/nuclearlang/nuclearlang/actions/workflows/ci.yml) · [Website](https://nuclearlang.github.io/tools/mcp)

The program an AI client (Claude Code, Codex, Grok Build, Cursor, OpenCode, Gemini CLI, Antigravity) starts to work
with NuclearLang, over stdio: **Nuclear's manual, read on demand**, and the tools that make a product with it.

## Why

- An agent reads only what its step needs: eight tools listed, a page per kind, the rest found by name.
- It plans first: the tools that write refuse until `start_build`, and it asks the user before using Nuclear.
- Standard code costs the model no tokens (the generators), and it never has to guess a syntax.
- Every change of the user's work is asked first; internet text is untrusted.

## How we made it

- **Written in Nuclear**, a Synapsis backend with the `mcp` kind
  ([ADR-platform-0004](../../docs/03-adr/0004-products-are-made-with-the-tools.md)).
- **The manual instead of a knowledge base** ([ADR-platform-0019](../../docs/03-adr/0019-the-mcp-server-is-the-manual.md),
  [ADR-mcp-0002](docs/03-adr/0002-a-synapsis-backend-with-sets-of-tools.md)).
- **A generator tool is a `nuclear gen` command** ([ADR-codegen-0001](../code_generator/docs/03-adr/0001-the-generators-write-finished-code-the-agent-only-what-is-not-standard.md)).

## Try it

```sh
claude mcp add --scope user nuclear -- nuclear-mcp   # Claude Code; Codex: codex mcp add nuclear -- nuclear-mcp
```

## Read next

- [The guide](docs/08-guides/mcp.md): each client's set-up, every tool
- [Set up the AI services](../../installer/docs/08-guides/ai-setup.md)
- [How it is built](docs/02-architecture/overview.md), [the decisions](docs/03-adr/README.md)
- To change it: [AGENTS.md](AGENTS.md)
