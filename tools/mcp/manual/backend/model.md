---
id: backend/model
title: model (backend): what the API reads and answers, validated
kinds: [model]
budget: 2000
---
# model

In `domain/models/`, no kind word. Only fields; the rules above them are the validation.

```nuclear
// What a client sends to create a task.
NewTask
  @minLength(1)
  @maxLength(200)
  title: string
  @min(1)
  @max(3)
  priority: int = 2
  dueDate?: DateTime
```

- Rules: `@required @minLength(n) @maxLength(n) @min(n) @max(n) @pattern(r"...") @email @url`. An invalid body
  answers 400 with one reason per field (`field`, `rule`).
- A value's JSON type is its field's: `"30"` is not an `int`, `1` not a `boolean`; `bigint` / `bigdouble` are
  JSON texts (`"0.3"`). An optional field (`T?`) left empty answers `null`.
- Built in code (`NewTask(title = "")`) it is checked too and throws.
- Several models may share one file, each with its doc comment.
