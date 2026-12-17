# HTTP Connections (`nuclear-http-connections`)

The tool like Postman or Bruno inside the editor, **HTTP Connections**: every endpoint of every
project as a tree by platform, project and component, read from the contract the compiler writes; the contracts an
app declares; OpenAPI documents of APIs that are not Nuclear; ws:// urls of servers that are not Nuclear;
MCP servers (a backend's `mcp` kind, or any server of an `mcp.json`); environments; a request panel, a WebSocket
panel and an MCP inspector (what the MCP Inspector does, inside the editor). It is a tool of the
Nuclear workspace in VS Code (`Ctrl+Alt+H`) and a tool window in Android Studio / IntelliJ (`Alt+Shift+H`).

It speaks HTTP (REST) and WebSockets: what a backend's contract says is served over WebSockets carries a `WS` badge
and opens in the WebSocket panel, with the events the component pushes. Raw sockets, gRPC and UDP are next
([roadmap](docs/01-product/roadmap.md)).

## Where the code is
All of it is in this folder. The VS Code extension compiles and bundles `src/` (`extensions/vscode/tsconfig.json`);
the JetBrains `build.sh` compiles `jetbrains/src/` with the plugin.

| File | What it is |
|---|---|
| `src/httpConnections.ts` | `HttpModel`: the projects, the tree, the environments, the commands |
| `src/panel.ts` | `ComponentPanel`: one editor tab per component, one inner tab per endpoint; the host (send, auth, OAuth token, the variables a response gives) and the page's HTML and style |
| `src/requestScript.ts` | the request page's script, inlined by its source: header rows, body editor, auth, rules, JSON tree, variables drawer |
| `src/request.ts` | no `vscode`: `http.json` and its scopes, `{{var}}` by scope, auth, OAuth 2.0 requests, JSON paths, tokens, rules, the page's pure helpers (tokenizers, JSON problems, header rows) |
| `src/icons.ts` | the page's inline SVG icons (one stroke style, colored by CSS) |
| `src/socket.ts` | no `vscode`: the contract's WebSocket fields, the urls, the message log and history, `SocketConnection` |
| `src/socketPanel.ts` | `SocketPanel`: the WebSocket page, one editor tab per component, one inner tab per socket |
| `src/l10n.ts`, `src/settings.ts` | the pages' texts (`HTTP`, `WS`); the `nuclear.http.*` settings |
| `test/sockets.test.ts`, `test/request.test.ts` | the tests (`vscode` stubbed by `test/vscode-stub.ts`), with a real echo server; `sockets.test.ts` imports `request.test.ts`, so `npm test` runs both |
| `src/mcp.ts` | no `vscode`: `McpSession` (the official client `@modelcontextprotocol/client` over stdio, Streamable HTTP or SSE, every JSON-RPC message tapped), `mcp.json` read and written, the page's pure helpers (schema forms, URI templates) |
| `src/mcpPanel.ts` | `McpPanel`: the MCP inspector page, one editor tab per component, one inner tab per server; sampling and elicitation asked in the page |
| `test/mcp.test.ts`, `test/mcpPage.test.ts`, `test/fake-mcp-server.mjs` | the session against a raw JSON-RPC server (stdio and HTTP), and the real page driven in jsdom |
| `jetbrains/src/dev/nuclearlang/editor/HttpConnections.java` | the *HTTP Connections* tool window, in Swing, with its socket panel |
| `jetbrains/src/dev/nuclearlang/editor/McpClient.java`, `McpPanel.java` | the MCP client in plain Java (JDK and Gson) and the Swing inspector; `jetbrains/test/check.sh` runs the client against `test/fake-mcp-server.mjs` |

`extensions/vscode/src/connections.ts` is not part of this tool: it checks the connections of the AI services and
stays with [the settings page](../../vscode/docs/02-architecture/ai-services.md).

## Stack
- TypeScript; the request is sent by the extension host with `fetch`, the socket opened by it with Node's `WebSocket`
  (Node 22: VS Code 1.101 or newer); the panels are plain HTML and script
- Java with `java.net.http` (`HttpClient`, `WebSocket`) and Gson for the JetBrains tool window

## Commands
Run in `extensions/vscode/`: `npm run compile` and `npm test` (it ends with `test/sockets.test.ts`). In
`extensions/jetbrains/`: `IDE_HOME=/opt/android-studio ./build.sh`; the Java MCP client:
`IDE_HOME=/opt/android-studio jetbrains/test/check.sh`.

## Rules
- The endpoints come from `.nuclear/contract.json`, never from reading the project's code.
- The tree in VS Code is drawn by the workspace's webview, with the `nuclearHttpConnections.*` colors of the theme.
- A component is an editor tab and each endpoint a tab inside it: the tab bar never fills with requests.
- An MCP session is the host's (or the IDE's), never the page's; a stdio server is started only in a trusted
  workspace (VS Code's Restricted Mode, JetBrains' trusted projects), since it runs a command.
- A request is sent by the extension host, not by the webview; `{{var}}` is resolved there, component over project
  over environment. A socket is the host's too, and closes with its tab. The webview never writes a file: the host
  writes `http.json`.
- `http.json` of every earlier version loads unchanged: a field this version added is optional, and an empty one is
  not written back.
- The page's colors are theme colors (`nuclearHttpConnections.*`, generated by `vscode/theme/build.mjs`); a response
  is only ever set as text, and its HTML preview is a sandboxed `srcdoc` without scripts.
- The contract is read tolerantly: a field this tool does not find means HTTP only, never an error.
- The decisions: ADR-extensions-0002 (the workspace), ADR-synapsis-0006 (the contract), ADR-synapsis-0007 (the guards)
  and ADR-synapsis-0008 (the WebSocket and its frames).

## Documents (read by task)
| You need… | Read |
|---|---|
| The model, the tree, the environments, the panels, the contract's WebSocket fields, the JetBrains window | [docs/02-architecture/overview.md](docs/02-architecture/overview.md) |
| What a user reads: the tree, sending a request, a WebSocket, an MCP server, the environments | [docs/08-guides/README.md](docs/08-guides/README.md) |
| The pending work: the protocols, what was never tried | [docs/01-product/roadmap.md](docs/01-product/roadmap.md) |
| The colors of the tree | [the theme](../../vscode/docs/02-architecture/theme.md) |
| How the tree is drawn in the workspace's pane | [the workspace](../../vscode/docs/02-architecture/workspace.md) |
| The contract's format | [projects §1.2](../../../nuclearlang/docs/07-reference/projects.md) |
