---
status: accepted
date: 2026-12-22
deciders: Julian Molina
related: [0003-libraries-of-the-target-through-nuclear-add.md, ../01-product/roadmap.md]
---
# ADR-website-0005: The motion is CSS, and every screen has a plain copy for crawlers

## Context and problem
The site must load fast and be found by search engines and AI models. `motion` was a third of the bundle
(157 kB gzipped with it, 128 kB without) for two effects: blocks that come up when a page opens and blocks that fade
in as they scroll into view. Browsers now run scroll-driven animations in CSS (`animation-timeline: view()`), which
ADR-website-0003 lacked. And a crawler that runs no JavaScript saw only the documents' plain pages: not the home page,
the tools nor the platforms; the sitemap listed the app's addresses, which answer 404 on GitHub Pages.

## Decision
1. **The motion is CSS** (`public/styles.css`): `rise` is a keyframe animation with a delay per position, `reveal` a
   scroll-driven one where the browser has it (elsewhere the block is simply there); less motion asked, none given.
   `motion` is removed (`nuclear remove motion`) and `Reveal` with it. This supersedes points 1 and 2 of
   ADR-website-0003; `copy-to-clipboard` remains the site's library of the target through `nuclear add`.
2. **Every page and screen has a plain copy** (`/static/<route>.html`, written by `tools/content.mjs` from the same
   data as the app): the home page, the tools, the platforms and the onboardings with the documents, each with a
   description, Open Graph, JSON-LD (`SoftwareApplication`, `TechArticle`, `HowTo`) and links to the other plain
   pages. They are their own canonical, and the sitemap lists them and `/`: the addresses that answer 200.
3. **`robots.txt` names the AI crawlers** it allows, and `llms.txt` links the plain home, tools and platforms.

## Options considered
1. CSS motion and plain copies written by the site's build (chosen).
2. A rendered `index.html` per route, written by the web platform's build: the right end (each address answers 200
   with its text, and the app takes over), but a capability of the platform, with a spec first; it stays in the
   roadmap, and then the plain copies' canonicals move to the routes.

## Consequences
- Positive: a smaller bundle; every text of the site readable without JavaScript; a sitemap of live addresses.
- Negative: a result in a search engine leads to the plain copy (it links to the app); Firefox without scroll-driven
  animations shows the blocks without fading them in.

## References
- [ADR-website-0003](0003-libraries-of-the-target-through-nuclear-add.md); [roadmap](../01-product/roadmap.md).
