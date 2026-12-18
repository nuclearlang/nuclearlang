# FastMCP + NuclearLang Example (`notes-mcp`)

A modular MCP server written in NuclearLang (`python` dialect) using **FastMCP** (`fastmcp>=2.10`), demonstrating clean separation between domain logic and MCP adapters.

## Architecture

```
tools/mcp/example/
├── nuclear.toml                 # Python dialect manifest (package = "notes_mcp")
├── pyproject.toml               # Python packaging + notes-mcp entrypoint
├── defs/python/fastmcp/         # Generated FastMCP type definitions for `nuclear check`
├── domain/
│   ├── models.nuc               # NoteStatus enum + Note domain model (no MCP coupling)
│   └── store.nuc                # NoteStore repository returning Result<string, Note>
├── modules/
│   ├── notes.nuc                # Notes FastMCP sub-server (tools, resources, templates, prompts)
│   └── system.nuc               # System FastMCP sub-server (mounted under namespace "system")
├── server.nuc                   # Composition root: wires NoteStore & mounts FastMCP sub-servers
├── cli.nuc                      # CLI entrypoint: stdio, --http, or `tools` JSON inspection
└── tests/
    ├── support.nuc              # Test assertion helper
    ├── test_store.nuc           # Pure unit tests for domain/store.nuc
    └── test_server.nuc          # End-to-end MCP tests using FastMCP in-memory Client(server)
```

### Design choices

1. **Domain isolated from MCP (`domain/`)**: `NoteStore` has zero imports from `fastmcp` and returns `Result<string, Note>` instead of throwing transport errors.
2. **Modular FastMCP sub-servers (`modules/`)**: Each capability slice (`notes`, `system`) builds its own `FastMCP` instance and registers:
   - **Tools** via `Tool.fromFunction(method)` (Nuclear doc comments become MCP tool and `@param` descriptions)
   - **Async Context** via `Context` (`~ctx!.reportProgress(...)`), automatically injected by FastMCP and hidden from the JSON schema
   - **Resources & Resource Templates** via `Resource.fromFunction` and `ResourceTemplate.fromFunction`
   - **Prompts** via `Prompt.fromFunction`
3. **Composition root (`server.nuc`)**: `createServer(store)` instantiates the root `FastMCP` server, injects dependencies, and composes modules using `server.mount(...)` (with `namespace = "system"` for operational tools/resources).
4. **In-memory protocol tests (`tests/test_server.nuc`)**: Uses `fastmcp.Client(createServer(...))` to test real MCP tool calls, resource reads, and prompt rendering without spawning subprocesses.

## Commands

```sh
cd tools/mcp/example

# 1. Format, type-check, and transpile `.nuc` → `build/notes_mcp`
nuclear fmt .
nuclear check . --json
nuclear build .

# 2. Install dependencies + editable package and run tests
uv sync --extra test
.venv/bin/python -m pytest -q

# 3. Inspect registered tools, resources, templates, and prompts
.venv/bin/notes-mcp tools

# 4. Run the MCP server (stdio by default, or Streamable HTTP)
.venv/bin/notes-mcp
.venv/bin/notes-mcp --http --port 8080
```
