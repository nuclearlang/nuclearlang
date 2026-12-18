---
id: backend/events
title: listener, publish, cache, the app's WebSocket (backend)
kinds: [listener, events, publish, cache, websocket]
budget: 2000
---
# Events

`~publish("topic", value)` sends an event in the process (plugin `events`), to Kafka when a `Kafka` connection
exists, and to the WebSocket clients subscribed to it. Inside `@transactional`, after the commit.

```nuclear
// Keeps the titles of the tasks created.
listener TaskEvents
  created: string[] = []

  @consumer("tasks.created")
  onCreated(event: <string, any>) void
    created.add(event["title"])
```

- In `events/`. Each `@consumer("topic")` method gets the topic's messages, parsed as its parameter's type (a model
  or a map). It calls only facades.
- Cache (plugin `redis`): `~cacheGet(key)`, `~cacheSet(key, value, seconds = 60)`.
- `WebSocketServer(path = "ws")` in the connections: the same controllers over one socket at `/ws`, frames
  `{"id", "method", "path", "body"}`, `{"subscribe": "topic"}`; pushed `{"event", "data"}`. A web client uses it with
  a `WebSocket(url)` connection.
