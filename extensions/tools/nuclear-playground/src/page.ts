// The Nuclear Playground page's HTML: a strict CSP (a nonce), the theme's colours (the editor's own for the code, and
// the `nuclearHttpConnections.*` ones of the extension, with VS Code's `charts.*` as fallbacks), so it reads in
// light, dark and the Chernobyl themes. Its script is pageScript.ts's, inlined by its source with `highlight`, the
// examples and the tutorial's lessons in the page's language (a lesson's cases stay in the extension: the page gets
// how many there are).

import { lang, langButton, pageI18n, texts } from '../../../vscode/src/i18n';
import { highlight } from './highlight';
import { ICONS } from './icons';
import { LIMIT } from './judge';
import { PLAY } from './l10n';
import { TOPICS } from './lessons';
import { playPage } from './pageScript';
import { EXAMPLES } from './run';

const CSS = /* css */ `
  :root {
    --c-play: var(--vscode-nuclearHttpConnections-post, var(--vscode-charts-green, #89d185));
    --c-bad: var(--vscode-errorForeground, var(--vscode-charts-red, #f14c4c));
    --line: var(--vscode-widget-border, color-mix(in srgb, var(--vscode-foreground) 14%, transparent));
    --mono: var(--vscode-editor-font-family); --size: var(--vscode-editor-font-size, 13px);
  }
  * { box-sizing: border-box; }
  html, body { height: 100%; margin: 0; }
  body { display: flex; flex-direction: column; font-family: var(--vscode-font-family); font-size: 13px; color: var(--vscode-foreground); background: var(--vscode-editor-background); overflow: hidden; }
  [hidden] { display: none !important; }
  .ico { display: inline-flex; flex: none; } .ico svg { display: block; }
  button { font: inherit; font-size: 12px; color: inherit; background: none; border: 1px solid transparent; border-radius: 4px; cursor: pointer; display: inline-flex; align-items: center; gap: 6px; padding: 4px 9px; white-space: nowrap; }
  button:hover:not(:disabled) { background: var(--vscode-toolbar-hoverBackground); }
  :focus-visible { outline: 1px solid var(--vscode-focusBorder); outline-offset: -1px; }
  button.primary { background: var(--vscode-button-background); color: var(--vscode-button-foreground); font-weight: 600; }
  button.primary:hover:not(:disabled) { background: var(--vscode-button-hoverBackground); }
  #stop { border-color: var(--c-bad); color: var(--c-bad); font-weight: 600; }
  select { font: inherit; font-size: 12px; color: var(--vscode-input-foreground); background: var(--vscode-input-background); border: 1px solid var(--vscode-input-border, var(--line)); padding: 4px 7px; border-radius: 4px; }
  kbd { font-family: var(--mono); font-size: 10px; padding: 1px 5px; border-radius: 3px; border: 1px solid var(--line); opacity: .75; }

  header { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; padding: 8px 14px; flex: none; background: var(--vscode-editorGroupHeader-tabsBackground); border-bottom: 1px solid var(--vscode-editorGroupHeader-tabsBorder, var(--line)); }
  h1 { display: flex; align-items: center; gap: 7px; margin: 0 8px 0 0; font-size: 13px; font-weight: 600; color: var(--c-play); }
  h1 .ico svg { width: 18px; height: 18px; }
  .spacer { flex: 1; }

  main { flex: 1; min-height: 0; display: grid; grid-template-columns: 230px minmax(0, 3fr) minmax(0, 2.4fr); }
  body.no-list main { grid-template-columns: minmax(0, 3fr) minmax(0, 2.4fr); } body.no-list #lessons { display: none; }
  @media (max-width: 760px) {
    main, body.no-list main { grid-template-columns: 1fr; grid-template-rows: minmax(0, 1fr) minmax(0, 1fr); }
    #lessons { position: absolute; z-index: 2; top: 0; bottom: 0; left: 0; width: 240px; box-shadow: 0 0 18px rgba(0,0,0,.35); }
    main { position: relative; } .pane + .pane { border-left: none; border-top: 1px solid var(--line); }
  }
  .pane { display: flex; flex-direction: column; min-width: 0; min-height: 0; }
  .pane + .pane, #lessons + .pane { border-left: 1px solid var(--line); }
  .pane > h2 { display: flex; align-items: center; gap: 10px; margin: 0; padding: 6px 14px; font-size: 11px; font-weight: 600; text-transform: uppercase; letter-spacing: .05em; opacity: .75; flex: none; border-bottom: 1px solid var(--line); }
  .pane > h2 small { font-size: 11px; font-weight: 400; text-transform: none; letter-spacing: 0; opacity: .8; margin-left: auto; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

  /* the list of lessons */
  #lessons { display: flex; flex-direction: column; min-height: 0; background: var(--vscode-sideBar-background, var(--vscode-editor-background)); }
  .progress { padding: 10px 14px; flex: none; border-bottom: 1px solid var(--line); font-size: 12px; }
  .track { height: 4px; margin-top: 7px; border-radius: 2px; background: color-mix(in srgb, var(--vscode-foreground) 14%, transparent); overflow: hidden; }
  #bar { height: 100%; width: 0; background: var(--c-play); transition: width .2s; }
  #list { flex: 1; min-height: 0; overflow: auto; padding: 6px 0 12px; }
  #list h3 { margin: 12px 14px 4px; font-size: 11px; font-weight: 600; text-transform: uppercase; letter-spacing: .05em; opacity: .6; }
  .lesson { display: flex; width: 100%; justify-content: flex-start; gap: 8px; padding: 4px 14px; border: none; border-radius: 0; font-size: 12.5px; text-align: left; white-space: normal; }
  .lesson .mark { width: 16px; opacity: .18; } .lesson.solved .mark { opacity: 1; color: var(--c-play); }
  .lesson.free { padding-left: 38px; font-weight: 600; }
  .lesson[aria-current="true"] { background: var(--vscode-list-activeSelectionBackground); color: var(--vscode-list-activeSelectionForeground); }
  .lesson:disabled { cursor: default; opacity: .6; }

  /* the open lesson */
  #lesson { flex: none; max-height: 48%; overflow: auto; padding: 12px 16px 12px; border-bottom: 1px solid var(--line); line-height: 1.55; }
  #lesson-topic { font-size: 11px; text-transform: uppercase; letter-spacing: .05em; opacity: .65; }
  #lesson-title { margin: 3px 0 8px; font-size: 16px; font-weight: 600; }
  #lesson p { margin: 0 0 9px; }
  #lesson code, #hint-text code { font-family: var(--mono); font-size: .93em; padding: 1px 4px; border-radius: 3px; background: var(--vscode-textCodeBlock-background, color-mix(in srgb, var(--vscode-foreground) 10%, transparent)); }
  .actions { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 4px; }
  .actions button { border-color: var(--line); }
  #hint-text { margin-top: 9px; padding: 8px 11px; border-radius: 5px; border-left: 3px solid var(--vscode-nuclearHttpConnections-put, var(--vscode-charts-yellow, #cca700)); background: color-mix(in srgb, var(--vscode-foreground) 6%, transparent); }

  /* the tests and the output */
  .tabs { display: flex; flex: none; gap: 2px; padding: 0 8px; border-bottom: 1px solid var(--line); }
  .tabs button { border-radius: 0; padding: 7px 10px; font-size: 11px; font-weight: 600; text-transform: uppercase; letter-spacing: .05em; opacity: .65; border-bottom: 2px solid transparent; }
  .tabs button[aria-selected="true"] { opacity: 1; border-bottom-color: var(--c-play); }
  .tabs .spacer { flex: 1; }
  .panel { flex: 1; min-height: 0; display: flex; flex-direction: column; overflow: auto; }
  .summary { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; margin: 12px 14px 0; padding: 9px 12px; border-radius: 6px; font-weight: 600; border: 1px solid currentColor; }
  .summary.good { color: var(--c-play); } .summary.bad { color: var(--c-bad); }
  .summary .finished { flex-basis: 100%; font-weight: 400; color: var(--vscode-foreground); }
  #next { margin: 10px 14px 0; align-self: flex-start; }
  #cases { list-style: none; margin: 0; padding: 12px 14px; display: flex; flex-direction: column; gap: 9px; }
  .case { border: 1px solid var(--line); border-left: 3px solid var(--c-bad); border-radius: 5px; padding: 8px 11px; }
  .case.good { border-left-color: var(--c-play); }
  .case .head { display: flex; align-items: center; gap: 8px; }
  .case.good .head .ico, .case.good .verdict { color: var(--c-play); } .case.bad .head .ico, .case.bad .verdict { color: var(--c-bad); }
  .case .verdict { font-size: 12px; font-weight: 600; } .case .ms { margin-left: auto; font-size: 11px; opacity: .6; }
  .case .why { margin-top: 6px; opacity: .8; }
  .row { display: grid; grid-template-columns: 96px minmax(0, 1fr); gap: 10px; margin-top: 6px; align-items: baseline; }
  .row .label { font-size: 11px; text-transform: uppercase; letter-spacing: .04em; opacity: .65; }
  .row pre { margin: 0; padding: 3px 7px; border-radius: 3px; font-family: var(--mono); font-size: var(--size); line-height: 1.45; white-space: pre-wrap; word-break: break-word; background: color-mix(in srgb, var(--vscode-foreground) 7%, transparent); }
  .row pre.none { font-family: inherit; font-style: italic; opacity: .6; }
  .row.wrong pre { color: var(--c-bad); }

  /* the code: the textarea's text is transparent, the colours are the <pre> under it, with the same metrics */
  .editor { position: relative; flex: 1; min-height: 0; }
  #code, #colours { position: absolute; inset: 0; margin: 0; padding: 12px 14px; border: none; font-family: var(--mono); font-size: var(--size); line-height: 1.5; tab-size: 2; white-space: pre; overflow: auto; }
  #colours { pointer-events: none; color: var(--vscode-editor-foreground); overflow: hidden; }
  #code { resize: none; background: transparent; color: transparent; caret-color: var(--vscode-editorCursor-foreground, var(--vscode-foreground)); outline: none; }
  #code::selection { background: var(--vscode-editor-selectionBackground); }
  .h-c { color: var(--vscode-descriptionForeground); font-style: italic; }
  .h-s { color: var(--vscode-nuclearHttpConnections-post, var(--vscode-charts-green, #89d185)); }
  .h-n, .h-v { color: var(--vscode-nuclearHttpConnections-patch, var(--vscode-charts-orange, #d18616)); }
  .h-k { color: var(--vscode-nuclearHttpConnections-component, var(--vscode-charts-purple, #b180d7)); font-weight: 600; }
  .h-t { color: var(--vscode-nuclearHttpConnections-put, var(--vscode-charts-yellow, #cca700)); }
  .h-f { color: var(--vscode-nuclearHttpConnections-get, var(--vscode-charts-blue, #75beff)); }

  #output { flex: 1; min-height: 0; margin: 0; padding: 12px 14px; overflow: auto; font-family: var(--mono); font-size: var(--size); line-height: 1.5; white-space: pre-wrap; word-break: break-word; }
  #output .err { color: var(--c-bad); }
  .note { padding: 12px 14px; opacity: .7; line-height: 1.6; }
  #missing { flex: none; }
  #missing { opacity: 1; display: flex; gap: 10px; margin: 12px 14px; padding: 10px 12px; border-radius: 6px; border: 1px solid var(--vscode-inputValidation-warningBorder, var(--line)); background: var(--vscode-inputValidation-warningBackground, transparent); }
  #missing .ico { color: var(--vscode-nuclearHttpConnections-put, var(--vscode-charts-yellow, #cca700)); }
  #missing b { display: block; margin-bottom: 2px; }
  footer { display: flex; align-items: center; gap: 14px; padding: 5px 14px; font-size: 12px; flex: none; border-top: 1px solid var(--line); }
  .status { font-weight: 600; } .status.good { color: var(--c-play); } .status.bad { color: var(--c-bad); } .status.busy { font-weight: 400; font-style: italic; opacity: .8; }
  #keys { opacity: .55; margin-left: auto; }
`;

export function playPageHtml(): string {
  const nonce = Array.from({ length: 4 }, () => Math.random().toString(36).slice(2)).join('');
  const L = texts(PLAY);
  const I = ICONS;
  const json = (v: unknown) => JSON.stringify(v).replace(/</g, '\\u003c');
  const examples = (Object.keys(EXAMPLES) as (keyof typeof EXAMPLES)[]).map((id) => `<option value="${id}">${L[`example.${id}`]}</option>`).join('');
  // each example under its comment, in the page's language
  const noted = Object.fromEntries((Object.keys(EXAMPLES) as (keyof typeof EXAMPLES)[]).map((id) => [id, `// ${L[`note.${id}`]}\n${EXAMPLES[id]}`]));
  const l = lang();
  const topics = TOPICS.map((t) => ({
    title: t.title[l],
    exercises: t.exercises.map((e) => ({ id: e.id, title: e.title[l], text: e.text.map((x) => x[l]), hint: e.hint[l], starter: e.starter, solution: e.solution, cases: e.cases.length })),
  }));
  return /* html */ `<!DOCTYPE html>
<html lang="${l}">
<head>
<meta charset="UTF-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'nonce-${nonce}';">
<style>${CSS}</style>
</head>
<body>
<header>
  <h1>${I.play}<span>${L.title}</span></h1>
  <button type="button" id="toggle" title="${L.lessonsTitle}" aria-expanded="true" aria-controls="lessons">${I.lessons}<span>${L.lessons}</span></button>
  <button type="button" class="primary" id="test" title="${L.testTitle}" hidden>${I.test}<span>${L.test}</span></button>
  <button type="button" class="primary" id="run" title="${L.runTitle}">${I.run}<span>${L.run}</span></button>
  <button type="button" id="stop" title="${L.stopTitle}" hidden>${I.stop}<span>${L.stop}</span></button>
  <select id="examples" title="${L.examplesTitle}" aria-label="${L.examplesTitle}"><option value="">${L.examples}…</option>${examples}</select>
  <span class="spacer"></span>
  <button type="button" id="console" title="${L.consoleTitle}">${I.console}<span>${L.console}</span></button>
  ${langButton()}
</header>
<main>
  <nav id="lessons" aria-label="${L.lessons}">
    <div class="progress"><span id="solved"></span><div class="track"><div id="bar"></div></div></div>
    <div id="list"></div>
  </nav>
  <section class="pane">
    <h2>${L.code}<small id="folder"></small></h2>
    <div class="editor"><pre id="colours" aria-hidden="true"></pre><textarea id="code" spellcheck="false" autocapitalize="off" autocomplete="off" wrap="off" aria-label="${L.editorLabel}"></textarea></div>
  </section>
  <section class="pane">
    <article id="lesson" hidden>
      <div id="lesson-topic"></div>
      <h3 id="lesson-title"></h3>
      <div id="lesson-text"></div>
      <div class="actions">
        <button type="button" id="hint" title="${L.hintTitle}" aria-expanded="false" aria-controls="hint-text">${I.hint}<span>${L.hint}</span></button>
        <button type="button" id="solution" title="${L.solutionTitle}">${L.solution}</button>
        <button type="button" id="reset" title="${L.resetTitle}">${L.reset}</button>
      </div>
      <div id="hint-text" hidden></div>
    </article>
    <div class="tabs" role="tablist">
      <button type="button" role="tab" id="tab-tests" aria-controls="panel-tests" aria-selected="false" hidden>${L.tests}</button>
      <button type="button" role="tab" id="tab-output" aria-controls="panel-output" aria-selected="true">${L.output}</button>
      <span class="spacer"></span>
      <button type="button" id="clear" title="${L.clearTitle}">${I.clear}<span>${L.clear}</span></button>
    </div>
    <div class="note" id="missing" role="alert" hidden>${I.missing}<div><b>${L.missing}</b>${L.missingHow}</div></div>
    <div class="panel" id="panel-tests" role="tabpanel" aria-labelledby="tab-tests" hidden>
      <div class="note" id="tests-empty">${L.testsEmpty}</div>
      <div class="summary" id="summary" role="status" hidden></div>
      <button type="button" class="primary" id="next" hidden><span>${L.next}</span>${I.next}</button>
      <ol id="cases" aria-live="polite"></ol>
    </div>
    <div class="panel" id="panel-output" role="tabpanel" aria-labelledby="tab-output">
      <div class="note" id="empty">${L.empty}</div>
      <pre id="output" role="log" aria-live="polite" aria-label="${L.output}" tabindex="0"></pre>
    </div>
  </section>
</main>
<footer><span id="status" class="status" role="status"></span><span id="keys"></span></footer>
<script nonce="${nonce}">
${pageI18n(PLAY)}
(${playPage.toString()})({ t, vscode }, { highlight: ${highlight.toString()} }, ${json(noted)}, ${json(topics)}, ${json({ ok: I.ok, bad: I.bad })}, ${LIMIT});
</script>
</body>
</html>`;
}
