---
id: inventory
title: "The inventory the user approves before anything is written (start_build inventory)"
budget: 1200
---
# The inventory

Before the first tool that writes, call `start_build` again with the same arguments and `inventory`: a Markdown
checklist of what will be made. The user approves it (or the preview's `confirm` token after their yes); until
then every tool that writes refuses.

```markdown
- [ ] Projects: <name> (<platform>, <dialect>)
- [ ] Resources: <Name>: <field>:<type>@<rule> ...
- [ ] Endpoints: <VERB> <path> → <answer>, <errors>
- [ ] Screens: <screen>: <what it shows and does>
- [ ] Generators: <the tool calls of the plan>
- [ ] Tests: <one per acceptance criterion>
- [ ] Deliverables: <check, test, analyze, run, release, README>
```

At the end, the same checklist with each item marked and its evidence: the command and what it answered.
