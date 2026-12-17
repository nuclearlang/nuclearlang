// HTTP Connections' MCP side without VS Code: a real session (the official client) with a server written here as raw
// JSON-RPC (test/fake-mcp-server.mjs), over stdio and over Streamable HTTP: the handshake, pages of a list, a tool with
// structured content, a log, the server's requests back (sampling, elicitation, roots), resources, a template's
// completions, a prompt, ping, the history of every message; the servers file and the page's form helpers; the tree
// (an `mcp` of a backend's contract, the servers of the environment) and the page's script.
import * as assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import * as fs from 'node:fs';
import * as os from 'node:os';
import * as path from 'node:path';
import { test } from 'node:test';
import * as vscode from 'vscode';
import { HttpModel, TreeNode } from '../src/httpConnections';
import { mcpPageHtml, mcpTab } from '../src/mcpPanel';
import { compactEnvironments, normalizeEnvironments } from '../src/request';
import {
  fillTemplate,
  formArguments,
  McpEvents,
  McpSession,
  messageKind,
  normalizeMcp,
  parseMcpJson,
  schemaFields,
  splitCommand,
  templateVariables,
  toMcpJson,
} from '../src/mcp';

// the bundle runs from extensions/vscode/out/test
const SERVER = path.resolve(__dirname, '../../../tools/nuclear-http-connections/test/fake-mcp-server.mjs');

function recorder(): McpEvents & { log: ['in' | 'out', Record<string, unknown>][]; stderrText: string } {
  const r = {
    log: [] as ['in' | 'out', Record<string, unknown>][],
    stderrText: '',
    traffic: (dir: 'in' | 'out', m: unknown) => void r.log.push([dir, m as Record<string, unknown>]),
    sampling: async (p: Record<string, unknown>) => ({ role: 'assistant', model: 'by hand', content: { type: 'text', text: `hi (${(p.messages as unknown[]).length})` } }),
    elicitation: async () => ({ action: 'accept', content: { name: 'Ada' } }),
    stderr: (t: string) => void (r.stderrText += t),
    closed: () => undefined,
  };
  return r;
}

test('a stdio session: handshake, pages, tools, the server asking back, resources, prompts, ping, history', async () => {
  const events = recorder();
  const s = new McpSession(events, { timeout: 5000, resetTimeoutOnProgress: true, maxTotalTimeout: 0, connectTimeout: 5000, roots: [{ uri: 'file:///a' }, { uri: 'file:///b', name: 'b' }] });
  const info = await s.connect({ name: 'fake', type: 'stdio', command: process.execPath, args: [SERVER] });
  try {
    assert.equal(info.name, 'fake');
    assert.equal(info.version, '1.2.3');
    assert.equal(info.instructions, 'A fake server.');
    assert.ok(info.protocolVersion);
    assert.ok('tools' in info.capabilities);
    // without a cursor every page is walked (MCP Inspector's default); with one, that page alone
    const all = await s.list('tools');
    assert.deepEqual(all.items.map((t) => (t as { name: string }).name), ['add', 'ask', 'fail']);
    const second = await s.list('tools', 'page2');
    assert.deepEqual(second.items.map((t) => (t as { name: string }).name), ['fail']);
    const sum = (await s.callTool('add', { a: 2, b: 3 })) as { structuredContent: { sum: number } };
    assert.equal(sum.structuredContent.sum, 5);
    const failed = (await s.callTool('fail', {})) as { isError: boolean };
    assert.equal(failed.isError, true);
    const asked = (await s.callTool('ask', {})) as { content: { text: string }[] };
    assert.equal(asked.content[0].text, 'hi (1) · accept:Ada · 2 roots');
    const read = (await s.readResource('fake://readme')) as { contents: { text: string }[] };
    assert.equal(read.contents[0].text, 'Read me.');
    assert.equal((await s.list('resourceTemplates')).items.length, 1);
    assert.deepEqual(await s.complete({ type: 'ref/resource', uri: 'fake://greeting/{name}' }, 'name', 'A', {}), ['Ada', 'Alan']);
    await s.subscribe('fake://readme', true);
    const prompt = (await s.getPrompt('explain', { topic: 'MCP' })) as { messages: { content: { text: string } }[] };
    assert.equal(prompt.messages[0].content.text, 'Explain MCP.');
    assert.ok((await s.ping()) >= 0);
    await s.setLogLevel('debug');
    const replay = (await s.request('tools/call', { name: 'add', arguments: { a: 1, b: 1 } })) as { structuredContent: { sum: number } };
    assert.equal(replay.structuredContent.sum, 2);
    await s.setRoots([{ uri: 'file:///c' }]);
    // the history holds both directions: the handshake, the log the server sent, its request back and our answer
    const methods = events.log.map(([d, m]) => `${d} ${messageKind(m).kind} ${messageKind(m).method}`);
    assert.ok(methods.includes('out request initialize'), methods.join('\n'));
    assert.ok(methods.includes('in notification notifications/message'));
    assert.ok(methods.includes('in request sampling/createMessage'));
    assert.ok(methods.includes('out result '));
    assert.ok(methods.includes('out notification notifications/roots/list_changed'));
    assert.match(events.stderrText, /fake server ready/);
  } finally {
    await s.close();
  }
  await assert.rejects(s.ping(), /not connected/);
});

test('a Streamable HTTP session sends the headers and calls a tool', async () => {
  const child = spawn(process.execPath, [SERVER, '--http']);
  const port = await new Promise<string>((resolve) => child.stdout.once('data', (d: Buffer) => resolve(d.toString().trim())));
  const events = recorder();
  const s = new McpSession(events);
  try {
    const info = await s.connect({ name: 'fake', type: 'http', url: `http://127.0.0.1:${port}/mcp`, headers: { 'X-Test': 'yes' } });
    assert.equal(info.name, 'fake');
    const sum = (await s.callTool('add', { a: 20, b: 22 })) as { structuredContent: { sum: number } };
    assert.equal(sum.structuredContent.sum, 42);
  } finally {
    await s.close();
    child.kill();
  }
});

test('a server that is not there fails the connection with a message', async () => {
  const s = new McpSession(recorder(), { timeout: 2000, resetTimeoutOnProgress: true, maxTotalTimeout: 0, connectTimeout: 2000, roots: [] });
  await assert.rejects(s.connect({ name: 'none', type: 'http', url: 'http://127.0.0.1:9/mcp' }));
  await assert.rejects(s.connect({ name: 'none', type: 'stdio', command: '' }), /needs its command/);
});

test('mcp.json: the formats of MCP Inspector, Claude, Cursor and VS Code, and back', () => {
  const read = parseMcpJson(
    JSON.stringify({
      mcpServers: {
        local: { command: 'python', args: ['-m', 'synapsis.mcp'], env: { A: '1' } },
        remote: { url: 'https://example.com/mcp', headers: { Authorization: 'Bearer x' } },
        old: { url: 'https://example.com/sse' },
        typed: { type: 'streamable-http', url: 'https://example.com/x' },
      },
    }),
  );
  assert.deepEqual(read, [
    { name: 'local', type: 'stdio', command: 'python', args: ['-m', 'synapsis.mcp'], env: { A: '1' } },
    { name: 'remote', type: 'http', url: 'https://example.com/mcp', headers: { Authorization: 'Bearer x' } },
    { name: 'old', type: 'sse', url: 'https://example.com/sse' },
    { name: 'typed', type: 'http', url: 'https://example.com/x' },
  ]);
  assert.deepEqual(parseMcpJson(JSON.stringify({ servers: { v: { type: 'stdio', command: 'x' } } })), [{ name: 'v', type: 'stdio', command: 'x' }]);
  assert.deepEqual(parseMcpJson(toMcpJson(read)), read);
  assert.deepEqual(normalizeMcp(undefined), []);
  assert.deepEqual(normalizeMcp([{ name: 'a', type: 'http', url: 'http://x' }, { type: 'http' }, 'x']), [{ name: 'a', type: 'http', url: 'http://x' }]);
  assert.deepEqual(splitCommand('python -m "my server" \'a b\''), ['python', '-m', 'my server', 'a b']);
});

test('the form of a schema: kinds, enums, required fields and the arguments it gives', () => {
  const fields = schemaFields({
    type: 'object',
    properties: {
      name: { type: 'string', description: 'who' },
      age: { type: 'integer' },
      ratio: { type: ['number', 'null'] },
      ok: { type: 'boolean', default: true },
      color: { type: 'string', enum: ['red', 'green'] },
      tags: { type: 'array', items: { type: 'string', enum: ['a', 'b'] } },
      opts: { type: 'object' },
      size: { type: 'string', oneOf: [{ const: 's', title: 'Small' }, { const: 'l', title: 'Large' }] },
    },
    required: ['name', 'age'],
  });
  assert.deepEqual(fields.map((f) => [f.name, f.kind, f.required, f.multi]), [
    ['name', 'string', true, false],
    ['age', 'integer', true, false],
    ['ratio', 'number', false, false],
    ['ok', 'boolean', false, false],
    ['color', 'enum', false, false],
    ['tags', 'enum', false, true],
    ['opts', 'json', false, false],
    ['size', 'enum', false, false],
  ]);
  assert.deepEqual(fields[7].options, ['s', 'l']);
  assert.deepEqual(formArguments(fields, { name: 'Ada', age: '36', ok: false, tags: ['a'], opts: '{"x":1}', ratio: '' }).args, { name: 'Ada', age: 36, ok: false, tags: ['a'], opts: { x: 1 } });
  assert.equal(formArguments(fields, { name: 'Ada', age: '3.5' }).problem, 'age: not an integer');
  assert.equal(formArguments(fields, { age: '3' }).problem, 'name: required');
  assert.match(formArguments(fields, { name: 'a', age: '1', opts: '{' }).problem ?? '', /^opts: /);
  // the page runs them from their source
  const inPage = new Function(`return (${schemaFields.toString()})`)() as typeof schemaFields;
  assert.deepEqual(inPage({ properties: { a: { type: 'string' } } })[0].kind, 'string');
});

test('URI templates and JSON-RPC kinds', () => {
  assert.deepEqual(templateVariables('notes://{noteId}/{+path}{?q,page}'), ['noteId', 'path', 'q', 'page']);
  assert.equal(fillTemplate('greeting://{name}', { name: 'Ada Lovelace' }), 'greeting://Ada%20Lovelace');
  assert.equal(fillTemplate('files://{+path}{?q}', { path: 'a/b', q: 'x' }), 'files://a/b?q=x');
  assert.deepEqual(messageKind({ jsonrpc: '2.0', id: 1, method: 'ping' }), { kind: 'request', method: 'ping', id: 1 });
  assert.deepEqual(messageKind({ jsonrpc: '2.0', method: 'notifications/message' }), { kind: 'notification', method: 'notifications/message', id: undefined });
  assert.deepEqual(messageKind({ jsonrpc: '2.0', id: 1, error: { code: 1 } }), { kind: 'error', method: '', id: 1 });
});

test('the page: its script parses, in English and in Spanish', () => {
  for (const language of ['en', 'es']) {
    (vscode.env as { language: string }).language = language;
    const script = /<script nonce="[^"]+">([\s\S]*)<\/script>/.exec(mcpPageHtml())![1];
    assert.doesNotThrow(() => new Function(script), language);
  }
  (vscode.env as { language: string }).language = 'en';
});

const find = (nodes: TreeNode[], pred: (n: TreeNode) => boolean): TreeNode[] => nodes.flatMap((n) => [...(pred(n) ? [n] : []), ...find(n.children ?? [], pred)]);

function modelAt(contract: Record<string, unknown>, httpJson?: unknown): { model: HttpModel; root: string } {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'nuc-mcp-'));
  fs.mkdirSync(path.join(root, 'api', '.nuclear'), { recursive: true });
  fs.writeFileSync(path.join(root, 'api', '.nuclear', 'project.json'), JSON.stringify({ name: 'mcp_tools', platform: 'backend', dialect: 'fastapi' }));
  fs.writeFileSync(path.join(root, 'api', '.nuclear', 'contract.json'), JSON.stringify({ app: 'mcp_tools', version: '0.1.0', platform: 'backend', dialect: 'fastapi', models: {}, controllers: {}, repositories: {}, ...contract }));
  if (httpJson) {
    fs.mkdirSync(path.join(root, '.nuclear'), { recursive: true });
    fs.writeFileSync(path.join(root, '.nuclear', 'http.json'), JSON.stringify(httpJson));
  }
  (vscode.workspace as { workspaceFolders: unknown }).workspaceFolders = [{ uri: { fsPath: root } }];
  const model = new HttpModel({ appendLine() {}, show() {} } as never, path.join(root, 'storage'));
  model.refresh();
  return { model, root };
}

test('the tree: the mcp of a backend under its component, opened over HTTP at the backend\'s url', () => {
  // the shape the compiler writes (examples-fastapi/mcp_tools)
  const { model } = modelAt({ mcp: { CalculatorServer: { name: 'calculator-server', component: 'calculator', path: '/mcp/calculator-server', description: 'A calculator.' } } });
  const rows = find(model.tree(), (n) => n.endpoint?.kind === 'mcp');
  assert.equal(rows.length, 1);
  assert.equal(rows[0].label, 'MCP /mcp/calculator-server');
  assert.equal(rows[0].badge?.label, 'MCP');
  const component = find(model.tree(), (n) => n.label === 'calculator' && !!n.children)[0];
  assert.ok(component.children!.some((n) => n.id === rows[0].id));
  const tab = mcpTab(rows[0].endpoint!, { mcp_tools: 'http://localhost:8000/' });
  assert.deepEqual(tab.entry, { name: 'CalculatorServer', type: 'http', url: 'http://localhost:8000/mcp/calculator-server' });
  assert.equal(mcpTab(rows[0].endpoint!, {}).entry.url, '{{baseUrl}}/mcp/calculator-server');
  // a contract of an earlier version has no mcp: nothing, and no error
  assert.equal(find(modelAt({}).model.tree(), (n) => n.endpoint?.kind === 'mcp').length, 0);
});

test('the tree: the MCP servers of the environment; http.json of an earlier version loads and is written without mcp', () => {
  const entry = { name: 'everything', type: 'stdio', command: 'npx', args: ['-y', '@modelcontextprotocol/server-everything'] };
  const { model } = modelAt({}, { active: 'local', environments: { local: { vars: {}, mcp: [entry, { name: 'broken' }] } } });
  const node = model.tree().find((n) => n.id === 'mcp')!;
  assert.equal(node.button?.action.type, 'addMcp');
  assert.equal(node.children!.length, 1);
  const e = node.children![0].endpoint!;
  assert.equal(e.kind, 'mcpServer');
  assert.deepEqual(mcpTab(e, {}).entry, entry);
  const old = { active: 'local', environments: { local: { vars: { baseUrl: 'x' }, headers: {}, baseUrls: {}, openapi: [], sockets: [] } } };
  const read = normalizeEnvironments(old)!;
  assert.deepEqual(read.environments.local.mcp, []);
  assert.deepEqual(compactEnvironments(read), old);
  // saved from the page: one per name, a new one replaces it
  model.saveMcpServer({ name: 'everything', type: 'http', url: 'http://localhost:3001/mcp' });
  model.saveMcpServer({ name: 'other', type: 'sse', url: 'http://localhost:3002/sse' });
  assert.deepEqual(model.environments().environments.local.mcp.map((m) => [m.name, m.type]), [['everything', 'http'], ['other', 'sse']]);
});
