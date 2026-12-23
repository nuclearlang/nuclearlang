---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [../07-reference/backend.md, lesson-backend-tests.md]
---
# Lesson 6: the same API in TypeScript

By the end the app of [lesson 5](lesson-backend-tests.md) is a TypeScript server that passes the same 13 tests and answers
the same JSON, and not one `.nuc` file changed. To run it you need Node.js 20 or later.

## 1. Change the dialect

One word of `config.nuc`:

```nuclear
synapsis(platform = "backend", dialect = "nestjs")
```

## 2. Build, install and test

```sh
nuclear build        # the TypeScript app in build/
nuclear install      # npm install
nuclear test         # tests 13, pass 13
```

## 3. Run it

```sh
nuclear run          # http://localhost:3000
curl -X POST localhost:3000/projects -H 'content-type: application/json' -d '{"name":"Home"}'
# {"id":1,"name":"Home","closed":false}
curl -X POST localhost:3000/todos -H 'content-type: application/json' -d '{"title":"Paint the door","completed":false,"projectId":1}'
curl -X POST localhost:3000/todos/1/complete
curl -X POST localhost:3000/todos/1/complete
# {"status":409,"message":"todo 1 is already completed"}
```

The routes, the statuses and the bodies of the errors are the ones of lessons 2 to 4: what a client sees never
depends on the dialect.

## 4. Go back, or stay

`dialect = "fastapi"` and `nuclear build` give the Python app again. The next lesson works with either; the lessons
show the first.

## Next

- [Lesson 7: keep the data, migrations](lesson-migrations.md).
- What each dialect writes from a kind: the references of [fastapi](../../../../../nuclearlang/dialects/python/docs/07-reference/fastapi.md)
  and [nestjs](../../../../../nuclearlang/dialects/typescript/docs/07-reference/nestjs.md).
