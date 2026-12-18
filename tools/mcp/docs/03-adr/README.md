# Decisions of the MCP server

Cited as `ADR-mcp-NNNN`. The format is `docs/03-adr/0000-template.md` of the tree's root. An accepted ADR is not
edited: a new one replaces it and the old one is marked `superseded by ADR-mcp-NNNN`.

| ADR | Decision | Status |
|---|---|---|
| [ADR-mcp-0001](0001-the-mcp-server-is-a-project-of-its-own.md) | The MCP server is a Nuclear project of its own, `nuclear-mcp` | superseded by ADR-mcp-0002 |
| [ADR-mcp-0002](0002-a-synapsis-backend-with-sets-of-tools.md) | The MCP server is a Synapsis backend whose tools are in sets | accepted |

The decisions that created the server are kept by other projects:

| Decision | What it says of the server |
|---|---|
| `ADR-platform-0003` | The AI loop: one MCP server for every client |
| `ADR-platform-0019` | The server is Nuclear's manual, read on demand; the Smart Graph and the Nuclear Developer are archived |
| `ADR-codegen-0001` | The server exposes the generators and what a model needs to fill them, and tells every client to generate first |

A decision cited by its old platform-wide number (`ADR-00NN`, in code or commits before 2026-11-16): see
[the table of old numbers](../../../../docs/03-adr/old-numbers.md).
