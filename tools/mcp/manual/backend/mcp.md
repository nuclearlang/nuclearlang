---
id: backend/mcp
title: mcp (backend): an MCP server
kinds: [mcp]
budget: 2500
---
# mcp (`plugins(mcp = true)`)

In `mcp/`. Each method is a tool, a resource, a prompt or a middleware hook by its annotation; the doc comment is
what the client reads; a method without one is a helper.

```nuclear
mcp NotesServer(timing: McpTiming)
  instructions: string = "Keeps notes."

  // Adds a note.
  @tool("add_note", tags = ["notes"])
  addNote(@minLength(1) text: string) string
    text

  // A note by its id.
  @resource("notes://{noteId}")
  note(noteId: int) string
    "note ${noteId}"

  // Asks to summarize the notes.
  @prompt
  summarize(topic: string) string
    "Summarize the notes about ${topic}."
```

- Fields: `instructions`, `version`, `includeTags`, `excludeTags`, `maskErrorDetails`, `name`.
- A `Result` answers its value; an `Err` is the tool's error. A parameter `ctx: McpContext`: `~ctx.info(text)`,
  `reportProgress`, `sample`, `elicit`, `setState`, `getState`.
- Middleware as dependencies: `McpTiming`, `McpLogging`, `McpRateLimit`, `McpErrors`, `McpCache`; settings in
  `config.nuc`: `mcp(rateLimit = 50, ...)`. `@mount("prefix") other: OtherServer` serves another under a prefix.
- Served at `/mcp` by `project_run`, behind the app's guards (a client sends their headers); over stdio by the dialect's command (fastapi: `python -m synapsis.mcp [<Name>]`; without a name, the server no other uses).
- Tests: `client = mcpClient(inject<NotesServer>())`, `~client.callTool("add_note", { "text": "x" })` (`data`).
More: `manual("mcp-servers")`.
