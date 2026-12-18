---
id: plans/change
title: "Plan: one more thing in what exists (a field, a method, an action), or taking it out"
budget: 1500
---
# Plan: a change to what exists

1. `gen_inspect`: the declaration as the project names it; read it and who uses it.
2. A new action of a resource: `gen_resource` again with the action (only what is missing is added).
3. A field: change the file that declares it; `check` names every file that must follow. An entity's field ends
   with `migrate {action: "make"}`, read, `migrate {action: "up"}`; a client: `contracts_update`.
4. A rename: change the name everywhere it is written as a word, `check` and `test` before and after; a column or
   table: `migrate {action: "make", rename: ["old=new"]}` keeps the rows.
5. Taking out: the uses first, the declaration last, `check` after each step.
