---
status: accepted
owner: Julian Molina
updated: 2026-12-23
related: [overview.md, ../03-adr/0002-onboardings-are-run-when-the-site-is-built.md]
---
# The content: `tools/content.mjs`, `site.toml` and `studio.toml`

`node tools/content.mjs` reads the tree named by `site.toml` `[source] tree` (`..`; `NUCLEAR_TREE` overrides it) and
fails if `nuclearlang/docs/07-reference/nuclear-base.md` is not there.

## Which files are pages

Every `.md` under a `docs/07-reference/` or `docs/08-guides/` of any project of the tree. Skipped folders:
`node_modules`, `target`, `build`, `dist`, `out`, `.git`, `.venv`, `.dart_tool`, `website`, `github-profile`,
`aprende`, `work`. The grammar page is made from `nuclearlang/docs/07-reference/grammar.ebnf`.

- **Route** = `/<project>/<reference|guide>/<name>`: the project is the folder that holds the page's `docs/`
  (`nuclear-synapsis-framework` is `synapsis`), the layer `07-reference` is `reference` and `08-guides` is `guide`, and
  the rest of the path is joined by `-` (`brief/dart` → `brief-dart`). `/nuclearlang/guide/README`,
  `/dart/reference/flutter`, `/mobile/reference/brief-mobile`. An address of `site.toml` is written as the page's path
  in the tree and turned into its route. The page's content file is the route with `--` for `/`.
- **Title** = the first `# ` heading.
- **Links**: a relative link to another page becomes its route; to any other file of the tree, its url on GitHub
  (`site.org` + `site.branch`); a GitHub url of the organization that is a page becomes its route.
- **Highlighting**: shiki, with `extensions/vscode/syntaxes/nuclear.tmLanguage.json` and the theme
  `extensions/vscode/themes/chernobyl-color-theme.json` (dark) and `github-light`.

## What it writes (into `public/`, ignored by git; `styles.css` is kept)

| File | Holds |
|---|---|
| `content/<key>.json` | one page: path, title, html, headings (levels 2 and 3), its source on GitHub, without the document's own header (status, owner, updated); key = the path with `/` → `--` |
| `content/site.json` | title, url, org, footer, the top links, the side menu, the texts of the interface (`ui`), Nuclear University (its tracks and lessons) |
| `content/search.json` | title, headings and words of every page |
| `content/home.json` | the home page: the install lines, the canvas, the layers of an app per platform, the examples drawn as diagrams, the ideas and numbers, the agent's cycle and fix, the backend onboarding's steps, numbers and file per dialect, the platforms in short |
| `static/diagram/` | the code as a diagram (`[home.diagrams]`): the extension's viewer (`extensions/tools/nuclear-diagrams/src/viewer.tsx`, bundled with esbuild) and a page per example and language with its `.nuclear/diagram.nucd`, written by `nuclear check`, and its files; an example is never copied by hand. `viewer.js` is a module; what exports (PDF, slides) is a chunk of its own, read when it is asked, and `alone.js` is the viewer an exported HTML page carries. The `nuclear` that builds the site must write that file (0.108.0 or later) |
| `content/studio.json` | the extension's demonstration: its tools with their icons, the apps' files (highlighted, with the compiler's errors), the example data |
| `content/{site,home,studio,tools,platforms}.es.json` | the same, in Spanish |
| `content/tools.json` | every tool: key, name, group, tagline, pitch, highlights, icon, logos, the demonstration's tool it opens (`studio`), whether it is experimental, its examples explained (panes of code or of a real terminal, and a diagram), how it starts (highlighted), its project on GitHub, its pages |
| `content/platforms.json` | every platform: its levels (boxes and flows), its pages, and its onboarding run again: the app, the steps with their real output, the shown file and what each dialect writes from it, the numbers |
| `logos/<name>.svg` | the logo of each `[logos]` entry, from `simple-icons` (CC0) or `devicon` (MIT), its brand colour per theme: a colour too dark for the dark theme (luminance under 0.08) or too light for the light one (over 0.7) takes the theme's text colour (an `<img>` SVG reads `prefers-color-scheme`) |
| `icons/<name>.svg` | each icon the site names, from `lucide-static` (ISC), stroked in the theme's accent the same way |
| `brand/<mark>.svg` | the animated marks of the ideas (`hook-*`) and of the install, the marks of NuclearLang's own tools (`mcp`, `http`, `atlas`: the logo's trefoil with a hub, a database, two arrows, a globe), from `tools/marks.mjs` |
| `static/<path>.html` | every page and screen as plain HTML (the home page `static/index.html`, the tools, the platforms, the onboardings, the documents): a description, Open Graph, JSON-LD, links to the other plain pages; its canonical is the app's address |
| `llms.txt`, `llms-full.txt` | the AI text of the home page and links to the plain home, tools and platforms; the briefs (`07-reference/brief/`), the platforms, the tools, then the side menu's sections; the full file carries the briefs and `nuclearlang/docs/08-guides/reference.md` |
| `<address>.html`, `404.html` | in `build/app/dist`, by `tools/pages.mjs` after `vite build` (ADR-website-0006): the app with the head and the text of the address's plain copy |
| `sitemap.xml`, `robots.txt` | every address of the app; every crawler allowed, the AI ones named |
| `install.sh`, `install.ps1` | copied from `installer/release/` |

## `site.toml`

- `[site]`: title, lead, tagline, `url` (`SITE_URL` overrides it), `org`, `branch`, footer.
- `[[top]]`: the links of the top bar (a path in the tree is a page; another, a screen: `/tools`, `/platforms/mobile`).
- `[[sidebar]]`: the side menu; each section lists pages by their path without `.md`. A `*` matches any part of a
  name; a pattern expands to the matching pages in order, without `README`s, each page once per section.
  The language's section lists the helpers of the language (`nuclear-synapsis-framework/lodash/docs/07-reference/functions`)
  right after the library: they are part of the language, so a reader finds them there and not under the framework.
- `[ui]`: the texts of the buttons and labels; a `Label(of = "<key>")` with no key here fails the build.
- The home page: `[[home.actions]]`, `[home.hero]`, `[home.install]` (`systems`: a tab each with its `logos` and its
  `command`, `{{site}}` replaced by the url), `[home.layers]` (per platform, where a call `enters`, what it `reaches` and
  its `nodes` top to bottom, each a `kind`, a `file` of the onboarding's app, its `text` and the `rule` the compiler
  checks; a file the onboarding does not make fails the build), `[home.architecture]` (`columns` of `nodes`, each with
  its `icon`, `logos`, `to` (the nodes it feeds) and `path`: the build places them on a canvas and draws the wires as
  SVG; a `to` that names no node fails it), `[home.extension]`, `[home.agents]` (`[[home.agents.items]]`: a kind,
  what it `solves`, its `text`, what it `offers`, its `flow`, its `setup`, `command` and the `request` that tries it, and
  its `files`: each the declaration of a file of the tree whose line starts with `from`, with its comments and
  decorators), `[home.libraries]` (`items`: a
  package, its registry's logo, and the declaration of a `file` of the tree whose line starts with `from`, read when the
  site is built: a line that is not there fails it), `[home.showcase]` (its `title`, `text` and `caption`, the line under the open tool's name; `items`: a `tool` of
  `[[tools]]` and the `panel` of `studio.toml` it opens with; an experimental one fails the build), `[home.tools]` (the tools that are not
  experimental, the editors as the one card of the extension).
- `[interpreter]`: the badge of every page. `label` (the button), `title`, `text`, `hint` (before the files), `note`,
  and `systems`: a `name`, its `logos`, the `command` that downloads and runs the interpreter (`{{download}}` is
  `[site] download`: the latest release's download address) and its `files` (`title`, `file`). A file is
  `nuc-<os>-<arch>.tar.gz` or `.zip`, what `installer/release/package.sh` writes in every release with no version in
  its name: another name fails the build, and so does a `package.sh` that no longer writes them.
- `[logos]`: name → a `simple-icons` slug, or `{ simple, name }` to rename one, `{ devicon = "<folder>/<file>", name }`
  for a brand simple-icons leaves out (VS Code, IntelliJ IDEA, Windows: copied as they are), `{ lucide, name }` for a
  product with no free logo (Codex). A logo goes next to a name (chips, tabs, cards), never inside a text.
  `[home.hero] targets` and `agents`, a platform's `dialects`, a tool's `logos`, `[home.extension] editors` and a
  dialect's tab name logos of this table.
- An idea and a tool name an `icon`: a `lucide` name, or `brand:<mark>` for a mark of `tools/marks.mjs`.
- `[[tools]]`: `key` (its address `/tools/<key>`), `name`, `group` (Build, Edit, Run or AI), `tagline`, `pitch`, `icon`,
  `logos`, `studio` and `experimental` (optional),
  `highlights`, `examples` (site.toml says their form over `[[tools]]`), `demo` (commands), `project` (its folder), `pages` (its documents: each must be a page, or the
  build fails).
- `[university]`: Nuclear University (`/university`). `title`, `text` and `[[university.tracks]]`: a `key` (a
  platform's key is where that platform's page sends its reader), `title`, `text` and its `lessons` in order, each a
  `title`, a `text` and its `page` (a page of the tree, or the build fails); a lesson with no `page` is shown as
  coming. It is written into `site.json`. How a lesson is written: `docs/05-standards/tutorials.md` of the tree.
- `[[platforms]]`: `key`, `name`, `dialects`, `tagline`, `pitch`, `guides` (its documents by what the reader needs:
  each a `title`, a `text` and its `pages`; the first group's first page is the onboarding's guide), and `[[platforms.levels]]` (`level`,
  `title`, `text`, `boxes` with a `kind` of person, system, container, component or external, `flows` written
  `A → B: what`).
- `[[agent_onboarding]]`: the steps with an agent, the same for every platform (`title`, `text`, `command`, where
  `{{platform}}`, `{{app}}`, `{{prompt}}` and `{{site}}` are filled per platform); shown, never run.
- `[[onboarding]]`: `platform`, `example` (its folder in the tree), `show` (the file of the code level), `prompts`
  (what to ask an agent: apps of several kinds; the first is the agent's last step), `steps`
  (`title`, `text`, and `run` to replay it or `command` to only show it), and an optional `[onboarding.sample]`: a
  finished app the start page opens with (`title`, `text`, `repository`, `shots`: each a `src` of `public/sample/` and
  its `caption`; a file that is not there fails the build).

## `studio.toml` and `site.es.toml`

`studio.toml` holds the demonstration of the extension: `tools` (the strip, in its order: `key`, the entry of
`TOOL_ICONS` in `extensions/vscode/src/workspace.ts` its icon is read from; `word`, `shortcut`, `more`: a `/tools/<key>`,
or the build fails; `about`: what the extension's side bar says of a tool with a page of its own, which must be the
extension's own text, or the build fails; a tool the extension shows faint because it is not built yet is not
here), `menus` and
`http` (VS Code's menus; the environment and the address of `{{baseUrl}}`), `mcp` (the MCP inspector's server and
  its tools, each with its form and what running it answers), `apps` (an onboarding and the files it
shows) and the example data of each tool. The build adds `chrome`: VS Code's logo, the extension's icon and the icons of
the activity bar and the editor's actions (lucide).

`site.es.toml` is the Spanish of both files, `"English text" = "texto en español"` (`tools/localize.mjs`, tested by
`node --test tools/`). The keys whose values are texts are its `TEXT`; a name (`NAME`) is translated only when it has a
line. The build says which text has no line and which line has no text.

## What runs when the site is built

With the installed `nuclear` (`NUCLEAR` overrides it), in a scratch folder:

- each onboarding's app, once per dialect of its platform: `nuclear build .`; the files the site shows (the
  architecture's layers, the platform page's file) and what each dialect writes from them, at the same path;
- each file of the demonstration with a `mistake`: `nuclear check --json`, then `nuclear fix`, which must give the right
  file back;
- the mistake: `nuclear check mistake.nuc --dialect <d> --json`, then `nuclear fix` (the build fails if the mistake
  gives no error);
- each onboarding: its `run` steps in order (`nuclear new <name>` moves into the new folder), then the `.nuc` files
  they made are compared with the example of the tree (the build fails on a difference; `UPDATE_EXAMPLES=1` writes
  the example from them); then the project is copied once per dialect of the platform, `config.nuc` set to that
  dialect, built with `nuclear build .`, the file made from `show` found by its name, and the lines of `.nuc` and of
  the generated code counted (blank lines left out)
  ([ADR-website-0002](../03-adr/0002-onboardings-are-run-when-the-site-is-built.md)).
