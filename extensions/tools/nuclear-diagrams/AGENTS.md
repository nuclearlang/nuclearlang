# nuclear-diagrams

**Nuclear Diagrams** in the editors: a project as a diagram, read only. The screens of an app as the device shows them, with the
flows between them, and its architecture as C4 levels that open one into the other: context, components, pieces, code.
VS Code only (a tool of the Nuclear workspace's strip, `Ctrl+Alt+D`; *Show This File in the Diagram* in an editor's
title). The same viewer is on the website's home page.

What a project is made of is not decided here: the compiler writes `.nuclear/diagram.nucd` on every build and check
([its format](../../../nuclearlang/docs/07-reference/diagram.md)); this tool draws it.

## Where the code is
In this folder; `extensions/vscode` compiles it: `src/viewer.tsx` is its own bundle (`npm run diagrams` →
`out/diagrams.js`, `.css`), the rest goes in the extension's.

| File | What it is |
|---|---|
| `src/model.ts` | the text read (`parse`), the levels a project needs (`levelsOf`, `up`, `locate`), what each shows (`sceneOf`, `around`, `drawn`, `opensOf`) and where each box goes (`layout`); no DOM, no `vscode` |
| `src/viewer.tsx`, `viewer.css` | the page's React (React Flow): the boxes, the wires, the zoom between levels, the card of a piece; `NuclearDiagram.render(element, props, key)` |
| `src/screen.tsx`, `src/look.tsx` | a screen drawn from its views; how a view looks (the compiler's `look` as CSS), the app's theme, the icons |
| `src/export.tsx`, `src/pdf.ts` | the diagram as PNG, PDF, slides and a page that works alone; read only when it is asked |
| `src/panel.ts` | the VS Code page (`DiagramsPanel`), its commands (`activateDiagrams`), what it follows and watches |
| `src/texts.ts`, `src/l10n.ts` | the texts (English, Spanish); `texts.ts` has no `vscode`, the website reads it |
| `test/model.test.ts`, `test/fixtures/` | the model against the compiler's own text of two examples |

## Stack
- React 19 and `@xyflow/react`, already in `extensions/vscode/node_modules` for Nuclear Builder's diagram; no other
  dependency to draw (the layout is `layout`)
- `html-to-image` (what is seen, as a canvas) and `pptxgenjs` (the slides) to export; the PDF is written by `pdf.ts`
- The highlighter of Nuclear Playground (`highlight.ts`)

## Commands
Run in `extensions/vscode/`: `npm run diagrams`, `npm run compile`, `npm test` (`test/model.test.ts` is the first).

## Rules
- Read only: the page asks for a file's text and to open one; it writes nothing.
- A fact missing in the diagram is added to the compiler's text, never guessed here from the source.
- No level that shows a single box: `levelsOf` decides which ones a project needs.
- An example in place of a value of the code (`{todo.title}` → `Todo 1`) is `sample` of `model.ts`, never a real datum.
- The device's frame is the one of `nuclear-device-manager` (`#device.phone`): changed there, it is changed here.
- `model.ts`, `look.tsx`, `export.tsx`, `screen.tsx`, `viewer.tsx` and `texts.ts` have no `vscode` import: the website bundles them.
- No CSS transform on `.nd-canvas` or above it: React Flow measures the boxes there.
- A keyword or a key the reader does not know is skipped: an older extension draws a newer compiler's text.

## Documents (read by task)
| You need… | Read |
|---|---|
| How the text reaches the page, the levels, the layout, the zoom | [docs/02-architecture/overview.md](docs/02-architecture/overview.md) |
| What a user reads | [docs/08-guides/README.md](docs/08-guides/README.md) |
| The pending work | [docs/01-product/roadmap.md](docs/01-product/roadmap.md) |
| The format of the text | [diagram.md](../../../nuclearlang/docs/07-reference/diagram.md) |
