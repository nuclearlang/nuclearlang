---
id: lang-results
title: Results: Result, Ok, Err, propagation, ~
budget: 2500
allow: [N0106]
---
# Results

An operation that can fail returns `Result<E, T>` (error first): `Ok(value)` or `Err(error)`, always written.

- **Propagation.** Inside a function returning `Result`, `x = call()` takes the value of an `Ok`; an `Err` ends the
  function with that error. A call on its own line propagates too. Async: `x = ~load(id)`.
- **Not where a part may not run** (right of `and`/`or`/`??`, ternary branches, `else if`/`while` conditions):
  assign it to a variable first.
- **A function that does not return `Result`** cannot drop one (`N0108`): `match`, a typed variable
  (`r: Result<E, T> = call()`), `.error(...)` on its own line, or return `Result`.
- **Error type must match** (`N0109`): `call().error(e => Err(AppError(e)))`.

| I want to | I write |
|---|---|
| log and keep propagating | `call().error(e => log(e))` |
| recover | `call().error(e => defaultValue)` |
| transform the value | `call().ok(v => v.name)` |
| both branches | `match call()` + `Ok(x) ->` / `Err(e) ->` |
| keep the Result | `r: Result<E, T> = call()`; then `r.isOk`, `r.value`, `r.error` |

```nuclear
buy(id: string) Result<string, string>
  user = ~findUser(id)
  stock = checkStock(id).error(e => log(e))
  Ok("${user.name} x${stock}")

greet(id: string) string
  match ~findUser(id)
    Ok(user) -> "hi ${user.name}"
    Err(e) -> "error: ${e}"
```

- `~` before every call of a repository, use case, facade alias, agent or model, once (`N0222` without it); a
  member right after it needs parentheses: `(~books.byAuthor(a)).length`. `~` on a call that awaits nothing is
  `N0224`.
- A test keeps the Result: `found = ~books.byId(1)` then `found.isOk`, `found.value`.
- A callback returns `Ok`/`Err` in all its branches or none (`N0111`).
