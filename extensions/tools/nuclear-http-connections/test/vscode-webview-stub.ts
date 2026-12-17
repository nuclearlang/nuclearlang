// A stand-in for the `vscode` module in the MCP page test (mcpPage.test.ts): one webview panel, bridged by the test to
// a jsdom window, the clipboard in memory, the texts in English. Only what the MCP panel and its imports use.
export const env = { language: 'en', clipboard: { writeText: async (t: string) => void (clip.text = t) } };
export const clip = { text: '' };
export const l10n = { t: (m: string, ...a: unknown[]) => m.replace(/\{(\d+)\}/g, (_, i) => String(a[+i])) };
const disposable = { dispose() {} };
export class EventEmitter<T> { private ls: ((e: T) => void)[] = []; event = (l: (e: T) => void) => (this.ls.push(l), disposable); fire(e: T) { for (const l of this.ls) l(e); } }
export const workspace = { isTrusted: true, workspaceFolders: undefined as unknown, getConfiguration: () => ({ get: <T>(_k: string, f?: T) => f }), onDidChangeConfiguration: () => disposable };
export const bridge: { html?: string; toPage?: (m: unknown) => void; fromPage?: (m: unknown) => void } = {};
export const window = {
  showInformationMessage: async () => undefined,
  showErrorMessage: async () => undefined,
  createWebviewPanel: () => ({
    webview: {
      set html(h: string) { bridge.html = h; },
      get html() { return bridge.html ?? ''; },
      postMessage: async (m: unknown) => (bridge.toPage?.(m), true),
      onDidReceiveMessage: (cb: (m: unknown) => void) => { const prev = bridge.fromPage; bridge.fromPage = (m) => { prev?.(m); cb(m); }; return disposable; },
    },
    reveal() {}, onDidDispose: () => disposable, iconPath: undefined,
  }),
  createStatusBarItem: () => ({ show() {}, hide() {}, dispose() {} }),
};
export const commands = { registerCommand: () => disposable, executeCommand: async () => undefined };
export const ViewColumn = { Active: -1, Beside: -2 };
export const Uri = { joinPath: () => ({}), file: (f: string) => ({ fsPath: f }) };
export const StatusBarAlignment = { Right: 2 };
export const ConfigurationTarget = { Global: 1 };
