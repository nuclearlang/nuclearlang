---
id: client/usecase
title: usecase, appcomponent, service (mobile, web)
kinds: [usecase, appcomponent, service, aggregate]
platforms: [mobile, web]
budget: 2000
---
# usecase

In `domain/usecases/`. One method `exec` returning `Result`; dependencies in the line under the name.

```nuclear
usecase GetPageUseCase
  (repository: CharacterRepository)

  exec(page: int) Result<CharacterError, Character[]>
    data = ~repository.getPage(page)
    Ok(data.items)
```

- Mobile: `@requires(internet = true)` above `exec` fails fast offline; `@acl(roles = ["admin"])` checks the session.
- One that only calls a repository method: `gen_usecase` with `calls: "Repo.method"` writes and wires it.

# appcomponent

`components/<c>/<c>_component.nuc`: only aliases, never bodies, signatures or constructor parameters.

```nuclear
appcomponent CharactersComponent
  getPage() = GetPageUseCase.exec
```

# service, aggregate

`service Name` + `(deps)`: shared rules, called from use cases; `aggregate`: several repositories for one use case.
