---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [../02-architecture/overview.md, ../02-architecture/content.md]
---
# Roadmap

The pending work of the website. A done item is deleted. What the site found missing in the tools it is made with is
recorded in each tool's roadmap: the web platform (navigation by address, no DOM globals, a deploy story), the code
generator (a screen keyed by an `id` the model lacks, no single-object resource, no app-wide shared view), the
compiler (an arrow passed where a `void` callback is expected passes `nuclear check` and fails `tsc`).

## Half done

- **The site is published from the `nuclearlang.github.io` repository**, whose only file of substance is a workflow
  that checks out this tree's `main`, builds `website/` and deploys it: by hand, every day, or on a
  `repository_dispatch` of type `website`. The tree's CI (`.github/workflows/website.yml`) sends that dispatch after a
  green push to `main` with the secret `SITE_DISPATCH_TOKEN`, and skips it while the secret is not set. TODO(human):
  create it (decided 2026-11-18): a fine-grained token, owner `nuclearlang`, only `nuclearlang.github.io`, "Contents:
  read and write", saved as the secret `SITE_DISPATCH_TOKEN` of `nuclearlang/nuclearlang`.

## Untested

- **The interpreter's badge downloads from the latest release**: its files (`nuc-<os>-<arch>`) exist from 0.107.0 on.
  `installer/release/after-release.sh` downloads, checks and runs the one of the machine it runs on; the macOS and
  Windows lines of the badge were never pasted in a real terminal of those systems.

- **The Cursor page** says the VS Code extension runs in Cursor, as the user states; no Cursor was at hand to open it.
- The animations on Safari and Firefox: checked only in a Chromium browser (Brave, headless, desktop and phone
  widths) and in the tests (where they are skipped). The same for the copy button's mark (a CSS mask) and for the
  logos' colour per theme (an SVG `<img>` that reads `prefers-color-scheme`).

## Pending

- **Nuclear University** (2026-12-23): the lesson "Run Nuclear with nothing installed" of the language track has no
  page yet. The lessons' commands are not replayed by the build (only the onboardings' are): their final apps are
  examples of the platforms, built by `cargo test`. The web and mobile lessons were verified by their tests, not in
  a browser or on a device.
- **The app's addresses answer 404, and `/` is an empty `<div id="root">` to a crawler** (found 2026-11-20). Done
  in the site (ADR-website-0005): a plain copy of every page and screen under `/static/` with its meta, Open Graph
  and JSON-LD, a sitemap of the addresses that answer 200, `robots.txt` naming the AI crawlers. Left: the web
  platform's build writes a rendered HTML per route (`<route>/index.html`, its own head, the app taking over), a
  capability of the platform with a spec first; then the plain copies' canonicals move to the routes, and `/` gets
  its Open Graph and JSON-LD (its `index.html` comes from `config.nuc`'s `app()`, which has only title and description)
  ([spec 019](../../../docs/04-specs/019-launch-and-growth/tasks.md), phase 1: high priority).

- **The Spanish site has no address of its own**: the language is kept in the browser, so a search engine sees only
  English and a link cannot carry it. It needs the page per route above, then `/es/…`.
- **`nuclear add` right after `nuclear build` fails** (`synapsis-web` 404: the build writes `package.json` again without
  the runtime's local path). `nuclear install` first works around it. It belongs to the `react` dialect.
- **Example apps for the agent onboarding.** Its prompts (`[[onboarding]] prompts`: a todos API, an orders API, an AI
  agent endpoint, a notes app, a chat with Genkit...) have no app made from them yet, nor a page that shows what an
  agent writes for each. Asked by the user (2026-11-16) for later.
- **A publish can mix the new app with the old content for about ten minutes.** The bundle's name changes with each
  build, `content/*.json` keep theirs, and GitHub Pages caches them (`max-age=600`): a reader who loads the new app
  with a cached `home.json` of the shape before sees "Loading…" (`Cannot read properties of undefined (reading
  'map')`), until a reload without cache. Seen on 2026-11-16. The fix: each publish's content under a path of its
  own (`content/<version>/…`), which the app's repositories (written by `nuclear gen resource`, a fixed `--path`)
  cannot name today; it needs a way in the generator or the web platform to give the build's version to a path.
- **Old links break.** Every page has a new address (`/<project>/<reference|guide>/<name>`, e.g.
  `/nuclearlang/guide/README`); links to the old addresses (`/docs/language/...`, `/spec/...`) lead nowhere.
  TODO(human): redirects from the old addresses, or accept the break?
- **Nuclear Playground has no panel in the demonstration** nor a page in `/tools`: the extension has the tool since
  0.106.0 (a tutorial with tests since 0.107.0). To add: a `[[tools]]` entry, its panel in `studio/` with example data
  (a lesson, its code, its tests), its row in `[home.showcase]`.

