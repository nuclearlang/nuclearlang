# nuclear-playground

**Nuclear Playground** in the editors: a page to learn and try Nuclear with no project and no build. Its **tutorial**
is a list of exercises in the order the language is learned: each explains one rule, gives code to complete, and is
solved when its tests pass (each test shows its input, the expected result and the learner's). Its **free play**
runs any code and shows what it prints. The code runs in the interpreter (`nuc`,
[its project](../../../nuclear-interpreter/AGENTS.md)); a button opens the interpreter's interactive console in a terminal. VS Code only (command
`nuclear.playground.open`, a tool of the Nuclear workspace's strip, `Ctrl+Alt+I`; `nuclear.playground.console`).

What runs the code is not here: the language, its library and the console are the interpreter's. This tool only
gives `nuc -` the code on its standard input (with a test's lines after it) and draws its output.

## Where the code is
In this folder; the VS Code extension compiles and bundles `src/` (`extensions/vscode/tsconfig.json`).

| File | What it is |
|---|---|
| `src/run.ts` | a run (`startWith`: the process, its output as it comes, `stop`, the limit of output, a machine without the interpreter), `nucStart` (`nuc -`), the examples (`EXAMPLES`); no `vscode` import |
| `src/lessons.ts`, `src/lessons/` | the tutorial: `TOPICS` in order (`basics.ts`, `data.ts`, `more.ts`), an exercise's shape (`types.ts`: texts in both languages, starter, hint, solution, cases) |
| `src/judge.ts` | the judge: a case's program (`program`), its run and verdict (`judgeCase`), an exercise's cases in order (`judge`), `Control` to stop; no `vscode` import |
| `src/highlight.ts` | the colours of the code (`highlight`): one self-contained function, also inlined in the page |
| `src/panel.ts` | the page (`PlaygroundPanel`), the console in a terminal (`openConsole`), the commands (`activatePlayground`) |
| `src/page.ts` | the HTML and CSS (strict CSP with a nonce, the theme's colours) |
| `src/pageScript.ts` | the page's script, inlined by its source: the list of lessons, the editor, the bar, the lesson, the tests, the output |
| `src/l10n.ts`, `src/icons.ts` | the texts (English, Spanish), the icons (the stroke style of HTTP Connections) |
| `test/playground.test.ts` | a run with a fake interpreter (output, exit code, stop, the limit, a missing command), every example run by this tree's `nuc`, the colours (node:test) |
| `test/lessons.test.ts` | every lesson whole in both languages; with this tree's `nuc`: every solution passes every case, no starter does, a verdict's parts; a slow case, a missing interpreter |

## Stack
- TypeScript; the page is plain HTML and script, no framework, no dependency
- The installed `nuc` command (`toolEnv` of Nuclear Builder adds `~/.local/bin` to the PATH)

## Commands
Run in `extensions/vscode/`: `npm run compile`, `npm test` (`../tools/nuclear-playground/test/playground.test.ts`,
`lessons.test.ts`). The examples' and the lessons' tests need this tree's interpreter: `cargo build -p nuclear-interpreter` (without it, they are skipped).

## Rules
- `run.ts`, `judge.ts`, `lessons*` and `highlight.ts` have no `vscode` import.
- The page never runs code itself and never writes a file: a run is a `nuc -` process of the extension.
- What a program prints is set on the page as text, never as HTML.
- An example is Nuclear that the interpreter runs: a changed example is run by the test before it is committed.
- An exercise teaches one rule of the language as [the language's reference](../../../nuclearlang/AGENTS.md) has it, in
  English and Spanish; its code is English. Its starter does not pass, its solution passes every case: the test
  proves both with the interpreter before a lesson is committed.
- A hidden case never reaches the page: its verdict carries no call and no value.
- A machine without `nuc` is told what to do (`nuclear update`), never shown a raw error.

## Documents (read by task)
| You need… | Read |
|---|---|
| How the code reaches the interpreter and its output the page | [docs/02-architecture/overview.md](docs/02-architecture/overview.md) |
| How an exercise is written and judged, what is kept of the learner | [docs/02-architecture/tutorial.md](docs/02-architecture/tutorial.md) |
| What a user reads | [docs/08-guides/README.md](docs/08-guides/README.md) |
| The pending work | [docs/01-product/roadmap.md](docs/01-product/roadmap.md) |
| The command `nuc`, its console, how a run ends | [the interpreter's reference](../../../nuclear-interpreter/docs/07-reference/console.md) |
