// The Nuclear Playground page's HTML: a strict CSP (a nonce), the theme's colours (the editor's own for the code, and
// the `nuclearHttpConnections.*` ones of the extension, with VS Code's `charts.*` as fallbacks), so it reads in
// light, dark and the Chernobyl themes. Its script is pageScript.ts's, inlined by its source with `highlight`.

import { lang, langButton, pageI18n, texts } from '../../../vscode/src/i18n';
import { highlight } from './highlight';
import { ICONS } from './icons';
import { PLAY } from './l10n';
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

  main { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 3fr) minmax(0, 2fr); }
  @media (max-width: 760px) { main { grid-template-columns: 1fr; grid-template-rows: minmax(0, 3fr) minmax(0, 2fr); } .pane + .pane { border-left: none; border-top: 1px solid var(--line); } }
  .pane { display: flex; flex-direction: column; min-width: 0; min-height: 0; }
  .pane + .pane { border-left: 1px solid var(--line); }
  .pane > h2 { display: flex; align-items: center; gap: 10px; margin: 0; padding: 6px 14px; font-size: 11px; font-weight: 600; text-transform: uppercase; letter-spacing: .05em; opacity: .75; flex: none; border-bottom: 1px solid var(--line); }
  .pane > h2 small { font-size: 11px; font-weight: 400; text-transform: none; letter-spacing: 0; opacity: .8; margin-left: auto; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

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
  return /* html */ `<!DOCTYPE html>
<html lang="${lang()}">
<head>
<meta charset="UTF-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'nonce-${nonce}';">
<style>${CSS}</style>
</head>
<body>
<header>
  <h1>${I.play}<span>${L.title}</span></h1>
  <button type="button" class="primary" id="run" title="${L.runTitle}">${I.run}<span>${L.run}</span></button>
  <button type="button" id="stop" title="${L.stopTitle}" hidden>${I.stop}<span>${L.stop}</span></button>
  <select id="examples" title="${L.examplesTitle}" aria-label="${L.examplesTitle}"><option value="">${L.examples}…</option>${examples}</select>
  <span class="spacer"></span>
  <button type="button" id="clear" title="${L.clearTitle}">${I.clear}<span>${L.clear}</span></button>
  <button type="button" id="console" title="${L.consoleTitle}">${I.console}<span>${L.console}</span></button>
  ${langButton()}
</header>
<main>
  <section class="pane">
    <h2>${L.code}<small id="folder"></small></h2>
    <div class="editor"><pre id="colours" aria-hidden="true"></pre><textarea id="code" spellcheck="false" autocapitalize="off" autocomplete="off" wrap="off" aria-label="${L.editorLabel}"></textarea></div>
  </section>
  <section class="pane">
    <h2>${L.output}</h2>
    <div class="note" id="empty">${L.empty}</div>
    <div class="note" id="missing" role="alert" hidden>${I.missing}<div><b>${L.missing}</b>${L.missingHow}</div></div>
    <pre id="output" role="log" aria-live="polite" aria-label="${L.output}" tabindex="0"></pre>
  </section>
</main>
<footer><span id="status" class="status" role="status"></span><span id="keys">${L.keys}</span></footer>
<script nonce="${nonce}">
${pageI18n(PLAY)}
(${playPage.toString()})({ t, vscode }, { highlight: ${highlight.toString()} }, ${json(EXAMPLES)});
</script>
</body>
</html>`;
}
