---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [../07-reference/web.md, lesson-guards.md]
---
# Lesson 5: a library of npm

By the end the page of a todo has a button that copies its title, made with a package of npm called from Nuclear.
You need the app of [lesson 4](lesson-guards.md).

## 1. Add it

```sh
nuclear install
nuclear add copy-to-clipboard
```

```text
defs/typescript/copy-to-clipboard/4.0.2: 2 symbols, 1 classes
```

The command installs the package, writes it in `config.nuc` and generates its type definitions in `defs/`:

```nuclear
dependencies(
  "copy-to-clipboard@^4.0.2",
)
```

## 2. Look up what it gives

```sh
nuclear defs search copy --dialect react
# copy    function   copy-to-clipboard    copy-to-clipboard@4.0.2
```

## 3. Use it

Its names are used as they are: no import is written. In `todo_detail.nuc`, after the `p` of the article:

```nuclear
button(onClick = () => copy(todo.title), children = "Copy the title")
```

## 4. Run it

```sh
nuclear check --json      # []
nuclear run
```

Open a todo, press "Copy the title", paste anywhere.

## Next

- [Lesson 6: test it](lesson-web-tests.md).
- `nuclear remove <package>` takes a library out; a version is `nuclear add <package>@<version>`.
