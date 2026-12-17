// The MCP page of HTTP Connections, an MCP Inspector inside the editor: one editor tab per component that serves MCP
// servers (or one for the MCP servers of the environment), with one inner tab per server. A tab connects over stdio,
// Streamable HTTP or SSE (headers, a bearer token, environment variables, timeouts), and then lists and runs the
// server's tools (a form from the input schema, or JSON), reads its resources and templates (with completions),
// gets its prompts, pings it, sets its log level, answers what the server asks the client (sampling, elicitation,
// roots), and keeps the history of every JSON-RPC message (with replay) and the notifications. The session lives in
// the extension host (mcp.ts), never in the webview; `{{var}}` is resolved there; a stdio server is started only in a
// trusted workspace. Plain HTML and script, no framework.

import * as vscode from 'vscode';
import { lang, langButton, localize, pageI18n, texts, l10n } from '../../../vscode/src/i18n';
import { Endpoint, HttpModel } from './httpConnections';
import { MCP } from './l10n';
import { clean, DEFAULT_SETTINGS, fillTemplate, formArguments, LOG_LEVELS, McpServerEntry, McpSession, McpSettings, messageKind, schemaFields, splitCommand, templateVariables, toMcpJson } from './mcp';
import { scopedVars } from './request';
import { resolveVars } from './socket';

/** What the page sends: a connection's form, a request of the inspector, the user's answer to the server. */
type Message =
  | { type: 'connect'; tab: string; entry: McpServerEntry; token: string; settings: McpSettings }
  | { type: 'disconnect' | 'closeTab'; tab: string }
  | { type: 'call'; tab: string; id: number; op: string; args: unknown[] }
  | { type: 'answer'; tab: string; id: number; result?: Record<string, unknown>; error?: string }
  | { type: 'export'; entry: McpServerEntry }
  | { type: 'save'; entry: McpServerEntry }
  | { type: 'state'; state: unknown }
  | { type: 'editEnvironments' | 'selectEnvironment' };

/** What the page opens: a server tab. */
export interface McpTab {
  key: string;
  title: string;
  entry: McpServerEntry;
  description: string;
}

const OPS = new Set(['list', 'callTool', 'readResource', 'subscribe', 'getPrompt', 'complete', 'ping', 'setLogLevel', 'setRoots', 'request']);

export class McpPanel {
  private static readonly open_ = new Map<string, McpPanel>();
  private readonly panel: vscode.WebviewPanel;
  private readonly sessions = new Map<string, McpSession>();
  /** The server's requests that wait for the user, by the page's id. */
  private readonly waiting = new Map<number, { resolve: (r: Record<string, unknown>) => void; reject: (e: Error) => void }>();
  private nextAsk = 1;

  private constructor(
    context: vscode.ExtensionContext,
    private readonly model: HttpModel,
    readonly key: string,
    title: string,
  ) {
    this.panel = vscode.window.createWebviewPanel('nuclear.mcpComponent', title, vscode.ViewColumn.Active, { enableScripts: true, retainContextWhenHidden: true });
    this.panel.iconPath = vscode.Uri.joinPath(context.extensionUri, 'icons', 'nuc-file.svg');
    const restore = () => {
      this.environments();
      const saved = model.memory.get(key);
      if (saved) void this.panel.webview.postMessage({ type: 'restore', state: saved.state });
    };
    const localized = localize(this.panel.webview, mcpPageHtml, restore);
    const listener = model.onDidChange(() => this.environments());
    this.panel.onDidDispose(() => {
      McpPanel.open_.delete(key);
      localized.dispose();
      listener.dispose();
      for (const s of this.sessions.values()) void s.close();
      this.sessions.clear();
      for (const w of this.waiting.values()) w.reject(new Error('the inspector was closed'));
    });
    this.panel.webview.onDidReceiveMessage((m: Message) => {
      if (m.type === 'connect') void this.connect(m.tab, m.entry, m.token, m.settings);
      if (m.type === 'disconnect' || m.type === 'closeTab') {
        void this.sessions.get(m.tab)?.close();
        if (m.type === 'closeTab') this.sessions.delete(m.tab);
      }
      if (m.type === 'call') void this.call(m.tab, m.id, m.op, m.args);
      if (m.type === 'answer') {
        const w = this.waiting.get(m.id);
        this.waiting.delete(m.id);
        if (m.error !== undefined) w?.reject(new Error(m.error || 'rejected by the user'));
        else w?.resolve(m.result ?? {});
      }
      if (m.type === 'export') void this.export(m.entry);
      if (m.type === 'save') model.saveMcpServer(clean(m.entry));
      if (m.type === 'state') model.memory.set(key, { key, title, state: m.state });
      if (m.type === 'editEnvironments') void model.editEnvironments();
      if (m.type === 'selectEnvironment') void model.selectEnvironment();
    });
    McpPanel.open_.set(key, this);
    restore();
  }

  /** The endpoint's MCP panel, created or revealed, with its server as the active inner tab. */
  static open(context: vscode.ExtensionContext, model: HttpModel, endpoint: Endpoint): void {
    const key = `mcp::${endpoint.project}::${endpoint.component}`;
    const title = endpoint.kind === 'mcpServer' ? l10n.t('MCP servers') : `${endpoint.component} · ${endpoint.project.split('/').pop()} · MCP`;
    const p = McpPanel.open_.get(key) ?? new McpPanel(context, model, key, title);
    p.panel.reveal(vscode.ViewColumn.Active);
    const envs = model.environments();
    void p.panel.webview.postMessage({ type: 'open', tab: mcpTab(endpoint, envs.environments[envs.active]?.baseUrls ?? {}) });
  }

  static openKeys(): string[] {
    return [...McpPanel.open_.keys()];
  }

  /** The variables this panel's servers see: its component's over its project's over the environment's. */
  private vars(): Record<string, string> {
    const envs = this.model.environments();
    const rest = this.key.slice('mcp::'.length);
    const at = rest.lastIndexOf('::');
    return scopedVars(envs.environments[envs.active], at < 0 ? rest : rest.slice(0, at), at < 0 ? undefined : rest.slice(at + 2));
  }

  private environments(): void {
    const envs = this.model.environments();
    void this.panel.webview.postMessage({ type: 'environments', active: envs.active, vars: this.vars(), trusted: vscode.workspace.isTrusted });
  }

  private post(m: Record<string, unknown>): void {
    void this.panel.webview.postMessage(m);
  }

  /** The entry with every `{{var}}` resolved, the environment's headers and the token added (HTTP and SSE). */
  private resolved(entry: McpServerEntry, token: string): McpServerEntry {
    const envs = this.model.environments();
    const vars = this.vars();
    const r = (v: string) => resolveVars(v, vars);
    const map = (o: Record<string, string> = {}) => Object.fromEntries(Object.entries(o).filter(([k]) => k.trim()).map(([k, v]) => [k.trim(), r(v)]));
    if (entry.type === 'stdio') return { ...entry, command: r(entry.command ?? ''), args: (entry.args ?? []).map(r), env: map(entry.env), cwd: entry.cwd ? r(entry.cwd) : undefined };
    const headers = { ...map(envs.environments[envs.active]?.headers), ...map(entry.headers) };
    if (token.trim()) headers.Authorization = `Bearer ${r(token.trim())}`;
    return { ...entry, url: r(entry.url ?? ''), headers };
  }

  private async connect(tab: string, entry: McpServerEntry, token: string, settings: McpSettings): Promise<void> {
    if (entry.type === 'stdio' && !vscode.workspace.isTrusted) {
      return this.post({ type: 'status', tab, status: 'closed', error: l10n.t('A stdio server runs a command: trust this workspace first (Restricted Mode)') });
    }
    const target = this.resolved(entry, token);
    const missing = JSON.stringify(target).match(/\{\{([^}]+)\}\}/);
    if (missing) return this.post({ type: 'status', tab, status: 'closed', error: l10n.t('A variable of {0} is not in the environment {1}', missing[0], this.model.environments().active) });
    await this.sessions.get(tab)?.close();
    const session = new McpSession(
      {
        traffic: (dir, message) => this.post({ type: 'log', tab, entry: { at: Date.now(), dir, message } }),
        sampling: (params) => this.ask(tab, 'sampling', params),
        elicitation: (params) => this.ask(tab, 'elicitation', params),
        stderr: (text) => this.post({ type: 'stderr', tab, text }),
        closed: () => {
          if (this.sessions.get(tab) === session) this.sessions.delete(tab);
          this.post({ type: 'status', tab, status: 'closed' });
        },
      },
      settings,
    );
    this.sessions.set(tab, session);
    try {
      const info = await session.connect(target);
      this.post({ type: 'status', tab, status: 'open', info });
    } catch (e) {
      if (this.sessions.get(tab) === session) this.sessions.delete(tab);
      this.post({ type: 'status', tab, status: 'closed', error: (e as Error).message || String(e) });
    }
  }

  /** A request of the server to the client, shown to the user; the page answers it with `answer`. */
  private ask(tab: string, kind: 'sampling' | 'elicitation', params: Record<string, unknown>): Promise<Record<string, unknown>> {
    const id = this.nextAsk++;
    this.post({ type: 'ask', tab, id, kind, params });
    return new Promise((resolve, reject) => this.waiting.set(id, { resolve, reject }));
  }

  private async call(tab: string, id: number, op: string, args: unknown[]): Promise<void> {
    const session = this.sessions.get(tab);
    const start = Date.now();
    try {
      if (!session || !OPS.has(op)) throw new Error(l10n.t('not connected: connect first'));
      const fn = (session as unknown as Record<string, (...a: unknown[]) => Promise<unknown>>)[op];
      const value = await fn.apply(session, args);
      this.post({ type: 'reply', tab, id, ok: true, value, ms: Date.now() - start });
    } catch (e) {
      this.post({ type: 'reply', tab, id, ok: false, error: (e as Error).message || String(e), ms: Date.now() - start });
    }
  }

  private async export(entry: McpServerEntry): Promise<void> {
    await vscode.env.clipboard.writeText(toMcpJson([clean(entry)]));
    void vscode.window.showInformationMessage(l10n.t('Nuclear: {0} copied as mcp.json', entry.name));
  }
}

/** The tab an endpoint opens: an `mcp` of a backend (its base url and path) or a server of the environment. */
export function mcpTab(e: Endpoint, baseUrls: Record<string, string>): McpTab {
  if (e.mcp) return { key: `${e.mcp.name}`, title: e.mcp.name, entry: e.mcp, description: e.description ?? '' };
  const base = (baseUrls[e.project] || '{{baseUrl}}').replace(/\/+$/, '');
  const url = base + e.path;
  return { key: url, title: `${e.owner} ${e.path}`, entry: { name: e.owner, type: 'http', url }, description: e.description ?? '' };
}

/** The page (exported so a test parses its script). */
export function mcpPageHtml(): string {
  const nonce = Math.random().toString(36).slice(2);
  const L = texts(MCP);
  return /* html */ `<!DOCTYPE html>
<html lang="${lang()}">
<head>
<meta charset="UTF-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; img-src data:; media-src data:; script-src 'nonce-${nonce}';">
<style>
  html, body { height: 100%; margin: 0; }
  body { display: flex; flex-direction: column; font-family: var(--vscode-font-family); font-size: 13px; color: var(--vscode-foreground); background: var(--vscode-editor-background); overflow: hidden; }
  .bar { display: flex; align-items: stretch; flex: none; min-height: 32px; background: var(--vscode-editorGroupHeader-tabsBackground); border-bottom: 1px solid var(--vscode-editorGroupHeader-tabsBorder, var(--vscode-widget-border, transparent)); overflow-x: auto; }
  .t { display: flex; align-items: center; gap: 6px; padding: 0 8px 0 12px; height: 32px; cursor: pointer; border-right: 1px solid var(--vscode-tab-border, transparent); white-space: nowrap; opacity: .75; font-family: var(--vscode-editor-font-family); font-size: 12px; }
  .t.on { opacity: 1; background: var(--vscode-tab-activeBackground, var(--vscode-editor-background)); box-shadow: inset 0 -1px 0 var(--vscode-tab-activeBorder, var(--vscode-focusBorder)); }
  .t .x { opacity: .5; padding: 0 2px; border-radius: 3px; } .t .x:hover { opacity: 1; background: var(--vscode-toolbar-hoverBackground); }
  .proto { font-weight: 700; font-size: 10px; letter-spacing: .03em; color: var(--vscode-nuclearHttpConnections-component); }
  .lang { display: flex; align-items: center; padding: 0 8px; flex: none; }
  .env { margin-left: auto; display: flex; align-items: center; gap: 6px; padding: 0 10px; font-size: 11px; opacity: .8; white-space: nowrap; }
  .env a, a.act { color: var(--vscode-textLink-foreground); cursor: pointer; }
  main { flex: 1; min-height: 0; display: flex; flex-direction: column; padding: 10px 16px 8px; box-sizing: border-box; }
  #form { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .row { display: flex; gap: 6px; align-items: center; margin-bottom: 6px; flex-wrap: wrap; }
  select, input, textarea, button { font-family: var(--vscode-editor-font-family); font-size: 12px; color: var(--vscode-input-foreground); background: var(--vscode-input-background); border: 1px solid var(--vscode-input-border, transparent); padding: 4px 6px; border-radius: 2px; }
  input:focus, textarea:focus, select:focus { outline: 1px solid var(--vscode-focusBorder); outline-offset: -1px; }
  input.grow { flex: 1; min-width: 120px; }
  button { background: var(--vscode-button-background); color: var(--vscode-button-foreground); border: none; cursor: pointer; padding: 5px 12px; white-space: nowrap; }
  button:hover { background: var(--vscode-button-hoverBackground); }
  button.secondary { background: var(--vscode-button-secondaryBackground); color: var(--vscode-button-secondaryForeground); }
  button.secondary:hover { background: var(--vscode-button-secondaryHoverBackground); }
  button:disabled { opacity: .5; cursor: default; }
  button.link { background: none; color: var(--vscode-textLink-foreground); padding: 2px 4px; }
  .state { display: flex; align-items: center; gap: 6px; min-width: 104px; font-size: 11px; opacity: .9; }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--vscode-disabledForeground); flex: none; }
  .dot.open { background: var(--vscode-testing-iconPassed, #73c991); }
  .dot.connecting { background: var(--vscode-nuclearHttpConnections-put); }
  .muted { opacity: .7; font-size: 11px; }
  .err { color: var(--vscode-errorForeground); font-size: 12px; white-space: pre-wrap; }
  details { margin: 2px 0 6px; } summary { cursor: pointer; font-size: 12px; opacity: .85; }
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr)); gap: 8px 18px; padding: 6px 0; }
  table { border-collapse: collapse; width: 100%; } td { padding: 2px 4px 2px 0; } td input { width: 100%; box-sizing: border-box; }
  label.f { display: flex; flex-direction: column; gap: 2px; font-size: 11px; margin-bottom: 6px; } label.f span { opacity: .8; }
  label.c { display: flex; gap: 6px; align-items: center; font-size: 12px; }
  .tabs { display: flex; gap: 14px; margin: 6px 0 6px; border-bottom: 1px solid var(--vscode-widget-border, transparent); flex-wrap: wrap; }
  .tabs span { cursor: pointer; opacity: .6; padding-bottom: 4px; } .tabs span.on { opacity: 1; box-shadow: inset 0 -1px 0 var(--vscode-focusBorder); }
  .tabs .n { margin-left: 4px; padding: 0 5px; border-radius: 8px; font-size: 10px; background: var(--vscode-badge-background); color: var(--vscode-badge-foreground); }
  .body { flex: 1; min-height: 0; display: flex; gap: 12px; }
  .side { width: 34%; min-width: 180px; display: flex; flex-direction: column; min-height: 0; }
  .items { flex: 1; overflow: auto; border: 1px solid var(--vscode-widget-border, transparent); border-radius: 3px; }
  .item { padding: 5px 8px; cursor: pointer; border-bottom: 1px solid color-mix(in srgb, var(--vscode-foreground) 8%, transparent); }
  .item:hover { background: var(--vscode-list-hoverBackground); } .item.on { background: var(--vscode-list-activeSelectionBackground); color: var(--vscode-list-activeSelectionForeground); }
  .item b { font-family: var(--vscode-editor-font-family); font-weight: 600; font-size: 12px; } .item div { opacity: .7; font-size: 11px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .detail { flex: 1; min-width: 0; overflow: auto; }
  .chip { display: inline-block; font-family: var(--vscode-editor-font-family); font-size: 11px; padding: 1px 7px; margin: 0 4px 4px 0; border-radius: 10px; background: var(--vscode-badge-background); color: var(--vscode-badge-foreground); }
  textarea { width: 100%; box-sizing: border-box; min-height: 70px; resize: vertical; display: block; }
  pre { margin: 4px 0; padding: 6px 8px; white-space: pre-wrap; word-break: break-word; font-family: var(--vscode-editor-font-family); font-size: 12px; background: var(--vscode-textCodeBlock-background); border-radius: 3px; }
  h3 { font-size: 11px; text-transform: uppercase; letter-spacing: .04em; opacity: .7; margin: 10px 0 4px; font-weight: 600; }
  h2 { font-size: 14px; margin: 0 0 4px; font-family: var(--vscode-editor-font-family); }
  .box { border: 1px solid var(--vscode-widget-border, transparent); border-radius: 3px; padding: 8px; margin-bottom: 8px; }
  .box.bad { border-color: var(--vscode-errorForeground); }
  img.content { max-width: 100%; max-height: 320px; display: block; margin: 4px 0; }
  .log { flex: 1; overflow: auto; border: 1px solid var(--vscode-widget-border, transparent); border-radius: 3px; background: var(--vscode-textCodeBlock-background); font-family: var(--vscode-editor-font-family); font-size: 12px; }
  .m { display: grid; grid-template-columns: 92px 18px 1fr auto; gap: 0 8px; align-items: baseline; padding: 4px 10px; border-bottom: 1px solid color-mix(in srgb, var(--vscode-foreground) 8%, transparent); cursor: pointer; }
  .m:hover { background: var(--vscode-list-hoverBackground); }
  .m .time { opacity: .55; font-size: 11px; } .m .dir { font-weight: 700; text-align: center; }
  .m.in .dir { color: var(--vscode-nuclearHttpConnections-post); } .m.out .dir { color: var(--vscode-nuclearHttpConnections-get); }
  .m.error .body { color: var(--vscode-errorForeground); } .m.stderr { opacity: .75; }
  .m .body { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .m pre { grid-column: 3 / 5; }
  .k { color: var(--vscode-nuclearHttpConnections-jsonKey, var(--vscode-debugTokenExpression-name)); } .s { color: var(--vscode-nuclearHttpConnections-jsonString, var(--vscode-debugTokenExpression-string)); } .nn { color: var(--vscode-nuclearHttpConnections-jsonNumber, var(--vscode-debugTokenExpression-number)); } .bb { color: var(--vscode-nuclearHttpConnections-jsonBoolean, var(--vscode-debugTokenExpression-boolean)); }
  .none { padding: 18px; text-align: center; opacity: .6; font-size: 12px; }
  .empty { opacity: .7; padding: 24px 0; text-align: center; }
  .pane { display: none; flex: 1; min-height: 0; } .pane.on { display: flex; flex-direction: column; }
</style>
</head>
<body>
<div class="bar"><div id="tabsBar" style="display:flex"></div><div class="env">${L.env} <b id="envName"></b> · <a id="pickEnv">${L.change}</a> · <a id="editEnv">${L.edit}</a></div><div class="lang">${langButton()}</div></div>
<main>
  <div class="empty" id="empty">${L.empty}</div>
  <div id="form" style="display:none">
    <div class="row">
      <span class="state"><span class="dot" id="dot"></span><span id="stateText"></span></span>
      <select id="transport"><option value="stdio">${L['transport.stdio']}</option><option value="http">${L['transport.http']}</option><option value="sse">${L['transport.sse']}</option></select>
      <input class="grow" id="target" spellcheck="false">
      <button id="connect">${L.connect}</button>
      <button class="secondary" id="export" title="${L.exportHint}">${L.exportJson}</button>
      <button class="secondary" id="save" title="${L.saveHint}">${L.save}</button>
    </div>
    <div class="err" id="error"></div>
    <div class="muted" id="info"></div>
    <details id="conn"><summary>${L.connection}</summary>
      <div class="grid">
        <div class="http-only"><h3>${L.headers}</h3><table id="headers"></table><button class="link" id="addHeader">${L.addHeader}</button>
          <label class="f"><span>${L.token}</span><input id="token" spellcheck="false" placeholder="{{token}}"><span class="muted">${L.tokenHint}</span></label></div>
        <div class="stdio-only"><h3>${L.environment}</h3><table id="envs"></table><button class="link" id="addVar">${L.addVar}</button>
          <label class="f"><span>${L.cwd}</span><input id="cwd" spellcheck="false"></label></div>
        <div><h3>${L.timeouts}</h3>
          <label class="f"><span>${L.timeout}</span><input id="timeout" type="number" min="0"></label>
          <label class="c"><input id="reset" type="checkbox">${L.resetOnProgress}</label>
          <label class="f"><span>${L.maxTotal}</span><input id="maxTotal" type="number" min="0"></label>
          <label class="f"><span>${L.connectTimeout}</span><input id="connectTimeout" type="number" min="0"></label></div>
      </div>
    </details>
    <div class="tabs" id="sections"></div>
    <div class="pane" id="pane-tools"><div class="body"><div class="side"><div class="row"><button class="secondary" data-list="tools">${L.list}</button></div><div class="items" id="items-tools"></div></div><div class="detail" id="detail-tools"></div></div></div>
    <div class="pane" id="pane-resources"><div class="body"><div class="side"><div class="row"><button class="secondary" data-list="resources">${L.list}</button><button class="secondary" data-list="resourceTemplates">${L.templates}</button></div><div class="items" id="items-resources"></div></div><div class="detail" id="detail-resources"></div></div></div>
    <div class="pane" id="pane-prompts"><div class="body"><div class="side"><div class="row"><button class="secondary" data-list="prompts">${L.list}</button></div><div class="items" id="items-prompts"></div></div><div class="detail" id="detail-prompts"></div></div></div>
    <div class="pane" id="pane-ping"><div class="row"><button id="ping">${L.sendPing}</button><span class="muted">${L.logLevel}</span><select id="level"></select></div><div id="pings"></div></div>
    <div class="pane" id="pane-sampling"><div class="detail" id="list-sampling"></div></div>
    <div class="pane" id="pane-elicitations"><div class="detail" id="list-elicitations"></div></div>
    <div class="pane" id="pane-roots"><p class="muted">${L.rootsHint}</p><table id="roots"></table><div class="row"><button class="link" id="addRoot">${L.addRoot}</button><button id="saveRoots">${L.saveRoots}</button></div></div>
    <div class="pane" id="pane-history"><div class="row"><input id="filter" placeholder="${L.filter}" spellcheck="false"><span class="muted" id="count"></span><span style="flex:1"></span><button class="secondary" id="clear">${L.clear}</button></div>
      <details id="replayBox"><summary>${L.replay}</summary><div class="row"><span class="muted">${L.method}</span><input class="grow" id="rMethod" spellcheck="false"></div><textarea id="rParams" spellcheck="false" placeholder="${L.params}"></textarea><div class="row" style="margin-top:4px"><button id="rSend">${L.send}</button><span class="err" id="rErr"></span></div><div id="rOut"></div></details>
      <div class="log" id="log"></div></div>
    <div class="pane" id="pane-notifications"><div class="log" id="notes"></div></div>
  </div>
</main>
<script nonce="${nonce}">
  ${pageI18n(MCP)}
  const schemaFields = ${schemaFields.toString()};
  const formArguments = ${formArguments.toString()};
  const templateVariables = ${templateVariables.toString()};
  const fillTemplate = ${fillTemplate.toString()};
  const messageKind = ${messageKind.toString()};
  const splitCommand = ${splitCommand.toString()};
  const LEVELS = ${JSON.stringify(LOG_LEVELS)};
  const DEFAULTS = ${JSON.stringify(DEFAULT_SETTINGS)};
  const LOG_MAX = 1000;
  const SECTIONS = ['tools', 'resources', 'prompts', 'ping', 'sampling', 'elicitations', 'roots', 'history', 'notifications'];
  const $ = (id) => document.getElementById(id);
  const el = (tag, cls, text) => { const d = document.createElement(tag); if (cls) d.className = cls; if (text !== undefined) d.textContent = text; return d; };
  let envs = { active: 'local', vars: {}, trusted: true };
  // tabs: [{ key, title, entry, description, token, settings, status, info, error, section, lists: {tools, resources, resourceTemplates, prompts}, sel: {}, out: {}, log, pending: [], pings: [], filter, level, subs: [] }]
  let tabs = [], active = -1, saveTimer, nextCall = 1;
  const calls = new Map();
  const expanded = new Set();
  const tab = () => tabs[active];
  function save() { clearTimeout(saveTimer); saveTimer = setTimeout(() => { readForm(); vscode.postMessage({ type: 'state', state: { tabs: tabs.map((x) => ({ ...x, pending: [] })), active } }); }, 200); }
  function call(op, ...args) {
    const tb = tab(); const id = nextCall++;
    return new Promise((resolve, reject) => { calls.set(id, { resolve, reject }); vscode.postMessage({ type: 'call', tab: tb.key, id, op, args }); });
  }
  function rows(table, pairs, a, b) {
    table.innerHTML = '';
    for (const [k, v] of pairs) addRow(table, k, v, a, b);
  }
  function addRow(table, k, v, a, b) {
    const tr = el('tr'); const c1 = el('td'); c1.style.width = '38%'; const i1 = el('input'); i1.placeholder = a; i1.value = k ?? ''; i1.spellcheck = false; c1.appendChild(i1);
    const c2 = el('td'); const i2 = el('input'); i2.placeholder = b; i2.value = v ?? ''; i2.spellcheck = false; c2.appendChild(i2); tr.append(c1, c2); table.appendChild(tr);
  }
  const pairsOf = (table) => [...table.querySelectorAll('tr')].map((tr) => [...tr.querySelectorAll('input')].map((i) => i.value)).filter(([k]) => k && k.trim());
  function readForm() {
    const tb = tab(); if (!tb) return;
    const e = tb.entry; e.type = $('transport').value;
    if (e.type === 'stdio') { const words = splitCommand($('target').value); e.command = words[0] || ''; e.args = words.slice(1); }
    else e.url = $('target').value.trim();
    e.headers = Object.fromEntries(pairsOf($('headers'))); e.env = Object.fromEntries(pairsOf($('envs'))); e.cwd = $('cwd').value.trim();
    tb.token = $('token').value;
    tb.settings = { timeout: +$('timeout').value || 0, resetTimeoutOnProgress: $('reset').checked, maxTotalTimeout: +$('maxTotal').value || 0, connectTimeout: +$('connectTimeout').value || 0, roots: (tb.settings || DEFAULTS).roots };
    tb.filter = $('filter').value;
  }
  function quote(w) { return /\\s/.test(w) ? '"' + w + '"' : w; }
  function showForm() {
    const tb = tab(); const e = tb.entry;
    $('transport').value = e.type;
    $('target').value = e.type === 'stdio' ? [e.command || '', ...(e.args || [])].filter(Boolean).map(quote).join(' ') : e.url || '';
    $('target').placeholder = e.type === 'stdio' ? t('commandPlaceholder') : t('urlPlaceholder');
    document.querySelectorAll('.http-only').forEach((x) => (x.style.display = e.type === 'stdio' ? 'none' : ''));
    document.querySelectorAll('.stdio-only').forEach((x) => (x.style.display = e.type === 'stdio' ? '' : 'none'));
    rows($('headers'), Object.entries(e.headers || {}), t('name'), t('value'));
    rows($('envs'), Object.entries(e.env || {}), t('name'), t('value'));
    $('cwd').value = e.cwd || ''; $('token').value = tb.token || '';
    const s = tb.settings || DEFAULTS;
    $('timeout').value = s.timeout; $('reset').checked = s.resetTimeoutOnProgress; $('maxTotal').value = s.maxTotalTimeout; $('connectTimeout').value = s.connectTimeout;
    $('filter').value = tb.filter || '';
  }
  function showStatus() {
    const tb = tab(); const s = tb.status || 'closed';
    $('dot').className = 'dot ' + s; $('stateText').textContent = t(s);
    $('connect').textContent = s === 'closed' ? t('connect') : t('disconnect');
    for (const id of ['transport', 'target']) $(id).disabled = s !== 'closed';
    $('error').textContent = tb.error || '';
    const i = tb.info;
    $('info').textContent = i && s === 'open' ? [t('server') + ' ' + i.name + ' ' + i.version, i.protocolVersion ? t('protocol') + ' ' + i.protocolVersion : '', t('capabilities') + ': ' + Object.keys(i.capabilities || {}).join(', '), i.instructions ? t('instructions') + ': ' + i.instructions : ''].filter(Boolean).join(' · ') : tb.description || '';
  }
  function renderSections() {
    const bar = $('sections'); bar.innerHTML = ''; const tb = tab();
    for (const s of SECTIONS) {
      const sp = el('span', s === tb.section ? 'on' : '', t(s)); sp.dataset.s = s;
      const n = s === 'sampling' || s === 'elicitations' ? tb.pending.filter((p) => p.kind === (s === 'sampling' ? 'sampling' : 'elicitation')).length : 0;
      if (n) sp.appendChild(el('span', 'n', String(n)));
      sp.addEventListener('click', () => { tb.section = s; renderSections(); renderSection(); save(); }); bar.appendChild(sp);
    }
    document.querySelectorAll('.pane').forEach((p) => p.classList.toggle('on', p.id === 'pane-' + tb.section));
  }
  function renderSection() {
    const s = tab().section;
    if (s === 'tools' || s === 'resources' || s === 'prompts') renderItems(s);
    if (s === 'ping') renderPing();
    if (s === 'sampling' || s === 'elicitations') renderPending(s);
    if (s === 'roots') rows($('roots'), (tab().settings || DEFAULTS).roots.map((r) => [r.uri, r.name || '']), t('uri'), t('name'));
    if (s === 'history') renderLog();
    if (s === 'notifications') renderNotes();
  }
  // JSON with its keys, strings, numbers and literals colored (text nodes only, never HTML from the server)
  function colored(value) {
    const text = typeof value === 'string' ? value : JSON.stringify(value, null, 2);
    const pre = el('pre');
    const re = /("(?:[^"\\\\]|\\\\.)*")(\\s*:)?|(-?\\d+(?:\\.\\d+)?(?:[eE][+-]?\\d+)?)|\\b(true|false|null)\\b/g;
    let last = 0, m;
    while ((m = re.exec(text))) {
      if (m.index > last) pre.appendChild(document.createTextNode(text.slice(last, m.index)));
      pre.appendChild(el('span', m[1] ? (m[2] ? 'k' : 's') : m[3] ? 'nn' : 'bb', m[1] || m[3] || m[4]));
      if (m[2]) pre.appendChild(document.createTextNode(m[2]));
      last = re.lastIndex;
    }
    pre.appendChild(document.createTextNode(text.slice(last)));
    return pre;
  }
  function pretty(text) { try { return colored(JSON.parse(text)); } catch { const p = el('pre'); p.textContent = text; return p; } }
  // what a server answers: text, images, audio, resource links and embedded resources
  function contentBlock(c) {
    const box = el('div');
    if (c.type === 'text') box.appendChild(pretty(c.text));
    else if (c.type === 'image') { const img = el('img', 'content'); img.src = 'data:' + c.mimeType + ';base64,' + c.data; box.appendChild(img); }
    else if (c.type === 'audio') { const a = el('audio'); a.controls = true; a.src = 'data:' + c.mimeType + ';base64,' + c.data; box.appendChild(a); }
    else if (c.type === 'resource_link') { const r = el('div', 'row'); r.append(el('span', 'chip', 'link'), el('span', '', c.uri)); const b = el('button', 'link', t('read')); b.addEventListener('click', () => readUri(c.uri)); r.appendChild(b); box.appendChild(r); }
    else if (c.type === 'resource') box.appendChild(resourceContents(c.resource));
    else box.appendChild(colored(c));
    return box;
  }
  function resourceContents(r) {
    const box = el('div'); box.appendChild(el('div', 'muted', r.uri + (r.mimeType ? ' · ' + r.mimeType : '')));
    if (typeof r.text === 'string') box.appendChild(pretty(r.text));
    else if (typeof r.blob === 'string') {
      if ((r.mimeType || '').startsWith('image/')) { const img = el('img', 'content'); img.src = 'data:' + r.mimeType + ';base64,' + r.blob; box.appendChild(img); }
      else box.appendChild(el('pre', '', r.blob.length + ' base64 characters'));
    }
    return box;
  }
  function itemsOf(s) { const l = tab().lists; return s === 'resources' ? [...(l.resources || []).map((x) => ({ ...x, isTemplate: false })), ...(l.resourceTemplates || []).map((x) => ({ ...x, isTemplate: true }))] : l[s] || []; }
  const itemKey = (x) => x.uriTemplate || x.uri || x.name;
  function renderItems(s) {
    const box = $('items-' + s); box.innerHTML = ''; const tb = tab(); const list = itemsOf(s);
    if (!list.length) box.appendChild(el('div', 'none', t('noItems')));
    for (const x of list) {
      const d = el('div', 'item' + (tb.sel[s] === itemKey(x) ? ' on' : ''));
      d.appendChild(el('b', '', x.title || x.name || x.uri));
      d.appendChild(el('div', '', x.uriTemplate || x.uri || x.description || ''));
      d.addEventListener('click', () => { tb.sel[s] = itemKey(x); renderItems(s); save(); });
      box.appendChild(d);
    }
    renderDetail(s);
  }
  async function list(what) {
    const tb = tab();
    try { const r = await call('list', what); tb.lists[what] = r.value.items; tb.error = ''; } catch (e) { tb.error = String(e); }
    showStatus(); renderItems(what === 'resourceTemplates' ? 'resources' : what); save();
  }
  function fieldInput(f, value, onComplete) {
    const wrap = el('label', 'f'); wrap.appendChild(el('span', '', f.title + (f.required ? ' *' : '') + (f.description ? ' · ' + f.description : '')));
    let input;
    if (f.kind === 'boolean') { input = el('input'); input.type = 'checkbox'; input.checked = value === true || value === 'true'; }
    else if (f.kind === 'enum') { input = el('select'); input.multiple = !!f.multi; if (!f.multi && !f.required) input.appendChild(el('option', '', '')); for (const o of f.options) { const op = el('option', '', o); op.value = o; op.selected = Array.isArray(value) ? value.includes(o) : value === o; input.appendChild(op); } }
    else if (f.kind === 'json') { input = el('textarea'); input.value = value === undefined ? '' : typeof value === 'string' ? value : JSON.stringify(value, null, 2); input.spellcheck = false; }
    else { input = el('input'); input.value = value === undefined || value === null ? '' : String(value); input.spellcheck = false; if (f.kind !== 'string') input.inputMode = 'decimal'; }
    input.dataset.name = f.name; input.dataset.kind = f.kind; if (f.multi) input.dataset.multi = '1';
    if (onComplete && input.tagName === 'INPUT' && input.type !== 'checkbox') {
      const dl = el('datalist'); dl.id = 'dl-' + f.name + '-' + nextCall++; input.setAttribute('list', dl.id); wrap.appendChild(dl);
      input.addEventListener('input', () => onComplete(f.name, input.value, dl));
    }
    wrap.appendChild(input); return wrap;
  }
  function formValues(box) {
    const v = {};
    for (const i of box.querySelectorAll('[data-name]')) v[i.dataset.name] = i.type === 'checkbox' ? i.checked : i.dataset.multi ? [...i.selectedOptions].map((o) => o.value) : i.value;
    return v;
  }
  function completer(ref) {
    const caps = tab().info?.capabilities || {};
    if (!caps.completions) return undefined;
    return async (name, value, dl) => {
      try { const values = (await call('complete', ref, name, value, formValues(dl.closest('.form') || document))).value; dl.innerHTML = ''; for (const v of values) { const o = el('option'); o.value = v; dl.appendChild(o); } } catch {}
    };
  }
  function renderDetail(s) {
    const box = $('detail-' + s); box.innerHTML = ''; const tb = tab();
    const x = itemsOf(s).find((i) => itemKey(i) === tb.sel[s]);
    if (!x) { box.appendChild(el('div', 'none', t('pick'))); return; }
    box.appendChild(el('h2', '', x.title || x.name || x.uri));
    if (x.description) box.appendChild(el('p', 'muted', x.description));
    const out = el('div'); const key = s + ':' + itemKey(x); const form = el('div', 'form');
    const shown = tb.out[key]; if (shown) showResult(out, shown);
    if (s === 'tools') {
      const ann = x.annotations || {}; const chips = el('div');
      for (const [k, v] of Object.entries(ann)) chips.appendChild(el('span', 'chip', k + ': ' + JSON.stringify(v)));
      if (Object.keys(ann).length) { box.appendChild(el('h3', '', t('annotations'))); box.appendChild(chips); }
      const fields = schemaFields(x.inputSchema);
      const saved = tb.out['args:' + key] || {}; const jsonMode = !!tb.out['json:' + key];
      const raw = el('textarea'); raw.spellcheck = false; raw.value = JSON.stringify(formArguments(fields, saved).args, null, 2);
      if (jsonMode) form.appendChild(raw); else for (const f of fields) form.appendChild(fieldInput(f, saved[f.name] ?? f.default));
      const meta = el('textarea'); meta.placeholder = t('meta'); meta.spellcheck = false; meta.value = tb.out['meta:' + key] || ''; meta.style.minHeight = '34px';
      const row = el('div', 'row'); const run = el('button', '', t('run')); const toggle = el('button', 'link', jsonMode ? t('asForm') : t('asJson')); const err = el('span', 'err');
      toggle.addEventListener('click', () => { if (!jsonMode) tb.out['args:' + key] = formValues(form); tb.out['json:' + key] = !jsonMode; renderDetail(s); save(); });
      run.addEventListener('click', async () => {
        let args;
        if (jsonMode) { try { args = JSON.parse(raw.value || '{}'); } catch (e) { err.textContent = String(e); return; } }
        else { const values = formValues(form); tb.out['args:' + key] = values; const r = formArguments(fields, values); if (r.problem) { err.textContent = r.problem; return; } args = r.args; }
        let metaValue; tb.out['meta:' + key] = meta.value;
        if (meta.value.trim()) { try { metaValue = JSON.parse(meta.value); } catch (e) { err.textContent = '_meta: ' + e; return; } }
        err.textContent = ''; run.disabled = true;
        tb.out[key] = await settle(call('callTool', x.name, args, metaValue)); run.disabled = false; redraw(tb, s); save();
      });
      row.append(run, toggle, err);
      box.append(form, meta, row, out);
      const schemas = el('details'); schemas.appendChild(el('summary', '', t('inputSchema') + (x.outputSchema ? ' · ' + t('outputSchema') : '')));
      schemas.appendChild(colored(x.inputSchema || {})); if (x.outputSchema) schemas.appendChild(colored(x.outputSchema)); box.appendChild(schemas);
    } else if (s === 'resources') {
      let uri = x.uri;
      if (x.isTemplate) {
        const names = templateVariables(x.uriTemplate); const saved = tb.out['args:' + key] || {};
        const done = completer({ type: 'ref/resource', uri: x.uriTemplate });
        for (const n of names) form.appendChild(fieldInput({ name: n, kind: 'string', title: n, description: '', required: true, options: [] }, saved[n], done));
        box.appendChild(form);
      } else box.appendChild(el('div', 'muted', x.uri + (x.mimeType ? ' · ' + x.mimeType : '')));
      const row = el('div', 'row'); const read = el('button', '', t('read')); row.appendChild(read);
      read.addEventListener('click', async () => {
        if (x.isTemplate) { const v = formValues(form); tb.out['args:' + key] = v; uri = fillTemplate(x.uriTemplate, v); }
        tb.out[key] = await settle(call('readResource', uri)); redraw(tb, s); save();
      });
      if (!x.isTemplate && tb.info?.capabilities?.resources?.subscribe) {
        const on = tb.subs.includes(x.uri); const sub = el('button', 'secondary', on ? t('unsubscribe') : t('subscribe'));
        sub.addEventListener('click', async () => { const r = await settle(call('subscribe', x.uri, !on)); if (r.ok) tb.subs = on ? tb.subs.filter((u) => u !== x.uri) : [...tb.subs, x.uri]; else tb.error = r.error; showStatus(); renderDetail(s); save(); });
        row.appendChild(sub);
      }
      box.append(row, out);
    } else if (s === 'prompts') {
      const saved = tb.out['args:' + key] || {}; const done = completer({ type: 'ref/prompt', name: x.name });
      for (const a of x.arguments || []) form.appendChild(fieldInput({ name: a.name, kind: 'string', title: a.title || a.name, description: a.description || '', required: !!a.required, options: [] }, saved[a.name], done));
      const row = el('div', 'row'); const get = el('button', '', t('get')); const err = el('span', 'err'); row.append(get, err);
      get.addEventListener('click', async () => {
        const v = formValues(form); tb.out['args:' + key] = v;
        const missing = (x.arguments || []).find((a) => a.required && !v[a.name]); if (missing) { err.textContent = missing.name + ': ' + t('required'); return; }
        err.textContent = ''; const args = Object.fromEntries(Object.entries(v).filter(([, val]) => val !== ''));
        tb.out[key] = await settle(call('getPrompt', x.name, args)); redraw(tb, s); save();
      });
      box.append(form, row, out);
    }
  }
  // an answer is drawn where its item is shown now (the user may have gone to another section or tab meanwhile)
  function redraw(tb, s) { if (tb === tab() && tb.section === s) renderDetail(s); }
  // a call answers { value, ms }; settle never throws: { ok, value, ms } or { ok: false, error }
  async function settle(p) { try { const r = await p; return { ok: true, value: r.value, ms: r.ms }; } catch (e) { return { ok: false, error: e.message || String(e) }; } }
  async function readUri(uri) { const tb = tab(); tb.section = 'resources'; tb.out['link:' + uri] = await settle(call('readResource', uri)); renderSections(); const box = $('detail-resources'); box.innerHTML = ''; box.appendChild(el('h2', '', uri)); const out = el('div'); box.appendChild(out); showResult(out, tb.out['link:' + uri]); }
  function showResult(out, r) {
    out.innerHTML = ''; out.appendChild(el('h3', '', t('result') + (r.ms !== undefined ? ' · ' + t('took', r.ms) : '')));
    if (!r.ok) { out.appendChild(el('div', 'err', r.error)); return; }
    const v = r.value || {}; const box = el('div', 'box' + (v.isError ? ' bad' : ''));
    if (v.isError) box.appendChild(el('div', 'err', t('toolError')));
    for (const c of v.content || []) box.appendChild(contentBlock(c));
    for (const c of v.contents || []) box.appendChild(resourceContents(c));
    for (const m of v.messages || []) { const d = el('div'); d.appendChild(el('span', 'chip', m.role)); d.appendChild(contentBlock(m.content)); box.appendChild(d); }
    if (v.description && v.messages) box.prepend(el('div', 'muted', v.description));
    if (v.structuredContent !== undefined) { box.appendChild(el('h3', '', t('structured'))); box.appendChild(colored(v.structuredContent)); }
    if (!box.childNodes.length) box.appendChild(colored(v));
    out.appendChild(box);
  }
  function renderPing() {
    const sel = $('level'); sel.innerHTML = ''; for (const l of LEVELS) { const o = el('option', '', l); o.value = l; sel.appendChild(o); } sel.value = tab().level || 'info';
    sel.disabled = !tab().info?.capabilities?.logging;
    const box = $('pings'); box.innerHTML = '';
    for (const p of tab().pings.slice().reverse()) box.appendChild(el('div', p.ok ? 'muted' : 'err', new Date(p.at).toTimeString().slice(0, 8) + ' · ' + (p.ok ? t('pingTook', p.ms) : p.error)));
  }
  function renderPending(s) {
    const box = $('list-' + s); box.innerHTML = ''; const tb = tab(); const kind = s === 'sampling' ? 'sampling' : 'elicitation';
    const mine = tb.pending.filter((p) => p.kind === kind);
    if (!mine.length) box.appendChild(el('div', 'none', t('noPending')));
    for (const p of mine) {
      const card = el('div', 'box');
      const done = (result, error) => { vscode.postMessage({ type: 'answer', tab: tb.key, id: p.id, result, error }); tb.pending = tb.pending.filter((x) => x !== p); renderSections(); renderPending(s); };
      if (kind === 'sampling') {
        card.appendChild(el('div', 'muted', t('samplingAsk')));
        if (p.params.systemPrompt) card.appendChild(el('pre', '', p.params.systemPrompt));
        for (const m of p.params.messages || []) { const d = el('div'); d.appendChild(el('span', 'chip', m.role)); d.appendChild(contentBlock(m.content)); card.appendChild(d); }
        card.appendChild(el('div', 'muted', 'maxTokens ' + p.params.maxTokens + (p.params.modelPreferences ? ' · ' + JSON.stringify(p.params.modelPreferences) : '')));
        const reply = el('textarea'); reply.placeholder = t('reply'); const model = el('input'); model.value = 'human'; model.title = t('model');
        const row = el('div', 'row'); const ok = el('button', '', t('approve')); const no = el('button', 'secondary', t('reject')); row.append(el('span', 'muted', t('model')), model, ok, no);
        ok.addEventListener('click', () => done({ role: 'assistant', model: model.value || 'human', stopReason: 'endTurn', content: { type: 'text', text: reply.value } }));
        no.addEventListener('click', () => done(undefined, 'the user rejected the sampling request'));
        card.append(reply, row);
      } else {
        card.appendChild(el('div', 'muted', t('elicitAsk'))); card.appendChild(el('h2', '', p.params.message || ''));
        const fields = schemaFields(p.params.requestedSchema); const form = el('div', 'form');
        for (const f of fields) form.appendChild(fieldInput(f, f.default));
        const row = el('div', 'row'); const ok = el('button', '', t('accept')); const dec = el('button', 'secondary', t('decline')); const can = el('button', 'secondary', t('cancel')); const err = el('span', 'err'); row.append(ok, dec, can, err);
        ok.addEventListener('click', () => { const r = formArguments(fields, formValues(form)); if (r.problem) { err.textContent = r.problem; return; } done({ action: 'accept', content: r.args }); });
        dec.addEventListener('click', () => done({ action: 'decline' })); can.addEventListener('click', () => done({ action: 'cancel' }));
        card.append(form, row);
      }
      box.appendChild(card);
    }
  }
  const ARROW = { in: '↓', out: '↑' };
  function time(at) { const d = new Date(at); return d.toTimeString().slice(0, 8) + '.' + String(d.getMilliseconds()).padStart(3, '0'); }
  function summary(e) { if (e.dir === 'stderr') return e.text; const k = messageKind(e.message); return k.kind + ' ' + (k.method || '#' + k.id) + (k.method && k.id !== undefined ? ' #' + k.id : ''); }
  function logRow(e, i, box) {
    const open = expanded.has(e.at + ':' + i);
    const k = e.message ? messageKind(e.message) : { kind: 'stderr' };
    const d = el('div', 'm ' + (e.dir === 'stderr' ? 'stderr' : e.dir) + (k.kind === 'error' ? ' error' : ''));
    d.append(el('span', 'time', time(e.at)), el('span', 'dir', ARROW[e.dir] || '·'), el('span', 'body', summary(e)));
    const side = el('span', 'muted');
    if (k.kind === 'request' && e.dir === 'out') { const rp = el('button', 'link', t('replay')); rp.title = t('replayHint'); rp.addEventListener('click', (ev) => { ev.stopPropagation(); $('replayBox').open = true; $('rMethod').value = e.message.method; $('rParams').value = JSON.stringify(e.message.params || {}, null, 2); }); side.appendChild(rp); }
    const cp = el('button', 'link', t('copy')); cp.addEventListener('click', (ev) => { ev.stopPropagation(); navigator.clipboard.writeText(e.message ? JSON.stringify(e.message, null, 2) : e.text); }); side.appendChild(cp);
    d.appendChild(side);
    if (open) d.appendChild(e.message ? colored(e.message) : el('pre', '', e.text));
    d.addEventListener('click', () => { if (getSelection().toString()) return; const id = e.at + ':' + i; open ? expanded.delete(id) : expanded.add(id); box === $('log') ? renderLog() : renderNotes(); });
    box.appendChild(d);
  }
  function renderLog() {
    const tb = tab(); const box = $('log'); const f = $('filter').value.toLowerCase();
    const shown = tb.log.map((e, i) => [e, i]).filter(([e]) => !f || (e.message ? JSON.stringify(e.message) : e.text).toLowerCase().includes(f));
    $('count').textContent = shown.length === tb.log.length ? String(tb.log.length) : t('count', shown.length, tb.log.length);
    const atEnd = box.scrollTop + box.clientHeight >= box.scrollHeight - 4; box.innerHTML = '';
    if (!shown.length) box.appendChild(el('div', 'none', t('noMessages')));
    for (const [e, i] of shown) logRow(e, i, box);
    if (atEnd) box.scrollTop = box.scrollHeight;
  }
  function renderNotes() {
    const tb = tab(); const box = $('notes'); box.innerHTML = '';
    const notes = tb.log.map((e, i) => [e, i]).filter(([e]) => e.dir === 'in' && e.message && messageKind(e.message).kind === 'notification');
    if (!notes.length) box.appendChild(el('div', 'none', t('noMessages')));
    for (const [e, i] of notes) logRow(e, i, box);
  }
  function renderTabs() {
    const bar = $('tabsBar'); bar.innerHTML = '';
    tabs.forEach((tb, i) => {
      const d = el('div', 't' + (i === active ? ' on' : ''));
      d.append(el('span', 'dot ' + (tb.status || 'closed')), el('span', 'proto', 'MCP'), el('span', '', tb.title));
      const x = el('span', 'x', '×'); x.title = t('close'); x.addEventListener('click', (ev) => { ev.stopPropagation(); closeTab(i); }); d.appendChild(x);
      d.title = tb.entry.url || tb.entry.command || ''; d.addEventListener('click', () => show(i)); bar.appendChild(d);
    });
  }
  function show(i) {
    if (tab()) readForm();
    active = i; const tb = tab();
    $('empty').style.display = tb ? 'none' : ''; $('form').style.display = tb ? '' : 'none';
    renderTabs(); if (!tb) { save(); return; }
    showForm(); showStatus(); renderSections(); renderSection(); save();
  }
  function closeTab(i) {
    vscode.postMessage({ type: 'closeTab', tab: tabs[i].key });
    tabs.splice(i, 1);
    const next = tabs.length ? Math.min(active >= i ? active - 1 : active, tabs.length - 1) : -1;
    active = -1; show(Math.max(next, tabs.length ? 0 : -1));
  }
  function fresh(o) { return { key: o.key, title: o.title, entry: o.entry, description: o.description, token: '', settings: { ...DEFAULTS }, status: 'closed', info: undefined, error: '', section: 'tools', lists: {}, sel: {}, out: {}, log: [], pending: [], pings: [], filter: '', level: 'info', subs: [] }; }
  function open(o) {
    let i = tabs.findIndex((x) => x.key === o.key);
    if (i < 0) { tabs.push(fresh(o)); i = tabs.length - 1; }
    active = -1; show(i);
  }
  window.addEventListener('message', (ev) => {
    const m = ev.data;
    if (m.type === 'environments') { envs = m; $('envName').textContent = m.active; }
    if (m.type === 'open') open(m.tab);
    if (m.type === 'restore' && m.state && m.state.tabs) {
      tabs = m.state.tabs.map((x) => ({ ...fresh(x), ...x, status: 'closed', info: undefined, pending: [] })); active = -1;
      show(m.state.active >= 0 && m.state.active < tabs.length ? m.state.active : tabs.length ? 0 : -1);
    }
    const tb = tabs.find((x) => x.key === m.tab);
    if (!tb) return;
    if (m.type === 'reply') { const c = calls.get(m.id); calls.delete(m.id); if (c) (m.ok ? c.resolve({ value: m.value, ms: m.ms }) : c.reject(new Error(m.error))); }
    if (m.type === 'status') {
      tb.status = m.status; tb.error = m.error || ''; if (m.info) tb.info = m.info;
      if (m.status === 'closed') { tb.pending = []; tb.subs = []; }
      renderTabs(); if (tb === tab()) { showStatus(); renderSections(); renderSection(); }
      if (m.status === 'open' && tb === tab()) for (const w of ['tools', 'resources', 'resourceTemplates', 'prompts']) { const cap = w === 'resourceTemplates' ? 'resources' : w; if (tb.info.capabilities[cap]) list(w); }
      save();
    }
    if (m.type === 'log' || m.type === 'stderr') {
      tb.log.push(m.type === 'log' ? m.entry : { at: Date.now(), dir: 'stderr', text: m.text }); if (tb.log.length > LOG_MAX) tb.log.splice(0, tb.log.length - LOG_MAX);
      if (tb === tab() && (tb.section === 'history' || tb.section === 'notifications')) renderSection();
      save();
    }
    if (m.type === 'ask') {
      tb.pending.push({ id: m.id, kind: m.kind, params: m.params });
      if (tb === tab()) { tb.section = m.kind === 'sampling' ? 'sampling' : 'elicitations'; renderSections(); renderSection(); }
    }
  });
  document.querySelectorAll('[data-list]').forEach((b) => b.addEventListener('click', () => list(b.dataset.list)));
  $('transport').addEventListener('change', () => { readForm(); showForm(); save(); });
  $('connect').addEventListener('click', () => {
    readForm(); const tb = tab();
    if (tb.status === 'closed') { tb.status = 'connecting'; tb.error = ''; tb.lists = {}; vscode.postMessage({ type: 'connect', tab: tb.key, entry: tb.entry, token: tb.token, settings: tb.settings }); }
    else vscode.postMessage({ type: 'disconnect', tab: tb.key });
    showStatus(); renderTabs();
  });
  $('export').addEventListener('click', () => { readForm(); vscode.postMessage({ type: 'export', entry: tab().entry }); });
  $('save').addEventListener('click', () => { readForm(); vscode.postMessage({ type: 'save', entry: tab().entry }); });
  $('addHeader').addEventListener('click', () => { addRow($('headers'), '', '', t('name'), t('value')); });
  $('addVar').addEventListener('click', () => { addRow($('envs'), '', '', t('name'), t('value')); });
  $('addRoot').addEventListener('click', () => { addRow($('roots'), 'file:///', '', t('uri'), t('name')); });
  $('saveRoots').addEventListener('click', async () => {
    const tb = tab(); tb.settings.roots = pairsOf($('roots')).map(([uri, name]) => (name ? { uri, name } : { uri }));
    if (tb.status === 'open') { const r = await settle(call('setRoots', tb.settings.roots)); if (!r.ok) { tb.error = r.error; showStatus(); } }
    save();
  });
  $('ping').addEventListener('click', async () => { const tb = tab(); const r = await settle(call('ping')); tb.pings.push({ at: Date.now(), ok: r.ok, ms: r.value, error: r.error }); renderPing(); save(); });
  $('level').addEventListener('change', async () => { const tb = tab(); tb.level = $('level').value; const r = await settle(call('setLogLevel', tb.level)); if (!r.ok) { tb.error = r.error; showStatus(); } save(); });
  $('rSend').addEventListener('click', async () => {
    let params; try { params = $('rParams').value.trim() ? JSON.parse($('rParams').value) : undefined; } catch (e) { $('rErr').textContent = String(e); return; }
    $('rErr').textContent = ''; const r = await settle(call('request', $('rMethod').value.trim(), params)); const out = $('rOut'); showResult(out, r);
  });
  $('filter').addEventListener('input', () => { renderLog(); save(); });
  $('clear').addEventListener('click', () => { tab().log = []; expanded.clear(); renderLog(); renderNotes(); save(); });
  $('editEnv').addEventListener('click', () => vscode.postMessage({ type: 'editEnvironments' }));
  $('pickEnv').addEventListener('click', () => vscode.postMessage({ type: 'selectEnvironment' }));
  document.addEventListener('input', (ev) => { if (ev.target.closest('#conn')) save(); });
</script>
</body>
</html>`;
}
