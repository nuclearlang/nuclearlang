// The Nuclear Playground page of VS Code: one panel; its code, the open lesson and each exercise's code and state are
// kept between sessions; a run and a judging belong to the extension, so the page can be hidden while they go on. The interpreter is the installed `nuc`: the page runs the
// code as `nuc -` (run.ts) and opens its interactive console in a terminal.

import * as os from 'os';
import * as path from 'path';
import * as vscode from 'vscode';
import { localize, texts } from '../../../vscode/src/i18n';
import { toolEnv } from '../../nuclear-builder/src/support';
import { Control, judge, Verdict } from './judge';
import { PLAY } from './l10n';
import { EXERCISES, exercise } from './lessons';
import { playPageHtml } from './page';
import { Done, EXAMPLES, nucStart, Run, Start, Stream } from './run';

/** The free code, the open exercise ('' for free play) and, by exercise, the learner's code and whether it is solved. */
const CODE = 'nuclear.playground.code';
const AT = 'nuclear.playground.at';
const PROGRESS = 'nuclear.playground.progress';

type Progress = Record<string, { code?: string; solved?: boolean }>;

type Message =
  | { type: 'ready' | 'stop' | 'console' }
  | { type: 'run'; code: string }
  | { type: 'code'; code: string; at: string }
  | { type: 'open'; id: string }
  | { type: 'test'; code: string; id: string };

export class PlaygroundPanel {
  private static current: PlaygroundPanel | undefined;
  private running?: Run;
  private judging?: Control;
  /** The verdicts of the last judging and its exercise. */
  private verdicts: Verdict[] = [];
  private judged = '';
  /** What the run printed so far and how it ended: a page drawn again (the language changed) shows it again. */
  private printed: { stream: Stream; text: string }[] = [];
  private done?: Done;

  private constructor(
    private readonly panel: vscode.WebviewPanel,
    private readonly context: vscode.ExtensionContext,
    private readonly folder: () => string,
    private readonly start: Start,
  ) {
    const localized = localize(panel.webview, playPageHtml);
    panel.onDidDispose(() => {
      this.running?.stop();
      this.judging?.stop();
      PlaygroundPanel.current = undefined;
      localized.dispose();
    });
    panel.webview.onDidReceiveMessage((m: Message) => this.receive(m));
  }

  /** Opens (or reveals) the page. `folder`: where the code runs (a `use` reads its files from there). */
  static show(context: vscode.ExtensionContext, folder: () => string, start: Start = nucStart): void {
    const p = PlaygroundPanel.current;
    if (p) return p.panel.reveal();
    const panel = vscode.window.createWebviewPanel('nuclear.playground', texts(PLAY).title, vscode.ViewColumn.Active, { enableScripts: true, retainContextWhenHidden: true });
    panel.iconPath = vscode.Uri.joinPath(context.extensionUri, 'icons', 'nuc-file.svg');
    PlaygroundPanel.current = new PlaygroundPanel(panel, context, folder, start);
  }

  private post(message: unknown): void {
    void this.panel.webview.postMessage(message);
  }

  private progress(): Progress {
    return this.context.globalState.get<Progress>(PROGRESS) ?? {};
  }

  private keep(id: string, change: { code?: string; solved?: boolean }): void {
    const progress = this.progress();
    progress[id] = { ...progress[id], ...change };
    void this.context.globalState.update(PROGRESS, progress);
  }

  /** The open exercise: the first one for someone who never used the page, '' (free play) when it is no longer a lesson. */
  private at(): string {
    const at = this.context.globalState.get<string>(AT) ?? (this.context.globalState.get<string>(CODE) === undefined ? EXERCISES[0].id : '');
    return exercise(at) ? at : '';
  }

  private state(): void {
    const folder = this.folder();
    const home = os.homedir();
    const at = this.at();
    this.post({
      type: 'state',
      state: {
        code: this.context.globalState.get<string>(CODE) ?? `// ${texts(PLAY)['note.hello']}\n${EXAMPLES.hello}`,
        running: this.judging ? 'test' : this.running ? 'run' : '',
        folder: folder === home ? '~' : folder.startsWith(home + path.sep) ? '~' + folder.slice(home.length) : folder,
        at,
        progress: this.progress(),
      },
      verdicts: this.judged === at ? this.verdicts : [],
    });
  }

  private save(code: string, at: string): void {
    if (!at) void this.context.globalState.update(CODE, code);
    else if (exercise(at)) this.keep(at, { code });
  }

  private receive(m: Message): void {
    switch (m.type) {
      case 'ready':
        this.state();
        for (const piece of this.printed) this.post({ type: 'out', ...piece });
        if (this.done && !this.running) this.post({ type: 'done', done: this.done });
        return;
      case 'code':
        this.save(m.code, m.at);
        return;
      case 'open':
        if (this.running || this.judging) return;
        void this.context.globalState.update(AT, exercise(m.id) ? m.id : '');
        this.printed = [];
        this.done = undefined;
        return;
      case 'stop':
        this.running?.stop();
        this.judging?.stop();
        return;
      case 'console':
        openConsole(this.folder());
        return;
      case 'run': {
        if (this.running || this.judging) return;
        this.printed = [];
        this.done = undefined;
        const run = (this.running = this.start(m.code, this.folder(), (stream, text) => {
          this.printed.push({ stream, text });
          this.post({ type: 'out', stream, text });
        }));
        void run.done.then((done) => {
          this.running = undefined;
          this.done = done;
          this.post({ type: 'done', done });
        });
        return;
      }
      case 'test': {
        const e = exercise(m.id);
        if (!e || this.running || this.judging) return;
        this.save(m.code, m.id);
        const control = (this.judging = new Control());
        this.verdicts = [];
        this.judged = m.id;
        void judge(e, m.code, this.folder(), this.start, (verdict, index) => this.post({ type: 'verdict', verdict, index }), undefined, control).then((verdicts) => {
          this.judging = undefined;
          this.verdicts = verdicts;
          const solved = verdicts.length === e.cases.length && verdicts.every((v) => v.passed);
          if (solved) this.keep(m.id, { solved: true });
          this.post({ type: 'judged', id: m.id, verdicts, solved });
        });
        return;
      }
    }
  }
}

/** The interpreter's interactive console in a terminal of the editor (one, shown again when it is still open). */
export function openConsole(folder: string): void {
  const name = 'nuc';
  const open = vscode.window.terminals.find((t) => t.name === name && t.exitStatus === undefined);
  if (open) return open.show();
  const env = toolEnv();
  const key = Object.keys(env).find((k) => k.toUpperCase() === 'PATH') ?? 'PATH';
  // the terminal's own shell runs `nuc`: a machine without it says so there, and the terminal stays to read it
  const terminal = vscode.window.createTerminal({ name, cwd: folder, env: { [key]: env[key] }, iconPath: new vscode.ThemeIcon('terminal') });
  terminal.show();
  terminal.sendText('nuc');
}

/** The commands `nuclear.playground.open` and `nuclear.playground.console`. `project`: the active project's root. */
export function activatePlayground(context: vscode.ExtensionContext, project: () => string | undefined): void {
  const folder = () => project() ?? vscode.workspace.workspaceFolders?.[0]?.uri.fsPath ?? os.homedir();
  context.subscriptions.push(
    vscode.commands.registerCommand('nuclear.playground.open', () => PlaygroundPanel.show(context, folder)),
    vscode.commands.registerCommand('nuclear.playground.console', () => openConsole(folder())),
  );
}
