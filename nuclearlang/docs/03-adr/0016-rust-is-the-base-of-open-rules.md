---
status: accepted
date: 2026-12-30
deciders: Julian Molina
---
# ADR-lang-0016: An open rule of the language follows Rust; a condition is a boolean

## Context and problem

`if items` checked clean and meant three things: an empty list is true in TypeScript, false in Python, and Dart does
not compile it. The rule was open, as others will be: each one asked the user again.

## Decision

**When a rule of the language is open, Nuclear does what Rust does** (the user's decision, 2026-12-30). What the
reference or an accepted ADR already decides stays as it is.

First use: **a condition is a `boolean`** (N0123): of an `if`, a `while`, `c ? a : b`, an `if` inside a list, and what
`not`, `and` and `or` take. The diagnostic says what to write (`not items.isEmpty`, `n != 0`, `user != null`).

## Consequences

- A program that used a list, a text, a number or an object as a condition no longer builds. None of the platform did.
- A value whose type is not known (`any`, a library's) and a `boolean?` are not judged yet (the roadmap).
