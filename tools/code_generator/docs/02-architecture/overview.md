---
status: accepted
owner: Julian Molina
updated: 2026-11-18
related: [tools/code_generator/src/generate.rs, tools/code_generator/src/scaffold.rs, tools/code_generator/src/context.rs, tools/code_generator/context/, tools/code_generator/platforms/, nuclearlang/docs/07-reference/dialects.md, nuclear-synapsis-framework/docs/08-guides/generators.md]
---
# The code generator: overview

The crate `nuclear-codegen` writes files into a project for three commands. `nuclear gen` writes finished code
from data; `nuclear make` writes a skeleton of one kind; `nuclear new` the files of a new project. The crate writes
and reports `(Wrote::Created | Kept, path)`; the command (`tools/cli/src/framework/mod.rs`) parses and prints. Both write Nuclear only, and neither overwrites a file. What a user types and gets is in
[the generators' guide](../../../../nuclear-synapsis-framework/docs/08-guides/generators.md).

## `gen`: from a resource's data to files

```
 --fields | --from-json | --from-spec        generators.toml of the platform  +  [layout] of its platform.toml
        │ fields, models, page                [[generators.<what>]]  [gen]
        ▼                                              │
   Resource / UseCase ──► context (values) ──► plan: one (path, text, merge) per piece ──► write
                                                                                           created | kept | added to
```

1. **The fields** (`gen_command` of the command, `generate.rs`):
   - `--fields "id:int name:string origin:Origin?"` → `parse_fields`; rules follow the type
     (`email:string@email@maxLength(255)@unique`): the model writes them (`@email`), the entity's column takes
     `length` and `unique` (`column`), the create and update use cases answer a `Conflict` for a taken unique value,
     and the samples of the tests keep them (`field_sample`, `valid_text`).
   - `--source contract[:<name>]` → `from_contract`: the model of the app's `contracts/<name>/contract.json`, the
     repository of the controller that answers it, the input its create and update take (with its rules) and the
     method of each action (`delete` → `remove`); no fields are given and no model or repository is written (the
     contract has them).
   - `--from-json <file|url>` → `from_json`: a nested object becomes a model `<Name><Key>` (`object_model`,
     `nested`), a list under a key of a paged answer gives `<Name>Page` (`list_key`: `results`, `items`, `data`, `content`, else the one list of objects whose neighbours are a page's: `total`, `page`, `next`..., and no `id`), `null` an optional field, a key that is not
     the field's camelCase name gets `@key` (`json_key`). A url is fetched with `curl` (`fetch_text`) and also gives
     the API's base and path.
   - `--from-spec <spec.md>` → its example answer (`spec_json`), else its `Key | Type | Description` table
     (`from_spec`); a table with objects it does not detail reads the API's answer from the spec's `GET <url>` line
     (`spec_url`).
2. **The checks, before anything is written**: every name given to `make` or `gen` (a component, a screen, a
   resource, a use case) is snake_case, starts with a letter, has no `_` at either end nor two together, and is no
   reserved word of Nuclear or of the project's target (`generated_name` in the CLI: `_global`, `users_`, `if`, and
   `global` with `fastapi`, are refused with what to write instead, never made into a folder); every type a field names is basic (`BASIC`), a model of the same
   answer or declared in the project (`nuclear_transpile::map::inventory`); a database resource takes only columns
   of basic types (a relation is written by hand) and has no generated `search` (which column is searched is a
   decision); the actions are of `ACTIONS`; the platform has pieces for the source (`when = "rest"` / `"db"`:
   mobile and web read APIs, a database resource is backend only); a name another file declares is refused (N0303).
3. **The context** (`context(&Resource)`, `usecase_context(&UseCase)`): the values the templates read. `Name`/`name`,
   `Names`/`names` (`plural`, or `--plural`), `component`/`Component`, `fields`, `data` (the fields without the
   key), `models`, `rest`/`db`/`contract`, `restScreen`, `restList`, `contractScreen`, `path`, `baseUrl`,
   `connection`, `paged`, `Page`, `items`, `idType`, `actions.<action>`, `each_action` (with `method`),
   `screen`/`Screen`, `uniqueField`, each field's `rules`, `unique`, `column`, `required`, `label`, `keyboard`, and
   the samples the tests use (`sample_of`, `sample`, `sample2`, and `json`, `json2` for a request's body); a contract's resource adds what its pieces need
   (`contract_values`: `Repository`, `Error`, `Input`, `inputFields`, `formFields`, `listCall`, the samples of the
   item, the input and the form, and what the integration test writes). The whole list is in
   `nuclearlang/docs/07-reference/dialects.md` and at the top of the backend's `generators.toml`.
4. **The plan** (`plan(dialect, what, ctx)`): for each `[[generators.<what>]]` piece of the platform, skipped when
   its `when` value is not true, once per item of its `each` list: the declaration's name (`name` rendered), its
   path (the `[layout]` place of its `kind` with `{component}`, `{screen}`, `{file}` = the name in snake_case), and
   its text (`template` rendered, then put in the canonical layout by `nuclear_syntax::fmt::format`).
5. **The write** (`write`): a missing file is `created`; a file that exists is `kept`; a `merge = true` piece (a
   facade, a repository, a controller) gets the members it lacks, each one whole (`members`: its decorators, its
   head line and its body, told by the head line), and says `added to`. `--dry-run` shows the plan and writes
   nothing. A component that does not exist is created first (`generators.component`).
6. **The `Http` connection** (`ensure_http`): a REST resource whose base url no connection of the app's
   `appConfig` file has gets one written with the platform's `[gen] http` form, or `http_named` (named after the
   component) when the app already has another; the repository then names it.

`gen usecase` (`UseCase`, `Route`, `parse_route`, `result_parts`): the signature of `exec` is read from the project
with `nuclear_transpile::map::shape`, never typed again. `--calls <Repository>.<method>` writes the use case too
(a method that answers no `Result` goes inside an `Ok`); `--route "<VERB> <prefix>[/<path>]"` adds its route to the
controller of the prefix, made when missing (a `{name}` of the path must be a parameter of the use case; the route
calls it with `~` only when `exec` awaits). A use case that is neither declared nor given `--calls` is refused with
the place and the form to write it.

A contract's resource (mobile) writes a use case per route, the facade's aliases and, with `--screen`, the client
validated by hand first: the state (`full`, `editing`, `error`, `loading`), the manager (`load`, `edit`, `save`,
`remove`, each message an event), the form with the input's rules and its form manager, the screen (the list, the
form as its `editing` state, the delete confirmation, the `EventListener`s), the tests (`@mock` of the contract's
repository) and an integration test that adds, changes and removes one against the running backend (its own row: what the
backend already holds stays).
`gen connection [component]` (`connection_context`) writes the settings screen of the backend's address: it is
changed and kept on the device and tested with the contract's first GET that needs no value. `--outline` prints,
after writing, what each file declares without bodies (`outline`): an agent calls it without reading the files;
`nuclear contracts update` and `nuclear new --backend` print the contract's the same way.

`gen docs [--about "<text>"]` (the CLI's `framework/docs.rs`, templates in `context/generated/`) writes from the
code a project's README (its commands with the real address, its endpoints or screens, components, backends,
tests), the map in `docs/02-architecture/overview.md` and, in a workspace, the workspace's README, each between
`<!-- nuclear:<name> -->` markers so what the user wrote stays.

`gen inspect` prints what the project has as JSON: its platform and dialect, its components with their declarations
(`kind`, `name`, `file`), what is outside a component, and the generators of its platform.

## `make`: one skeleton of a kind

| Project | Where the skeleton is | Code |
|---|---|---|
| Mobile | Rust templates in `scaffold.rs`: project, component, screen (`--manager`, `--state`, `--route`), statemanager / statemodel (`presentation`), stateful, usecase, repository, model, service, aggregate, config, test, event, widget, guard, global, page (`--route`, `--not-found`), integration | `make` of the command; `component`, `screen`, `config`, `in_component`, `test`, `shared`, `presentation`, `app_wide` of `scaffold.rs` |
| Backend, web | The `[skeletons]` entry of the kind in the platform's `generators.toml`, written at its `[layout]` path, with `{{Name}}`, `{{name}}`, `{{Component}}`, `{{component}}`, `{{table}}`, `{{Base}}` filled. An entry may be a table: `place` (the kind whose `[layout]` path it takes), `suffix` (the end the name always has: `make repository billing Invoice` → `InvoiceRepository`; `{{Base}}` is the name without it), `with` + `with_name` (the kind written with it when the project declares none of that name: a repository's entity, a graph's state, a state manager's state model). After writing, `make` names the plugin of a kind the project has not enabled | `make_from_layout` of the command |

`scaffold.rs` also holds the files of a new project (`project`, `backend_project`, `web_project`, with `NewOptions`:
`websocket` and `token`, ADR-synapsis-0007/0008; `with_environment` adds the `.gitignore` and the `.env` of the
defaults the code's `env()` calls read, found with `nuclear_transpile::contract::env_uses`, spec 021), the name helpers
`snake` / `pascal`, and `write`, which never overwrites. Names are given in any case and normalized.

## `new`: the context documents (`context.rs`, spec 016)

`context::documents(Project)` fills the templates of `context/` (embedded, one per file a new project gets:
`AGENTS.md`, `CLAUDE.md`, `docs/` in layers) with what is known: the name, platform, dialect and its chain
(`{{stack}}`), today (`today`, UTC), the `nuclear` commands of the platform (`commands`), the top folders and the
kind → file table of the platform's `[layout]` (`folders`, `{{layout}}`). The command
(`framework::new_agent_files`) writes them with `scaffold::write` (a file that exists is kept), then appends the
NuclearLang section with `agent::init`. Test: `every_template_is_filled_and_short` (no placeholder left, each under
150 lines).

## The data of a platform

`tools/code_generator/platforms/<platform>/generators.toml`, found by the loader through `Home.generators` /
`Loader::generators_file` (an installation: `<install>/generators/`). The place of every kind's file is `[layout]`
of the platform's own `platform.toml` (`nuclear-synapsis-framework/platforms/<platform>/`), which keeps only
`[platform]`, the decorators' tables and `[layout]`.

| Section of `generators.toml` | What it gives | Backend | Mobile | Web |
|---|---|---|---|---|
| `[skeletons]` | what `make <kind>` writes | yes | no (`scaffold.rs`) | yes |
| `[gen]` | the forms of the `Http` connection (`http`, `http_named`) | yes | yes | yes |
| `[[generators.component]]`, `[[generators.resource]]`, `[[generators.usecase]]` | the pieces of each `gen` command | yes | yes | yes |

The templates are Nuclear, the same for every dialect of the platform: nothing here names a dialect.

## Tests

- `generate.rs`: `a_spec_gives_its_example_answer_and_its_url`, `plurals_and_fields`,
  `an_example_answer_gives_the_models_and_the_page`, `a_page_is_told_by_its_neighbours_not_by_the_name_of_its_list`, `a_route_is_a_verb_a_prefix_and_a_path_of_the_parameters`,
  `a_merge_adds_whole_members`, `a_spec_table_gives_the_fields_or_says_what_is_missing`.
- `tools/cli/src/framework/mod.rs` (crate `nuclear-cli`): `a_generated_resource_compiles_with_every_dialect`,
  `make_writes_every_kind_where_the_platform_says`.
- `scaffold.rs`: `names`, `every_skeleton_parses`, `every_new_project_compiles_with_its_dialect`.

## Who calls it

- A person or an agent in a shell: `nuclear gen`, `nuclear make` ([the CLI](../../../cli/AGENTS.md)).
- The MCP server: `gen_inspect`, `gen_component`, `gen_resource`, `gen_usecase`, `gen_screen`, `make` and
  `api_inspect` (its set `generators`) run these commands ([the MCP server](../../../mcp/AGENTS.md)).
- The Nuclear Builder's *Generate* stage: `nuclear gen resource` for each resource a spec names, before any agent works
  ([the Nuclear Builder](../../../../extensions/tools/nuclear-builder/AGENTS.md)).

The state manager that `make screen` (and `make statemanager`) writes loads `Ok([])`: it calls no use case,
because a component made by `gen resource` has none of the skeleton's (`hello` exists only in a component made by
`make component`). The user replaces it with a call to one of the component's aliases.
