---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [overview.md, ../../AGENTS.md, ../08-guides/README.md]
---
# The tutorial

A list of exercises in the order the language is learned, as the exercises of a language's own course are: each one
is small code that is not right yet, a text that teaches the one rule it needs, and tests that say when it is solved.

## An exercise

`Exercise` of `src/lessons/types.ts`, in a topic (`Topic`) of `TOPICS` (`src/lessons.ts`: `basics.ts`, `data.ts`,
`more.ts`, in that order).

| Field | What it is |
|---|---|
| `id` | `<topic>/<name>`: also the key of the learner's progress, so it is never renamed |
| `title`, `text`, `hint` | English and Spanish; `code` between backticks, `**strong**` between stars, nothing else |
| `starter` | the code the learner starts from: it runs or fails, and does not pass |
| `solution` | code that passes every case; the page's **Solution** puts it in the editor |
| `cases` | the tests (`Case`) |

A `Case` is `call` (an expression), `expect` (what `print` shows for its value), `before` (lines run before the call:
an object, a helper) and `hidden`. A case with no `call` compares everything the program prints with `expect`.

The topics: start, variables, functions, conditions, loops, texts, lists, maps, classes, enums and `match`, errors as
values, values that may be missing, functions as values, asynchronous code, challenges.

## The judge

```
Test (Ctrl+Enter): { test, code, id }
        ▼
judge(exercise, code, folder, start)        judge.ts: one `nuc -` run per case, in order
   program(code, case) = the learner's code
                         the case's `before` lines
                         playgroundAnswer = <call>
                         print(MARK)
                         print(playgroundAnswer)
        │  each case ──► { verdict, index }  ──► its card: input, expected, your result, what it printed, the error
        ▼
{ judged, verdicts, solved }  ──► the summary, Next exercise; `solved` kept in the progress
```

- **A case is its own process**, so one case's failure or state never reaches the next, and the tests need nothing
  from the language (no test framework in the learner's code).
- **The mark** tells what the learner's code prints (before it) from the answer (after it): a `print` left in the
  code to look at a value does not fail a test, and is shown as *Printed*.
- **A verdict** (`Verdict`) passes when the run ended with code 0, the mark was reached and the answer is `expect`.
  It carries the error the interpreter wrote. A case that takes more than `LIMIT` (5 seconds) is stopped and says so;
  **Stop** ends the case that runs and no other starts (`Control`).
- **A hidden case** gives a verdict with no call, no expected value and no answer: only passed or failed.
- **No interpreter**: the first verdict has `missing`, the judging ends, the page says to run `nuclear update`.

## What is kept of the learner

In the extension's global state, so it is there in the next session and in every window:

| Key | What |
|---|---|
| `nuclear.playground.at` | the open exercise's id; `''` is free play. Never set: the first exercise for someone who never used the page, free play for someone who has code there |
| `nuclear.playground.progress` | by exercise id: `code` (what the learner wrote, kept at each change) and `solved` |
| `nuclear.playground.code` | the code of free play |

An id that is no longer an exercise is ignored (free play opens). **Start again** and **Solution** replace the code
as a typed edit: Ctrl+Z brings the learner's code back.

## The page

The list of lessons on the left (a mark on each solved one, the count and its bar; **Tutorial** in the bar hides it,
and it starts hidden under 900 px), the code in the middle, and on the right the lesson (its text, **Hint**,
**Solution**, **Start again**) over two tabs: **Tests** (the summary, **Next exercise**, a card for each case) and
**Output** (what **Run** prints: the code as it is, with no test). The page gets each exercise's texts in its
language, its starter, its solution and how many cases it has: the cases stay in the extension.

## A new exercise

Add it to its topic, with both languages. `npm test` (with `cargo build -p nuclear-interpreter`) fails when its
solution does not pass a case, when its starter passes them all, or when a text is missing.
