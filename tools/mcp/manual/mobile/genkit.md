---
id: mobile/genkit
title: Genkit (mobile, plugin genkit): tools, chat, flow, remote, knowledge
kinds: [tools, chat, flow, remote, knowledge, genkit]
budget: 2000
---
# Genkit (`plugins(genkit = true, googleAI = true)`)

The provider among the connections: `GoogleAI(model = "gemini-flash-latest")`, or `OpenAI(model = "...", baseUrl =
"http://localhost:11434/v1")`; also `firebaseAI`, `vertexAI`, `anthropic`.

- `tools Name`: methods with a doc comment are tools.
- `chat Name(tools: T)` + `prompt`: `~chat.send(text)`; `ChatController(chat)` for a screen.
- `flow Name` + `run(input: I) O`; `~generateObject<Model>(prompt)` for structured output.
- `remote`: `@remote(url)` with `@flow("path")` / `@stream("path")`: a flow served elsewhere.
- `knowledge Name` + `documents() string[]`: `~kb.search(q)`.
- Tests: `startFakeGenkit(["answer"])`.

More: `manual("genkit")`, `manual("example/genkit-assistant")`.
