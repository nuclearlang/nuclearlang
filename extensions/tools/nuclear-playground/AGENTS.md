# nuclear-playground

**Nuclear Playground** in the editors: a page to try Nuclear with no project and no build. The code written on the
page runs in the interpreter (`nuc`, [its project](../../../nuclear-interpreter/AGENTS.md)) and the page shows what it
prints; a button opens the interpreter's interactive console in a terminal. VS Code only (command
`nuclear.playground.open`, a tool of the Nuclear workspace's strip, `Ctrl+Alt+I`; `nuclear.playground.console`).

What runs the code is not here: the language, its library and the console are the interpreter's. This tool only
gives `nuc -` the code on its standard input and draws its output.

## Where the code is
In this folder; the VS Code extension compiles and bundles `src/` (`extensions/vscode/tsconfig.json`).

| File | What it is |
|---|---|
| `src/run.ts` | a run (`startWith`: the process, its output as it comes, `stop`, the limit of output, a machine without the interpreter), `nucStart` (`nuc -`), the examples (`EXAMPLES`); no `vscode` import |
| `src/highlight.ts` | the colours of the code (`highlight`): one self-contained function, also inlined in the page |
| `src/panel.ts` | the page (`PlaygroundPanel`), the console in a terminal (`openConsole`), the commands (`activatePlayground`) |
| `src/page.ts` | the HTML and CSS (strict CSP with a nonce, the theme's colours) |
| `src/pageScript.ts` | the page's script, inlined by its source: the editor, the bar, the output |
| `src/l10n.ts`, `src/icons.ts` | the texts (English, Spanish), the icons (the stroke style of HTTP Connections) |
| `test/playground.test.ts` | a run with a fake interpreter (output, exit code, stop, the limit, a missing command), every example run by this tree's `nuc`, the colours (node:test) |

## Stack
- TypeScript; the page is plain HTML and script, no framework, no dependency
- The installed `nuc` command (`toolEnv` of Nuclear Builder adds `~/.local/bin` to the PATH)

## Commands
Run in `extensions/vscode/`: `npm run compile`, `npm test` (`../tools/nuclear-playground/test/playground.test.ts`).
The examples' test needs this tree's interpreter: `cargo build -p nuclear-interpreter` (without it, it is skipped).

## Rules
- `run.ts` and `highlight.ts` have no `vscode` import.
- The page never runs code itself and never writes a file: a run is a `nuc -` process of the extension.
- What a program prints is set on the page as text, never as HTML.
- An example is Nuclear that the interpreter runs: a changed example is run by the test before it is committed.
- A machine without `nuc` is told what to do (`nuclear update`), never shown a raw error.

## Documents (read by task)
| You need… | Read |
|---|---|
| How the code reaches the interpreter and its output the page | [docs/02-architecture/overview.md](docs/02-architecture/overview.md) |
| What a user reads | [docs/08-guides/README.md](docs/08-guides/README.md) |
| The pending work | [docs/01-product/roadmap.md](docs/01-product/roadmap.md) |
| The command `nuc`, its console, how a run ends | [the interpreter's reference](../../../nuclear-interpreter/docs/07-reference/console.md) |
