---
id: backend/ai
title: tools, agent, state, graph (backend AI, plugin ai)
kinds: [tools, agent, state, graph]
budget: 2500
---
# AI kinds (`plugins(ai = true, ollama = true)`)

```nuclear
tools TaskTools(tasks: TasksAppComponent)
  // Creates a task with a title and a priority (1 high, 2 normal, 3 low).
  addTask(title: string, priority: int = 2) string
    match ~tasks.create(NewTask(title = title, priority = priority))
      Ok(task) -> "created task ${task.id}"
      Err(e) -> e.message

agent AssistantAgent(tools: TaskTools)
  prompt: string = "You are a task assistant. Use the tools; never invent ids."
```

- `tools`: a method with a doc comment is a tool (the comment is its description, parameters its schema, it returns
  a `string`); without one it is a helper.
- `agent`: `~agent.ask(text, thread = "default")`; `model` names a chat connection (`Ollama`, `OpenAI`).
- `state` (in `ai/states/`): the graph's state, a model; `messages: Messages` keeps a conversation.
- `@state(S) graph Name(deps)`: each node receives the state and its LAST line is the map of what it changes, with the
  state's field names. `@start` on the first; `@next("node")` above a node names the one after it; the last has
  `@next("end")`. A node never calls `run`. `~chatModel().invoke(text)`, `textOf(reply)`;
  `~planner.run(input, thread = "default")` gives the final state.

```nuclear
@state(PlanState)
graph Planner(tasks: TasksAppComponent)
  @start
  @next("end")
  split(state: PlanState) <string, any>
    reply = ~chatModel().invoke("Split into short tasks: ${state.goal}")
    { "titles": textOf(reply).split("\n").take(5) }
```

Tests: `FakeModel(["answer"])`. More: `manual("agents-and-graphs")`.
