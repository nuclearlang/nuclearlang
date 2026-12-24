// The Nuclear Diagrams page of VS Code: one panel that draws `.nuclear/diagram.nucd` of a project (viewer.tsx) and
// follows the code: the file clicked in the column or opened in the editor is located in it, and the page draws again
// when the compiler writes the file. Read only: the page asks for the text of a file and to open one, nothing else.

import * as fs from 'fs';
import * as path from 'path';
import * as vscode from 'vscode';
import { assetUrl } from '../../../vscode/src/assetsPage';
import { langButton, lang, localize, pageI18n, texts } from '../../../vscode/src/i18n';
import { failureOf, nuclearRunner, Runner } from '../../nuclear-environments/src/env';
import { DIAGRAMS } from './l10n';
import { parse } from './model';

export interface DiagramProject {
  root: string;
  name: string;
  platform: string | null;
}
/** What the workspace gives and hears: its projects, the last one shown, and the project or the file the page went to. */
export interface DiagramHost {
  projects: () => DiagramProject[];
  last: () => string | undefined;
  onProject: (root: string) => void;
  onSelect: (file: string) => void;
}

type Message =
  | { type: 'ready' | 'make' }
  | { type: 'project'; root: string }
  | { type: 'code'; file: string }
  | { type: 'open'; file: string; line: number }
  | { type: 'select'; file: string }
  | { type: 'save'; name: string; data: string }
  | { type: 'page' };

const FILE = path.join('.nuclear', 'diagram.nucd');
const inside = (root: string, file: string) => file.startsWith(root + path.sep);

export class DiagramsPanel {
  private static current: DiagramsPanel | undefined;
  private project = '';
  private focus?: { file: string; line: number; seq: number };
  private seq = 0;
  private error = '';
  private busy = false;
  private watcher?: vscode.Disposable;
  private readonly extension: vscode.Uri;

  private constructor(private readonly panel: vscode.WebviewPanel, context: vscode.ExtensionContext, private readonly host: DiagramHost, private readonly run: Runner) {
    this.extension = context.extensionUri;
    const localized = localize(panel.webview, () => pageHtml(panel.webview, context.extensionUri));
    // the editor moves: its file is located, as long as the page is seen
    const follow = vscode.window.onDidChangeActiveTextEditor((e) => {
      if (panel.visible && e?.document.uri.scheme === 'file') this.locate(e.document.uri.fsPath, e.selection.active.line + 1, false);
    });
    panel.onDidDispose(() => {
      DiagramsPanel.current = undefined;
      this.watcher?.dispose();
      localized.dispose();
      follow.dispose();
    });
    panel.webview.onDidReceiveMessage((m: Message) => void this.receive(m));
  }

  /** Opens (or reveals) the page on `root`, else the project it was on, else the first. */
  static show(context: vscode.ExtensionContext, host: DiagramHost, root?: string, column = vscode.ViewColumn.Active, run: Runner = nuclearRunner): DiagramsPanel {
    let p = DiagramsPanel.current;
    if (p) p.panel.reveal(undefined, column === vscode.ViewColumn.Beside);
    else {
      const panel = vscode.window.createWebviewPanel('nuclear.diagrams', texts(DIAGRAMS).title, { viewColumn: column, preserveFocus: column === vscode.ViewColumn.Beside }, { enableScripts: true, retainContextWhenHidden: true });
      panel.iconPath = vscode.Uri.joinPath(context.extensionUri, 'icons', 'nuc-file.svg');
      p = DiagramsPanel.current = new DiagramsPanel(panel, context, host, run);
    }
    const all = host.projects();
    const pick = [root, p.project].find((r) => r && all.some((x) => x.root === r)) ?? all[0]?.root ?? '';
    if (pick !== p.project) p.open(pick);
    return p;
  }

  /** The page on `file`: a click in the column (`ask`: a file with no piece is said), or the editor's file. */
  static go(file: string): boolean {
    return !!DiagramsPanel.current?.locate(file, 0, true);
  }

  locate(file: string, line: number, ask: boolean): boolean {
    const owner = this.host.projects().filter((p) => inside(p.root, file)).sort((a, b) => b.root.length - a.root.length)[0];
    if (!owner || !file.endsWith('.nuc')) return false;
    if (owner.root !== this.project) this.open(owner.root);
    const rel = path.relative(owner.root, file).split(path.sep).join('/');
    // a test or a file with nothing drawn, only gone through in the editor, leaves the diagram as it is
    if (!ask && !this.text()?.includes(` file=${/[\s"]/.test(rel) ? JSON.stringify(rel) : rel} `)) return false;
    this.focus = { file: rel, line, seq: ++this.seq };
    void this.panel.webview.postMessage({ type: 'focus', focus: this.focus });
    return true;
  }

  private text(): string | null {
    try {
      return fs.readFileSync(path.join(this.project, FILE), 'utf8');
    } catch {
      return null;
    }
  }

  private open(root: string): void {
    this.project = root;
    this.focus = undefined;
    this.error = '';
    this.busy = false;
    this.watcher?.dispose();
    this.watcher = undefined;
    if (root) {
      const w = vscode.workspace.createFileSystemWatcher(new vscode.RelativePattern(root, '.nuclear/diagram.nucd'));
      let timer: NodeJS.Timeout | undefined;
      const later = () => (clearTimeout(timer), (timer = setTimeout(() => this.post(), 150)));
      this.watcher = vscode.Disposable.from(w, w.onDidChange(later), w.onDidCreate(later), w.onDidDelete(later), { dispose: () => clearTimeout(timer) });
    }
    // a project not checked since the diagrams exist: its first one is made on its own
    if (root && this.text() === null) void this.make();
    else this.post();
  }

  /** The compiler writes it; an installed `nuclear` older than the diagrams checks the project and writes none. */
  private async make(): Promise<void> {
    const root = this.project;
    this.busy = true;
    this.error = '';
    this.post();
    const r = await this.run(['check', '.'], root);
    // the page went to another project meanwhile: what it shows is that one's
    if (root !== this.project) return;
    this.busy = false;
    if (this.text() === null) {
      const T = texts(DIAGRAMS), failure = failureOf(r);
      this.error = failure ? T.failed.replace('{0}', failure.detail) : T.oldNuclear;
    }
    this.post();
  }

  private post(): void {
    void this.panel.webview.postMessage({
      type: 'state',
      projects: this.host.projects().map((p) => ({ root: p.root, name: p.name, platform: p.platform })),
      project: this.project,
      text: this.project ? this.text() : null,
      focus: this.focus,
      busy: this.busy,
      error: this.error,
    });
  }

  /** A file the page made (a picture, slides), kept where the reader says. */
  private async save(name: string, data: string): Promise<void> {
    const T = texts(DIAGRAMS), kind = path.extname(name).slice(1);
    const to = await vscode.window.showSaveDialog({ defaultUri: vscode.Uri.file(path.join(this.project, path.basename(name))), filters: { [kind.toUpperCase()]: [kind] } });
    if (!to) return;
    try {
      await vscode.workspace.fs.writeFile(to, Buffer.from(data, 'base64'));
    } catch (e) {
      return void vscode.window.showErrorMessage(T.notSaved.replace('{0}', e instanceof Error ? e.message : String(e)));
    }
    if ((await vscode.window.showInformationMessage(T.saved.replace('{0}', path.basename(to.fsPath)), T.openFile)) === T.openFile) await vscode.env.openExternal(to);
  }

  /** What a page that works alone needs: the viewer, its styles and the code of every piece. */
  private async page(): Promise<void> {
    const root = this.project, text = this.text() ?? '';
    const read = (f: string) => fs.promises.readFile(f, 'utf8').catch(() => '');
    const code: Record<string, string> = {};
    for (const p of parse(text)?.pieces.values() ?? []) {
      const file = path.resolve(root, p.file);
      if (inside(root, file)) code[p.file] ??= await read(file);
    }
    const out = (f: string) => read(vscode.Uri.joinPath(this.extension, 'out', f).fsPath);
    await this.panel.webview.postMessage({ type: 'page', js: await out('diagrams.js'), css: await out('diagrams.css'), data: { text, code, texts: texts(DIAGRAMS) } });
  }

  private async receive(m: Message): Promise<void> {
    const root = this.project;
    switch (m.type) {
      case 'ready':
        return this.post();
      case 'project':
        if (!this.host.projects().some((p) => p.root === m.root)) return;
        this.open(m.root);
        return this.host.onProject(m.root);
      case 'make':
        return this.make();
      case 'save':
        return this.save(m.name, m.data);
      case 'page':
        return this.page();
    }
    const file = path.resolve(root, m.file);
    if (!root || !inside(root, file)) return;
    if (m.type === 'select') return this.host.onSelect(file);
    if (m.type === 'code') {
      // what the editor has, saved or not, is what the reader sees there
      const open = vscode.workspace.textDocuments.find((d) => d.uri.fsPath === file);
      const text = open?.getText() ?? (await fs.promises.readFile(file, 'utf8').catch(() => null));
      return void this.panel.webview.postMessage({ type: 'code', project: root, file: m.file, text });
    }
    const line = Math.max(0, m.line - 1);
    // where the file is already seen, else in the code's column, else beside the page
    const seen = vscode.window.visibleTextEditors, there = seen.find((e) => e.document.uri.fsPath === file) ?? seen.find((e) => e.viewColumn && e.viewColumn !== this.panel.viewColumn);
    await vscode.window.showTextDocument(vscode.Uri.file(file), { selection: new vscode.Range(line, 0, line, 0), viewColumn: there?.viewColumn ?? vscode.ViewColumn.Beside, preview: true });
  }
}

function pageHtml(webview: vscode.Webview, extension: vscode.Uri): string {
  const nonce = Math.random().toString(36).slice(2) + Math.random().toString(36).slice(2);
  const T = texts(DIAGRAMS), out = (f: string) => assetUrl(webview, extension, `out/${f}`);
  return `<!DOCTYPE html><html lang="${lang()}"><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${webview.cspSource} 'unsafe-inline'; img-src data:; script-src 'nonce-${nonce}' ${webview.cspSource};">
<link rel="stylesheet" href="${out('diagrams.css')}">
<style>
html, body { height: 100%; margin: 0; padding: 0; } body { display: flex; flex-direction: column; }
body > header { display: flex; align-items: center; gap: 12px; padding: 8px 14px; border-bottom: 1px solid var(--vscode-panel-border, #8884); }
select { background: var(--vscode-dropdown-background); color: var(--vscode-dropdown-foreground); border: 1px solid var(--vscode-dropdown-border, #8886); border-radius: 4px; padding: 3px 6px; font: inherit; max-width: 50vw; }
main { flex: 1; min-height: 0; } [hidden] { display: none !important; }
#none { flex: 1; display: grid; place-content: center; justify-items: center; gap: 14px; padding: 40px; text-align: center; color: var(--vscode-descriptionForeground); }
#none p { margin: 0; max-width: 520px; } #error { color: var(--vscode-errorForeground); white-space: pre-wrap; }
#none button { padding: 6px 14px; border: 0; border-radius: 4px; cursor: pointer; font: inherit; background: var(--vscode-button-background); color: var(--vscode-button-foreground); }
</style></head><body>
<header><b>${T.title}</b><select id="project" title="${T.project}" aria-label="${T.project}"></select>${langButton()}</header>
<main id="diagram"></main>
<div id="none" hidden><p id="why"></p><p id="error" role="alert"></p><button id="make"></button></div>
<script nonce="${nonce}">${pageI18n(DIAGRAMS)}</script>
<script nonce="${nonce}" src="${out('diagrams.js')}"></script>
<script nonce="${nonce}">
const $ = (id) => document.getElementById(id);
let S = null, focus;
const waiting = new Map();
// the same functions each time: the diagram is drawn again only by what changed
const codeOf = (file) => new Promise((done) => { waiting.set(file, [...(waiting.get(file) || []), done]); vscode.postMessage({ type: 'code', file }); });
const onOpen = (file, line) => vscode.postMessage({ type: 'open', file, line });
const onSelect = (file) => vscode.postMessage({ type: 'select', file });
const onSave = (name, bytes) => {
  const read = new FileReader();
  read.onload = () => vscode.postMessage({ type: 'save', name, data: String(read.result).split(',')[1] });
  read.readAsDataURL(new Blob([bytes]));
};
let pageDone;
const page = () => new Promise((done) => { pageDone = done; vscode.postMessage({ type: 'page' }); });
// the editor's colours, which only this page has
function partsOf(m) {
  const own = document.documentElement.style, colors = {};
  for (const k of own) if (k.startsWith('--vscode-') && m.css.includes(k)) colors[k] = own.getPropertyValue(k);
  return { colors, css: m.css, js: m.js, data: m.data };
}
function draw() {
  const has = S.text !== null;
  $('diagram').hidden = !has; $('none').hidden = has;
  if (has) return NuclearDiagram.render($('diagram'), { text: S.text, t, focus, codeOf, onOpen, onSelect, onSave, page }, S.project);
  $('why').textContent = t(S.project ? 'noDiagram' : 'noProject');
  $('error').textContent = S.error;
  $('make').hidden = !S.project; $('make').disabled = S.busy; $('make').textContent = t(S.busy ? 'making' : 'make');
}
addEventListener('message', ({ data: m }) => {
  if (m.type === 'state') {
    if (S && S.project !== m.project) { for (const all of waiting.values()) all.forEach((f) => f(null)); waiting.clear(); }
    S = m; focus = m.focus;
    $('project').replaceChildren(...m.projects.map((p) => new Option(p.name + (p.platform ? ' · ' + p.platform : ''), p.root, false, p.root === m.project)));
    $('project').hidden = m.projects.length < 2;
    draw();
  } else if (m.type === 'focus') { focus = m.focus; if (S) draw(); }
  else if (m.type === 'page' && pageDone) { pageDone(partsOf(m)); pageDone = undefined; }
  else if (m.type === 'code' && S && m.project === S.project) { (waiting.get(m.file) || []).forEach((f) => f(m.text)); waiting.delete(m.file); }
});
$('project').addEventListener('change', (e) => vscode.postMessage({ type: 'project', root: e.target.value }));
$('make').addEventListener('click', () => vscode.postMessage({ type: 'make' }));
vscode.postMessage({ type: 'ready' });
</script></body></html>`;
}

/** The commands: `nuclear.diagrams.open` (an optional project) and `nuclear.diagrams.show` (a file, else the
 * editor's), which puts the page beside the code. */
export function activateDiagrams(context: vscode.ExtensionContext, host: DiagramHost): void {
  context.subscriptions.push(
    vscode.commands.registerCommand('nuclear.diagrams.open', (root?: string) => void DiagramsPanel.show(context, host, typeof root === 'string' ? root : host.last())),
    vscode.commands.registerCommand('nuclear.diagrams.show', (uri?: vscode.Uri) => {
      const editor = vscode.window.activeTextEditor;
      const file = uri instanceof vscode.Uri ? uri.fsPath : editor?.document.uri.fsPath;
      const line = editor && editor.document.uri.fsPath === file ? editor.selection.active.line + 1 : 0;
      const root = file && host.projects().filter((p) => inside(p.root, file)).sort((a, b) => b.root.length - a.root.length)[0]?.root;
      const p = DiagramsPanel.show(context, host, root || host.last(), vscode.ViewColumn.Beside);
      if (file) p.locate(file, line, true);
    }),
  );
}
