---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [coding.md, ../README.md]
---
# Tutorials: how a lesson of Nuclear University is written

What a user reads is one of four kinds of document, each for one need ([Diátaxis](https://diataxis.fr/)). A document
is one kind only; a page of the site lists a platform's documents under these four names.

| Kind | The reader wants to | Where it lives | On a platform's page |
|---|---|---|---|
| Tutorial | learn, by doing | `docs/08-guides/` of the project it teaches; listed in Nuclear University | Learn |
| How-to guide | get one job done | `docs/08-guides/` | Do a task |
| Reference | look up an exact fact | `docs/07-reference/` | Look it up |
| Explanation | understand why | `docs/08-guides/` | Understand |

## The tracks

Nuclear University (`/university` of the site) has a track for the language and one per platform. Its structure is
`[university]` of `website/site.toml`: a lesson with no `page` there is not written yet. A track is **one app, grown
a lesson at a time**: lesson 1 is the platform's onboarding, and each next lesson starts from the app the one before
left. A lesson is the file `lesson-<topic>.md` (a name no other project's lesson has); a how-to guide that already
teaches a step in order (contracts, agents, Genkit) is the lesson, never written twice.

**What two platforms write the same is one lesson.** The domain and the state of an app are the same Nuclear on
mobile and on the web: that lesson lives once in the framework's `docs/08-guides/` (`lesson-state.md`), both tracks
list it, and only the step that touches a view has a line per platform.

## A lesson

1. **One path, chosen by the author.** No options, no "you can also": the reader follows, and it works
   ([Canonical](https://canonical.com/blog/the-idea-of-a-tutorial)).
2. **It starts with what the reader will have** ("By the end you have an API that ...") and what is needed: the
   lesson before, and what must be installed.
3. **Every step shows something**: a command and its real output, or a file and what changed on the screen. A step
   never ends without a result the reader can compare with theirs.
4. **Do, then one sentence of why.** The explanation is a link to the guide or the reference, never a paragraph in
   the lesson ([Diátaxis: tutorials](https://diataxis.fr/tutorials/)).
5. **Made with the tools**, as any product (root rule 13): `nuclear new`, `gen`, `make`, `add`; only the logic that
   is the lesson's subject is typed.
6. **It is run, not trusted**: every command and output of a lesson was run when it was written, and the app the
   track leaves is an example of its platform (`examples/university/<app>_lessons`, with its golden output), built
   by `cargo test`. A lesson whose code does not build is not published.
7. **Fifteen to thirty minutes**, numbered steps as `##` headings, the dialect never named in the steps (root rule 4).
8. **It ends with "Next"**: the next lesson, then the how-to guides and the reference of what it used.

## Publishing a lesson

Write the `.md` in its project's `docs/08-guides/`, then give its `page` to the lesson in `[university]` of
`website/site.toml`: the site shows it as a link instead of "Soon". A new lesson or track changes its lines of
`website/site.es.toml` too.
