---
spec: {{id}}
station: analysis
role: analyst
by: {{assignee}}
updated: {{date}}
---
# Analysis: {{title}}

## The request

{{request}}

The kind of request (its strategy): `{{strategy}}`. Platform: `{{platform}}`.

## The facts

| Fact | Source |
|---|---|
| {{fact}} | {{source}} |

## The resources

| Component | Name | Fields | Source | Actions |
|---|---|---|---|---|
| {{component}} | {{name}} | {{fields}} | {{resourceSource}} | {{actions}} |

## Acceptance criteria

1. {{criterion}} ({{checkedBy}})

## Out of scope

- {{outOfScope}}

## Limits and risks

- {{limit}}

## Open questions

See [questions.md](questions.md).
