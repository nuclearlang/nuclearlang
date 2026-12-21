---
id: client/state
title: state model and statemanager (mobile, web): the states of a screen
kinds: [state, statemodel, statemanager]
platforms: [mobile, web]
budget: 2500
---
# state model

In `presentation/<screen>/state_models/`, no word, alone in its file: the name and ONE line of states. Each field is
a state; a `boolean` is a state without data. Never fields below, never its manager in the same file.

```nuclear
// The states of the characters screen.
CharactersState
  (full: Character[], error: CharacterError, loading: boolean)
```

# statemanager

In `presentation/<screen>/managers/`. `@stateModel(S)` above it (no generics); dependencies in the line under the
name; the lines under them run when it is created. Each method emits ONE state.

```nuclear
@stateModel(CharactersState)
statemanager CharactersManager
  (characters: CharactersComponent)
    loadPage(1)

  @state(CharactersState.loading)
  loading()

  @before(loading)
  @state(CharactersState.full)
  loadPage(page: int) Result<CharacterError, Character[]>
    ~characters.getPage(page)
```

- `@state(S.x)`: the method's value is emitted as `x`; an `Err` emits `error` (a state named `error`).
  Without a body it emits the state with its parameters. `@before(m)` / `@after(m)` run another method around it.
- It gives what its state holds (`full: Character[]` → `Result<E, Character[]>`). A `boolean` state takes no value:
  a method without body (`@state(S.saved) saved()`), called once the `Result` is handled (`Ok(_) -> saved()`) (N0216).
- It calls only its component's facade (`~characters.getPage`), never a repository or a use case.
- The view reads it with `<State>Builder<Manager>` (mobile) or `<State>Builder` (web), one callback per state.
