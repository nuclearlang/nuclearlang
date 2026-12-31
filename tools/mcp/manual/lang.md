---
id: lang
title: The base language: what differs from TypeScript, Dart and Python
budget: 4500
---
# Nuclear for someone who knows TypeScript or Dart

| You would write | In Nuclear |
|---|---|
| `{ }` blocks, `;` | 2-space indentation, no `;` (a tab is N0002) |
| `function f(a: number): string` | `f(a: int) string` |
| `return x` at the end | the last line is the value; `return` only leaves early |
| `const x = 1`, `let`, `var`, `final` | `x = 1` |
| `new User("Ana")` | `User("Ana")` |
| `f(name: "Ana")`, `f({ name })` | `f(name = "Ana")` |
| `await load()`, `async` | `~load()` (the function becomes async by itself) |
| `&&` `\|\|` `!x` `===` | `and` `or` `not x` `==` (lists and maps compare by value) |
| `a.includes(x)`, `a.contains(x)` | `x in a` (also `key in map`) |
| `class User extends Person implements Named` | `User(name: string) : Person > Named` + block (the header is the constructor) |
| field `count = 0` | `count: int = 0` (a field always has its type) |
| `this.name` | `name`; `$name` when a parameter hides it |
| `interface`, `enum` | the shape decides: only signatures = interface; only names = enum |
| `if`/`switch` as a value | `x = if c` / `x = match v` + indented branches (`pattern -> value`, `_` else, `is Type ->`; an arm's value may be `match r` + its arms below, or `throw Error(...)`) |
| `try/catch (e)` | `try` / `catch e` / `finally` |
| `` `Hi ${name}` `` | `"Hi ${name}"`; `r"\d+"` raw |
| `if (items)`, `if (user)`, `if (n)` | a condition is a boolean (N0123): `if not items.isEmpty`, `if user != null`, `if n != 0` |
| `Math.pow(a, b)` | `a ** b`; `a ~/ b` integer division |
| `import` | none for the target's libraries; `use path{ a, b }` for others |

`x!`, `x?.y`, `x ?? y`, `c ? a : b` are the same.

```nuclear
// enum
Role
  user
  admin("administrator")

// a class: header = constructor, each parameter a field
User(name: string, role: Role = Role.user) > Named
  visits: int = 0

  describe() string
    "${name} (${role})"

twice(n: int) int = n * 2

main() void
  users = [User("Ana"), User("Luis", role = Role.admin)]
  for u in users
    print(u.describe())
  kind = match users[0].role
    Role.admin -> "admin"
    _ -> "user"
```

- Types: `string int double number boolean void bigint bigdouble` (`bool` is `boolean`; `str`, `float` are N0220), `T[]`, `<K, V>` (map), `T?`, `A | B`,
  `(a: int) => T`. Literals: `1_000`, `[a, ...b]`, `{ key: value }`, `0..10` (0 to 9), `"""` multi-line.
- Lambdas `x => x * 2`; a block as last argument: `items.forEach(item)` + indented block; a block as a named
  argument: `onTap = () =>` + indented block, with no `,` after its last line.
- Parameters with a value (`x?: T`, `x: T = v`) go after the required ones (N0122); a dependency is never named
  like a method of its class (N0102).
- Names: PascalCase types, camelCase the rest; no visibility words. `//` comments; the one above a declaration is
  its doc comment.
- Errors are values: `Result<E, T>`, `Ok(v)`, `Err(e)` (`manual("lang-results")`).

## The library is Nuclear's

`xs.length`, `xs.add(x)`, `addAll`, `remove`, `s.upper()`, `lower()`, `trim()`, `join`, `split`, `map`, `filter`,
`x in xs`, `not xs.isEmpty` (no `isNotEmpty`), `xs.sorted((a, b) => b - a)`; `replace` changes the first occurrence,
`replaceAll` every one. A target's name (`push`, `len`,
`toUpperCase`, `contains`) is an error with the Nuclear name as its fix. Helpers without `use`: `chunk`, `uniqBy`,
`partition`, `orderBy`, `zip`, `camelCase`, `pick`, `get`, `merge`, `memoize` (functions, never members).
A target library's class (from `install_dependency`) is written as the library names it: `defs_show` before using it.

The compiler corrects habits (`N0022` with the Nuclear form): apply its `fix`.
