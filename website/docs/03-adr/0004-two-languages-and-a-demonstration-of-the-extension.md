---
status: accepted
date: 2026-12-21
deciders: Julian Molina
---
# ADR-website-0004: The site in English and Spanish, and the extension as a demonstration in HTML

## Context and problem
The user asked for a home page with a playground, an install line to copy, a simple diagram, the extension's features
inside a working copy of its interface, and the site in Spanish and English. The home page had six cards of text and
screenshots that showed parts of the extension that no longer exist, and the site was in English only.

## Decision
1. **Two languages.** `site.toml` and `studio.toml` stay the English source. `site.es.toml` is a dictionary: the English
   text and its Spanish. The build writes a file of each language and **fails on a text with no translation and on a
   translation of no text**. English is the default; the reader's choice is kept in the browser.
2. **The documentation stays in English** ([ADR-platform-0001](../../../docs/03-adr/0001-english-everywhere.md)): in
   Spanish, its pages say so. What a command or the compiler answers is never translated.
3. **The extension is a demonstration, not screenshots.** Its interface is drawn in Nuclear and used with a click or
   the keyboard. Its people, runs, times and numbers are examples, and the window always says so: this completes rule 4
   of [ADR-website-0001](0001-the-site-sells-the-idea.md). The code in it, its errors and their fixes are the
   compiler's, and the icons are read from the extension's source. A tool that is not built is not shown; one that is
   experimental says it.
4. **The playground is not edited by the reader.** Its samples are built, and those of the language run, when the site
   is built. The compiler has no build for the browser.

## Options considered
1. A flat dictionary by English text (chosen): one place per text, no second copy of the structure.
2. A `site.es.toml` with the shape of `site.toml`: every list twice, in the same order, to keep in step by hand.
3. Addresses by language (`/es/...`): readable by search engines, but the platform writes no page per route yet
   ([roadmap](../01-product/roadmap.md)).
4. New screenshots: true for a day, one set per language, and nothing to try.

## Consequences
- Positive: a page is never half translated; the demonstration follows the icons and the compiler on its own.
- Negative: a changed English text needs its Spanish in the same change; a new tool of the extension needs its panel; a
  search engine sees only the English site.
