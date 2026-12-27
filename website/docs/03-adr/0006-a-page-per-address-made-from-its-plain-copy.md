---
status: accepted
date: 2026-12-27
deciders: Julian Molina
related: [0005-motion-in-css-and-a-plain-copy-of-every-screen.md, ../01-product/roadmap.md]
---
# ADR-website-0006: Each address has its own page, made from its plain copy after the bundle

## Context and problem
Every address but `/` answered 404 on GitHub Pages (the app opened from `404.html`), so no search engine indexed it
and a shared link had no card; `/` had only a title and an empty `#root`. The plain copies of ADR-website-0005 were
indexed in their place. The web platform writes no page per route yet.

## Decision
1. **`tools/pages.mjs`, run after `vite build`, writes `<address>.html`** for every plain copy: the app's
   `index.html` with the copy's head (title, description, canonical, Open Graph, JSON-LD) and its text inside `#root`,
   hidden for two seconds: the app replaces it when it starts, so a reader sees no change. It also writes `404.html`.
2. **The canonical of a plain copy is the app's address**, and the sitemap lists only those addresses. This supersedes
   that part of point 2 of ADR-website-0005; the copies stay for readers and models without JavaScript.
3. **One social image** for the whole site, `public/card.png`; the home page's title and description for a search
   engine are `searchTitle` and `searchText` of `site.toml`.

## Options considered
1. A step of the site after the bundle, from what `content.mjs` already writes (chosen): no change of the platform.
2. The web platform prerenders each route (spec 019): still the right end for every Synapsis web app; when it is there,
   `tools/pages.mjs` goes away.

## Consequences
- Positive: each address answers 200 with its own head and text.
- Negative: the text is that of the plain copy, not the screen's own HTML; only English has addresses.
