# MCP servers: a backend that AI clients call

An `mcp` is a Model Context Protocol server written in Nuclear: the tools, resources and prompts an AI client
(Claude Code, Cursor, Codex...) uses. The backend serves it next to its API, its contract lists it, and the
editor's HTTP Connections opens it in an MCP inspector. The rules are in [the reference §2.16](../07-reference/backend.md#216-mcp-server);
this guide goes through one server from start to end.

## 1. Turn it on

```nuclear
// config.nuc
synapsis(platform = "backend", dialect = "fastapi")
app(name = "mcp_tools", description = "An MCP server.", version = "0.1.0")
plugins(mcp = true)
```

Without `plugins(mcp = true)` the kind `mcp` and every `Mcp...` name are N0304. A server lives in a component,
`components/<component>/mcp/<name>.nuc`.

## 2. Tools, resources, prompts

```nuclear
// A calculator over MCP.
mcp CalculatorServer(timing: McpTiming)
  instructions: string = "Adds and multiplies numbers."

  // Adds two numbers.
  @tool(tags = ["math"], annotations = { "readOnlyHint": true })
  addNumbers(first: int, second: int) int
    first + second

  // Multiplies two numbers and says so in the client's log.
  @tool("multiply", title = "Multiply")
  times(first: int, second: int, ctx: McpContext) int
    ~ctx.info("multiplying ${first} by ${second}")
    first * second

  // A greeting for a user, by name.
  @resource("greeting://{userName}")
  greeting(userName: string) string
    "Hello, ${userName}!"

  // Asks to explain an operation step by step.
  @prompt
  explain(operation: string) string
    "Explain step by step how to compute ${operation}."
```

- The doc comment of a method is what the client reads; its parameters are the input schema, its return the
  structured result.
- A tool is called by its name in the target's naming (`addNumbers` is `add_numbers` where the target writes
  snake case), unless `@tool("name")` gives one.
- A `{name}` of a resource's URI makes it a template; `{path*}` takes the rest of the path, and `{?format,limit}`
  is its query, whose parameters have a default (`format: string = "json"`). Every name must be a parameter (N0315).
- A parameter takes the rules of a model's field: `bounded(@min(1) count: int)` gives `"minimum": 1` in the schema,
  and a call with `0` is refused before the method runs.
- `@param name text` in the method's doc comment is that parameter's description for the client.
- A resource or a prompt that returns a `Result` answers its `Ok`; an `Err` is the error the client receives.
- `McpTiming`, `McpLogging`, `McpRateLimit`, `McpErrors`, `McpCache` are middleware: received in the constructor,
  run in its order. `@middleware` methods hook one operation (`onCallTool`, `onReadResource`...).
- `@mount("units") units: UnitsServer` serves another `mcp` under a prefix.

## 3. Talk back to the client

A parameter `ctx: McpContext` is the call's context:

```nuclear
mcp NotebookServer(errors: McpErrors)
  excludeTags: string[] = ["internal"]
  maskErrorDetails: bool = true

  // Counts to a number, reporting the progress of each step.
  @tool
  countTo(steps: int, ctx: McpContext) int
    for step in 1..steps + 1
      ~ctx.reportProgress(step, steps, "step ${step}")
    steps

  // Asks the client's model for a short summary.
  @tool
  summarize(text: string, ctx: McpContext) string
    reply = ~ctx.sample("Summarize: ${text}", maxTokens = 50)
    reply.text ?? ""

  // Asks the user to choose a color.
  @tool
  pickColor(ctx: McpContext) string
    answer = ~ctx.elicit("Pick a color", responseType = ["red", "green"])
    if answer.action == "accept"
      return answer.data
    answer.action

  // Fails on purpose: the client gets a tool error with the message.
  @tool
  broken() Result<Error, string>
    Err(Error("a secret detail"))
```

- `sample` asks the client's model, `elicit` asks the user, `listRoots` the folders the client shares,
  `getState`/`setState` keep a value for the session, `info`/`debug`/`warning`/`error` write to the client's log.
- A `Result` answers its `Ok` value; an `Err` is a tool error with its message.
- `excludeTags` hides what carries those tags; `maskErrorDetails` hides an unexpected failure's detail.
- A tool may answer `McpToolResult(content = ..., structuredContent = {...})`, `McpImage`, `McpAudio`, `McpFile`; a
  prompt `McpMessage`s (`McpMessage(text, role = "assistant")`).

## 4. Test it

```nuclear
tests Calculator
  @test("adds two numbers")
  adds() void
    client = mcpClient(inject<CalculatorServer>())
    result = ~client.callTool("add_numbers", { "first": 2, "second": 3 })
    expect(result.data == 5)
```

`mcpClient` calls the server in memory: `initialize` (its name and instructions), `listTools`, `callTool`,
`listResources`, `listResourceTemplates`, `readResource`, `listPrompts`, `getPrompt`. `nuclear test` runs them.

A tool that logs, reports progress, samples, elicits or lists the roots is answered by the client's handlers:

```nuclear
  @test("summarizes with the client's model")
  summarizes() void
    client = mcpClient(inject<NotebookServer>(), onSampling = (messages, params) => "short")
    result = ~client.callTool("summarize", { "text": "a long text" })
    expect(result.data == "short")
```

The others are `onLog = (message) => ...`, `onProgress = (progress, total, message) => ...`, `onElicitation = (message,
params) => { "value": "red" }` (the content is an acceptance; `McpElicitResult(action = "decline")` declines) and
`roots = ["file:///home/ana"]`.

## 5. Run it and connect

`nuclear run` serves every `mcp` over Streamable HTTP at `/mcp` (at `/mcp/<name>` when the backend has several,
`name` being the `name` field or the declaration's in kebab-case: `/mcp/notebook-server`). A client is told where:

```json
{ "mcpServers": { "calculator": { "type": "http", "url": "http://localhost:8000/mcp" } } }
```

The app's guards check `/mcp` as they check every route: with `guards = [Token(value = env("API_TOKEN"))]` a client
without the token gets 401, so its entry carries it (`"headers": { "Authorization": "Bearer <token>" }`).

The build writes them in the contract (`.nuclear/contract.json`, `mcp`), so **HTTP Connections** shows each server
under its component as `MCP /mcp`: open it to connect, list and run its tools (a form from their schema), read its
resources and templates, get its prompts, answer its sampling and elicitation, change the roots, ping it and read
every JSON-RPC message ([the guide](../../../../../extensions/tools/nuclear-http-connections/docs/08-guides/README.md#inspect-an-mcp-server)).
