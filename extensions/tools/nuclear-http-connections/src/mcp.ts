// The MCP side of HTTP Connections without `vscode`, so the tests drive it: a session with an MCP server (stdio,
// Streamable HTTP or SSE) over the official client (`@modelcontextprotocol/client`, the one MCP Inspector uses), every
// JSON-RPC message that goes either way, the server's requests to the client (sampling, elicitation, roots) answered by
// the page, and the servers file (`mcp.json`) read and written in the formats the clients share. The functions marked
// "page" are also inlined into the MCP page (mcpPanel.ts) by their source: they use nothing outside their own body.

import { Client, SSEClientTransport, StreamableHTTPClientTransport } from '@modelcontextprotocol/client';
import type { JSONRPCMessage, LoggingLevel, Transport } from '@modelcontextprotocol/client';
import { StdioClientTransport } from '@modelcontextprotocol/client/stdio';

export type McpTransport = 'stdio' | 'http' | 'sse';

/** One server, as `mcp.json` names it (MCP Inspector, Claude, Cursor): a command (stdio) or a url (http, sse). */
export interface McpServerEntry {
  name: string;
  type: McpTransport;
  command?: string;
  args?: string[];
  env?: Record<string, string>;
  cwd?: string;
  url?: string;
  headers?: Record<string, string>;
}

/** The settings of a connection (MCP Inspector's): its timeouts, in milliseconds, and the roots it shares. */
export interface McpSettings {
  /** Each request's timeout (MCP Inspector's default: 60 s, the SDK's too). */
  timeout: number;
  /** A progress notification restarts the request's timeout. */
  resetTimeoutOnProgress: boolean;
  /** The longest a request may take, progress or not (0: no limit). */
  maxTotalTimeout: number;
  /** The connection's own timeout (0: none). */
  connectTimeout: number;
  roots: { uri: string; name?: string }[];
}

export const DEFAULT_SETTINGS: McpSettings = { timeout: 60000, resetTimeoutOnProgress: true, maxTotalTimeout: 0, connectTimeout: 30000, roots: [] };

export const LOG_LEVELS: LoggingLevel[] = ['debug', 'info', 'notice', 'warning', 'error', 'critical', 'alert', 'emergency'];

/** What the session tells its owner: each message either way, the server's requests the user answers, its stderr. */
export interface McpEvents {
  /** A JSON-RPC message: `out` from the client, `in` from the server. */
  traffic(dir: 'in' | 'out', message: JSONRPCMessage): void;
  /** `sampling/createMessage`: the user writes the model's answer, or refuses. */
  sampling(params: Record<string, unknown>): Promise<Record<string, unknown>>;
  /** `elicitation/create`: the user fills the form (`accept`), or declines or cancels. */
  elicitation(params: Record<string, unknown>): Promise<Record<string, unknown>>;
  /** A line the server wrote to its stderr (stdio). */
  stderr(text: string): void;
  /** The connection closed (the server ended, or `close()`). */
  closed(): void;
}

/** What the server said of itself when the session started. */
export interface McpServerInfo {
  name: string;
  version: string;
  title?: string;
  protocolVersion?: string;
  instructions?: string;
  capabilities: Record<string, unknown>;
}

/** A session with one MCP server: connect, then the Inspector's requests; every message goes through `events.traffic`. */
export class McpSession {
  private client?: Client;
  private roots: { uri: string; name?: string }[] = [];

  constructor(
    private readonly events: McpEvents,
    private settings: McpSettings = DEFAULT_SETTINGS,
  ) {}

  get connected(): boolean {
    return this.client !== undefined;
  }

  async connect(entry: McpServerEntry): Promise<McpServerInfo> {
    await this.close();
    this.roots = [...this.settings.roots];
    const transport = tapped(transportOf(entry, this.events), this.events);
    const client = new Client(
      { name: 'nuclear-http-connections', version: '1.0.0' },
      { capabilities: { sampling: {}, elicitation: { form: {} }, roots: { listChanged: true } }, logger: {} },
    );
    client.setRequestHandler('sampling/createMessage', async (request) => (await this.events.sampling(request.params as Record<string, unknown>)) as never);
    client.setRequestHandler('elicitation/create', async (request) => (await this.events.elicitation(request.params as Record<string, unknown>)) as never);
    client.setRequestHandler('roots/list', async () => ({ roots: this.roots }));
    client.onclose = () => {
      if (this.client === client) this.client = undefined;
      this.events.closed();
    };
    const connecting = client.connect(transport, { timeout: this.settings.connectTimeout || undefined } as never);
    await (this.settings.connectTimeout ? withTimeout(connecting, this.settings.connectTimeout) : connecting).catch(async (e: unknown) => {
      await client.close().catch(() => undefined);
      throw e;
    });
    this.client = client;
    const server = client.getServerVersion();
    return {
      name: server?.name ?? '',
      version: server?.version ?? '',
      title: server?.title,
      protocolVersion: client.getNegotiatedProtocolVersion(),
      instructions: client.getInstructions(),
      capabilities: (client.getServerCapabilities() ?? {}) as Record<string, unknown>,
    };
  }

  setSettings(settings: McpSettings): void {
    this.settings = settings;
  }

  private options(): Record<string, unknown> {
    const s = this.settings;
    return { timeout: s.timeout || undefined, resetTimeoutOnProgress: s.resetTimeoutOnProgress, maxTotalTimeout: s.maxTotalTimeout || undefined, onprogress: () => undefined };
  }

  private get c(): Client {
    if (!this.client) throw new Error('not connected: connect first');
    return this.client;
  }

  /** A list (`tools`, `resources`, `resourceTemplates`, `prompts`): every page walked, or the page of `cursor` and
   * the next one's cursor. */
  async list(what: 'tools' | 'resources' | 'resourceTemplates' | 'prompts', cursor?: string): Promise<{ items: unknown[]; nextCursor?: string }> {
    const params = cursor ? { cursor } : undefined;
    const o = this.options();
    if (what === 'tools') {
      const r = await this.c.listTools(params, o);
      return { items: r.tools, nextCursor: r.nextCursor };
    }
    if (what === 'resources') {
      const r = await this.c.listResources(params, o);
      return { items: r.resources, nextCursor: r.nextCursor };
    }
    if (what === 'resourceTemplates') {
      const r = await this.c.listResourceTemplates(params, o);
      return { items: r.resourceTemplates, nextCursor: r.nextCursor };
    }
    const r = await this.c.listPrompts(params, o);
    return { items: r.prompts, nextCursor: r.nextCursor };
  }

  callTool(name: string, args: Record<string, unknown>, meta?: Record<string, unknown>): Promise<unknown> {
    return this.c.callTool({ name, arguments: args, ...(meta ? { _meta: meta } : {}) }, this.options());
  }

  readResource(uri: string): Promise<unknown> {
    return this.c.readResource({ uri }, this.options());
  }

  subscribe(uri: string, on: boolean): Promise<unknown> {
    return on ? this.c.subscribeResource({ uri }, this.options()) : this.c.unsubscribeResource({ uri }, this.options());
  }

  getPrompt(name: string, args: Record<string, string>): Promise<unknown> {
    return this.c.getPrompt({ name, arguments: args }, this.options());
  }

  /** The values the server offers for an argument of a prompt or a resource template (`completion/complete`). */
  async complete(ref: { type: 'ref/prompt'; name: string } | { type: 'ref/resource'; uri: string }, argument: string, value: string, context: Record<string, string>): Promise<string[]> {
    const r = await this.c.complete({ ref, argument: { name: argument, value }, context: { arguments: context } }, this.options());
    return r.completion.values;
  }

  /** The round trip of a `ping`, in milliseconds. */
  async ping(): Promise<number> {
    const start = Date.now();
    await this.c.ping(this.options());
    return Date.now() - start;
  }

  setLogLevel(level: LoggingLevel): Promise<unknown> {
    return this.c.setLoggingLevel(level, this.options());
  }

  /** Changes the roots the client shares and tells the server (`notifications/roots/list_changed`). */
  async setRoots(roots: { uri: string; name?: string }[]): Promise<void> {
    this.roots = roots;
    if (this.client) await this.client.sendRootsListChanged();
  }

  /** Sends a request as written (the history's replay): its method and params. */
  request(method: string, params?: Record<string, unknown>): Promise<unknown> {
    return this.c.request({ method, params } as never, this.options());
  }

  async close(): Promise<void> {
    const client = this.client;
    this.client = undefined;
    await client?.close().catch(() => undefined);
  }
}

function transportOf(entry: McpServerEntry, events: McpEvents): Transport {
  if (entry.type === 'stdio') {
    if (!entry.command?.trim()) throw new Error('a stdio server needs its command');
    const t = new StdioClientTransport({ command: entry.command.trim(), args: entry.args ?? [], env: { ...processEnv(), ...(entry.env ?? {}) }, cwd: entry.cwd || undefined, stderr: 'pipe' });
    t.stderr?.on('data', (chunk: Buffer) => events.stderr(chunk.toString()));
    return t as Transport;
  }
  const url = new URL(entry.url ?? '');
  const requestInit = { headers: entry.headers ?? {} };
  return (entry.type === 'sse' ? new SSEClientTransport(url, { requestInit }) : new StreamableHTTPClientTransport(url, { requestInit })) as Transport;
}

function processEnv(): Record<string, string> {
  return Object.fromEntries(Object.entries(process.env).filter((e): e is [string, string] => typeof e[1] === 'string'));
}

/** The transport with every message it sends and receives reported (the history). The client sets `onmessage`
 * when it connects: the getter hands it a function that reports first. */
function tapped(t: Transport, events: McpEvents): Transport {
  const send = t.send.bind(t);
  t.send = (message, options) => {
    events.traffic('out', message);
    return send(message, options);
  };
  let inner: Transport['onmessage'];
  Object.defineProperty(t, 'onmessage', {
    configurable: true,
    get: () => (inner ? (message: JSONRPCMessage, extra?: unknown) => (events.traffic('in', message), (inner as (m: JSONRPCMessage, e?: unknown) => void)(message, extra)) : undefined),
    set: (fn: Transport['onmessage']) => (inner = fn),
  });
  return t;
}

function withTimeout<T>(p: Promise<T>, ms: number): Promise<T> {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error(`no answer after ${ms} ms (the connection's timeout)`)), ms);
    p.then(
      (v) => (clearTimeout(timer), resolve(v)),
      (e: unknown) => (clearTimeout(timer), reject(e)),
    );
  });
}

// ---------- the servers file: mcp.json ----------

/** The servers of an `mcp.json`: `mcpServers` (MCP Inspector, Claude Desktop, Claude Code, Cursor) or `servers`
 * (VS Code). The transport is `type` when given (`streamable-http` and `streamableHttp` are `http`), else a command is
 * stdio and a url ending in `/sse` is SSE. */
export function parseMcpJson(text: string): McpServerEntry[] {
  const o = JSON.parse(text) as Record<string, unknown>;
  const servers = (o.mcpServers ?? o.servers ?? {}) as Record<string, Record<string, unknown>>;
  const out: McpServerEntry[] = [];
  for (const [name, s] of Object.entries(servers)) {
    if (!s || typeof s !== 'object') continue;
    const raw = String(s.type ?? s.transport ?? '').toLowerCase();
    const url = typeof s.url === 'string' ? s.url : typeof s.serverUrl === 'string' ? s.serverUrl : undefined;
    const type: McpTransport = raw === 'sse' ? 'sse' : raw === 'stdio' ? 'stdio' : raw ? 'http' : typeof s.command === 'string' ? 'stdio' : url && /\/sse\/?$/.test(url) ? 'sse' : 'http';
    const strings = (v: unknown) => (Array.isArray(v) ? v.map(String) : undefined);
    const record = (v: unknown) => (v && typeof v === 'object' && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, String(x)])) : undefined);
    out.push(
      clean({ name, type, command: typeof s.command === 'string' ? s.command : undefined, args: strings(s.args), env: record(s.env), cwd: typeof s.cwd === 'string' ? s.cwd : undefined, url, headers: record(s.headers) }),
    );
  }
  return out;
}

/** The servers as an `mcp.json` (`mcpServers`, the format MCP Inspector, Claude and Cursor read). */
export function toMcpJson(entries: McpServerEntry[]): string {
  const servers: Record<string, unknown> = {};
  for (const e of entries) {
    const { name, ...rest } = clean(e);
    servers[name] = e.type === 'stdio' ? { type: 'stdio', command: rest.command, args: rest.args ?? [], ...(rest.env ? { env: rest.env } : {}), ...(rest.cwd ? { cwd: rest.cwd } : {}) } : { type: e.type, url: rest.url, ...(rest.headers ? { headers: rest.headers } : {}) };
  }
  return JSON.stringify({ mcpServers: servers }, null, 2) + '\n';
}

/** An entry without its empty fields. */
export function clean(e: McpServerEntry): McpServerEntry {
  const out: McpServerEntry = { name: e.name, type: e.type };
  if (e.command) out.command = e.command;
  if (e.args?.length) out.args = e.args;
  if (e.env && Object.keys(e.env).length) out.env = e.env;
  if (e.cwd) out.cwd = e.cwd;
  if (e.url) out.url = e.url;
  if (e.headers && Object.keys(e.headers).length) out.headers = e.headers;
  return out;
}

/** The entries of an environment's `mcp` as read: anything that is not a server with a name and a transport left out,
 * so a file of an earlier version (without `mcp`) loads unchanged. */
export function normalizeMcp(v: unknown): McpServerEntry[] {
  if (!Array.isArray(v)) return [];
  return v.flatMap((x: unknown) => {
    if (!x || typeof x !== 'object') return [];
    const o = x as Record<string, unknown>;
    if (typeof o.name !== 'string' || !['stdio', 'http', 'sse'].includes(String(o.type))) return [];
    try {
      return parseMcpJson(JSON.stringify({ mcpServers: { [o.name]: o } }));
    } catch {
      return [];
    }
  });
}

/** A command line as its words, with "double" or 'single' quotes keeping spaces (`python -m "my server"`). */
export function splitCommand(line: string): string[] {
  const out: string[] = [];
  for (const m of line.matchAll(/"([^"]*)"|'([^']*)'|(\S+)/g)) out.push(m[1] ?? m[2] ?? m[3]);
  return out;
}

// ---------- the page's helpers (inlined by their source) ----------

/** page: the fields of a form for a JSON Schema object (a tool's `inputSchema`, an elicitation's `requestedSchema`):
 * each property with its kind (`string`, `number`, `integer`, `boolean`, `enum`, `json` for objects and arrays), its
 * title, description, default, and whether it is required. */
export function schemaFields(schema: unknown): { name: string; kind: string; title: string; description: string; required: boolean; options: string[]; default: unknown; multi: boolean }[] {
  const s = (schema && typeof schema === 'object' ? schema : {}) as { properties?: Record<string, Record<string, unknown>>; required?: string[] };
  const required = new Set(Array.isArray(s.required) ? s.required : []);
  return Object.entries(s.properties ?? {}).map(([name, p0]) => {
    const p = p0 && typeof p0 === 'object' ? p0 : {};
    let type = Array.isArray(p.type) ? (p.type as string[]).find((x) => x !== 'null') : (p.type as string | undefined);
    const anyOf = (p.anyOf ?? p.oneOf) as Record<string, unknown>[] | undefined;
    if (!type && Array.isArray(anyOf)) type = anyOf.map((x) => x.type as string).find((x) => x && x !== 'null');
    const items = (p.items ?? {}) as Record<string, unknown>;
    const oneOf = (p.oneOf as { const?: unknown; title?: string }[] | undefined)?.filter((x) => 'const' in x);
    const enumOf = (v: unknown) => (Array.isArray(v) ? v.map(String) : undefined);
    const options = enumOf(p.enum) ?? (oneOf?.length ? oneOf.map((x) => String(x.const)) : undefined) ?? (type === 'array' ? enumOf(items.enum) ?? enumOf(((items.anyOf ?? items.oneOf) as { const?: unknown }[] | undefined)?.map((x) => x.const)) : undefined);
    const multi = type === 'array' && !!options;
    const kind = options ? 'enum' : type === 'string' || type === 'number' || type === 'integer' || type === 'boolean' ? type : 'json';
    return { name, kind, title: String(p.title ?? name), description: String(p.description ?? ''), required: required.has(name), options: options ?? [], default: p.default, multi };
  });
}

/** page: the arguments from the form's texts, each converted to its field's kind; an empty optional field is left out.
 * A problem (a number that is not one, JSON that does not parse, a required field empty) names its field. */
export function formArguments(fields: { name: string; kind: string; required: boolean; multi?: boolean }[], values: Record<string, unknown>): { args: Record<string, unknown>; problem?: string } {
  const args: Record<string, unknown> = {};
  for (const f of fields) {
    const v = values[f.name];
    if (f.kind === 'boolean') {
      if (v !== undefined && v !== '') args[f.name] = v === true || v === 'true';
      continue;
    }
    if (f.multi) {
      const list = Array.isArray(v) ? v : [];
      if (list.length || f.required) args[f.name] = list;
      continue;
    }
    const text = v === undefined || v === null ? '' : String(v);
    if (text === '') {
      if (f.required) return { args, problem: `${f.name}: required` };
      continue;
    }
    if (f.kind === 'number' || f.kind === 'integer') {
      const n = Number(text);
      if (!Number.isFinite(n) || (f.kind === 'integer' && !Number.isInteger(n))) return { args, problem: `${f.name}: not ${f.kind === 'integer' ? 'an integer' : 'a number'}` };
      args[f.name] = n;
    } else if (f.kind === 'json') {
      try {
        args[f.name] = JSON.parse(text);
      } catch (e) {
        return { args, problem: `${f.name}: ${(e as Error).message}` };
      }
    } else args[f.name] = text;
  }
  return { args };
}

/** page: the names of a URI template's variables (`greeting://{name}`, `{+path}`, `{?q,page}`), in order. */
export function templateVariables(template: string): string[] {
  const out: string[] = [];
  for (const m of template.matchAll(/\{([+#./;?&]?)([^}]+)\}/g)) for (const v of m[2].split(',')) out.push(v.replace(/\*$/, '').replace(/:\d+$/, '').trim());
  return [...new Set(out)];
}

/** page: a URI template filled with its values (simple and reserved expansion; `{?a,b}` as a query). */
export function fillTemplate(template: string, values: Record<string, string>): string {
  return template.replace(/\{([+#./;?&]?)([^}]+)\}/g, (_, op: string, list: string) => {
    const names = list.split(',').map((v) => v.replace(/\*$/, '').replace(/:\d+$/, '').trim());
    const enc = (v: string) => (op === '+' || op === '#' ? encodeURI(v) : encodeURIComponent(v));
    if (op === '?' || op === '&') {
      const pairs = names.filter((n) => values[n]).map((n) => `${n}=${enc(values[n])}`);
      return pairs.length ? (op === '?' ? '?' : '&') + pairs.join('&') : '';
    }
    const parts = names.map((n) => enc(values[n] ?? ''));
    return (op === '#' ? '#' : op === '/' ? '/' : op === '.' ? '.' : '') + parts.join(op === '/' ? '/' : op === '.' ? '.' : ',');
  });
}

/** page: what a JSON-RPC message is, for the history: a request (with its method), a notification, a result or an
 * error (with the id they answer). */
export function messageKind(m: Record<string, unknown>): { kind: 'request' | 'notification' | 'result' | 'error'; method: string; id?: string | number } {
  const id = m.id as string | number | undefined;
  if (typeof m.method === 'string') return { kind: id === undefined ? 'notification' : 'request', method: m.method, id };
  return { kind: m.error ? 'error' : 'result', method: '', id };
}
