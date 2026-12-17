# Agents and graphs: AI in a backend

A backend's AI is written with four kinds, the same in every dialect: `tools` (what a model may call), `agent` (a
model with tools, a prompt and a memory per conversation), `state` and `graph` (steps that run in order over a
state, with a model where a step needs one). Each dialect builds them on LangChain and LangGraph (Python's, or
their JavaScript versions). The rules are in [the reference §2.10–2.12](../07-reference/backend.md#210-tools); this
guide shows how to design with them, from the example `tasks_api`.

## 1. Turn it on and choose the model

```nuclear
// config.nuc
plugins(sqlite = true, ollama = true)

// config/project_config.nuc
appConfig ProjectConfig
  connections: Connection[] = [
    SQLite(file = env("DATABASE", "tasks.sqlite"), createTables = true),
    Ollama(model = env("CHAT_MODEL", "qwen3.5:4b"), baseUrl = env("OLLAMA_URL", "http://localhost:11434")),
  ]
```

`ollama` or `openai` brings `ai`; `OpenAI(model, apiKey)` is the other chat connection, `Embeddings(model)` and
`Chroma(...)` the vectors. A connection is named `"default"` unless `name` says otherwise; an agent's `model`
picks one.

`nuclear make tools <component> <Name>`, `make agent`, `make state` write each file in its place.

## 2. Tools: what the model may do

```nuclear
// The tools the assistant uses to read and change the tasks (through the tasks component).
tools TaskTools(tasks: TasksAppComponent)
  // Creates a task with a title and a priority (1 high, 2 normal, 3 low).
  addTask(title: string, priority: int = 2) string
    match ~tasks.create(NewTask(title = title, priority = priority))
      Ok(task) -> "created task ${task.id}: ${task.title}"
      Err(e) -> e.message
```

- A method with a doc comment is a tool: the comment is what the model reads to decide, the parameters its
  schema. A method without one is a helper.
- A tool goes through the component (`TasksAppComponent`), never around it: the model gets the same rules as an
  HTTP client.
- A tool answers text the model can use, the error's message too: a model reads `Err` as words, not as an
  exception.

## 3. An agent: a conversation

```nuclear
// A task assistant: it reads, adds and completes tasks with its tools.
agent AssistantAgent(tools: TaskTools)
  prompt: string = "You are a task assistant. Use the tools to read, add and complete tasks; never invent ids."
```

`~agent.ask(text, thread)` answers; each `thread` keeps its own memory. A controller exposes it:

```nuclear
@post("chat")
@status(200)
chat(input: ChatRequest) ChatReply
  ChatReply(answer = ~agent.ask(input.message, input.thread))
```

## 4. A graph: steps you decide

```nuclear
state PlanState
  goal: string
  titles: string[]
  created: int

// Turns a goal into tasks: the model splits it, then each step becomes a task.
@state(PlanState)
graph Planner(tasks: TasksAppComponent)
  @start
  @next("save")
  split(state: PlanState) <string, any>
    reply = ~chatModel().invoke("Split this goal into at most 5 short tasks, one per line: ${state.goal}")
    { "titles": textOf(reply).split("\n").map((line) => line.trim()).filter((line) => not line.isEmpty).take(5) }

  @next("end")
  save(state: PlanState) <string, any>
    created = 0
    for title in state.titles
      made = ~tasks.create(NewTask(title = title))
      if made.isOk
        created += 1
    { "created": created }
```

Each method is a node: it reads the state and returns only what changes. `@start` is the first, `@next("node")`
the one after (`"end"` ends); a node that returns `Command(goto = "node", update = {...})` chooses at run time.
`~planner.run({ "goal": input.goal }, thread)` runs it and gives the final state.

## 5. Which one

| You need | Write |
|---|---|
| The model to act on your data when the user asks | `tools` + `agent` |
| The same steps every time, a model inside one of them | `state` + `graph` |
| A decision between steps | a `graph` whose node returns `Command(goto = ...)` |
| Other AI clients (Claude Code, Cursor) to use your backend | an `mcp` ([MCP servers](mcp-servers.md)) |

Design rules that hold with small local models:

- Few tools, each doing one thing, with a comment that says when to use it; ids come from a tool, never invented.
- Code decides what code can decide: a graph keeps the order, the checks and the writes; the model only does the
  part that needs language.
- Every write goes through the component and answers a `Result`, so a model's mistake is a 400 or a 409, not a
  broken database.
- A prompt says what the agent may do and what it must never do, briefly.

## 6. Test it without a model

The tools are plain methods, so their test needs no model:

```nuclear
tests Assistant
  @test("a tool creates a task")
  addsATask() void
    tools = inject<TaskTools>()
    answer = ~tools.addTask("call mom")
    expect(answer.startsWith("created task"))
```

The tests run with the project's connections and the databases in memory; `FakeModel(["answer"])` is a chat model
with fixed answers, for a test of an agent or a graph with no model running
([the reference §2.14](../07-reference/backend.md#214-tests)).
