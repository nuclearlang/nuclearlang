---
status: accepted
owner: Julian Molina
updated: 2026-12-22
related: [../03-adr/0002-the-interpreter-is-to-replace-the-dialects.md]
---
# `Http`: the server

Part of the interpreter's library; no dialect has it (ADR-interpreter-0002).

```nuclear
main() void
  server = Http.serve(port = 8000, handler = (request: Request) =>
    match request.path
      "/" -> Response("hello ${request.query["name"] ?? "world"}")
      "/users" -> Response.json([{ "name": "Ana" }], status = 201)
      _ -> Response("not found", status = 404)
  )
  print("listening on ${server.port}")
```

## `Http.serve(handler, port = 8000, host = "127.0.0.1")`

Gives a `Server` that is already listening. `handler` takes a `Request` and gives a `Response`; it may use `~`.
Requests are answered at the same time, each on its own thread. `port = 0` takes any free port. A port that is
taken is an error, caught with `try`.

- What the handler throws is written to the error output and answered `500 Internal Server Error`; so is a value
  that is not a `Response`.
- A body over 16 MB is answered `413 Payload Too Large` without calling the handler.
- The program ends when `main` has ended and every server has stopped.

## `Request`

| Member | Gives | Meaning |
|---|---|---|
| `method` | `string` | `GET`, `POST`... |
| `url` | `string` | the whole address |
| `path` | `string` | the address's path, as sent |
| `query` | `<string, string>` | the parameters after `?`, decoded; a name given twice keeps both values, joined by `, ` |
| `headers` | `<string, string>` | names in lower case |
| `body` | `Bytes` | the body, whole |
| `text()` | `string` | the body as UTF-8 |
| `json()` | `any` | the value of the body's JSON; an error when it is not JSON |

## `Response(body = "", status = 200, headers = {})`

`body` is a `string` (sent as `text/plain; charset=utf-8`) or `Bytes` (`application/octet-stream`); a
`content-type` in `headers` replaces it. `Response.json(value, status = 200)` sends the JSON text of a value as
`application/json`.

## `Server`

`host`, `port` (the one it took), `stop()` (it takes no more requests; the ones being answered end) and `wait()`
(until it is stopped).
