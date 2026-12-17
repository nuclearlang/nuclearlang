// A small MCP server written as raw JSON-RPC (no SDK), so the inspector is tested against a server that is not ours:
// over stdio (the default) or over Streamable HTTP (`--http`, it prints the port). Two pages of tools, a resource, a
// template with completions, a prompt, logging, and a tool that asks the client back (sampling, elicitation, roots).
import * as http from 'node:http';
import * as readline from 'node:readline';

const TOOLS = [
  { name: 'add', description: 'Adds two numbers.', inputSchema: { type: 'object', properties: { a: { type: 'integer' }, b: { type: 'integer' } }, required: ['a', 'b'] }, outputSchema: { type: 'object', properties: { sum: { type: 'integer' } }, required: ['sum'] } },
  { name: 'ask', description: 'Asks the client: its model, its user and its roots.', inputSchema: { type: 'object', properties: {} } },
];
const MORE = [{ name: 'fail', description: 'Fails.', inputSchema: { type: 'object', properties: {} } }];

const pending = new Map();
let nextId = 1000;
let send = () => {};

function ask(method, params) {
  const id = nextId++;
  send({ jsonrpc: '2.0', id, method, params });
  return new Promise((resolve) => pending.set(id, resolve));
}

async function handle(m) {
  if (m.id !== undefined && !m.method) {
    pending.get(m.id)?.(m.result ?? m.error);
    pending.delete(m.id);
    return undefined;
  }
  const p = m.params ?? {};
  switch (m.method) {
    case 'initialize':
      return { protocolVersion: p.protocolVersion, capabilities: { tools: {}, resources: { subscribe: true }, prompts: {}, logging: {}, completions: {} }, serverInfo: { name: 'fake', version: '1.2.3' }, instructions: 'A fake server.' };
    case 'ping':
      return {};
    case 'tools/list':
      return p.cursor === 'page2' ? { tools: MORE } : { tools: TOOLS, nextCursor: 'page2' };
    case 'tools/call':
      if (p.name === 'add') {
        const sum = p.arguments.a + p.arguments.b;
        send({ jsonrpc: '2.0', method: 'notifications/message', params: { level: 'info', data: `adding ${p.arguments.a} and ${p.arguments.b}` } });
        return { content: [{ type: 'text', text: String(sum) }], structuredContent: { sum } };
      }
      if (p.name === 'ask') {
        const sampled = await ask('sampling/createMessage', { messages: [{ role: 'user', content: { type: 'text', text: 'Say hi' } }], maxTokens: 10 });
        const elicited = await ask('elicitation/create', { message: 'Your name?', requestedSchema: { type: 'object', properties: { name: { type: 'string' } }, required: ['name'] } });
        const roots = await ask('roots/list', {});
        return { content: [{ type: 'text', text: `${sampled.content.text} · ${elicited.action}:${elicited.content?.name} · ${roots.roots.length} roots` }] };
      }
      return { content: [{ type: 'text', text: 'it failed' }], isError: true };
    case 'resources/list':
      return { resources: [{ uri: 'fake://readme', name: 'readme', mimeType: 'text/plain' }] };
    case 'resources/templates/list':
      return { resourceTemplates: [{ uriTemplate: 'fake://greeting/{name}', name: 'greeting' }] };
    case 'resources/read':
      return { contents: [{ uri: p.uri, mimeType: 'text/plain', text: p.uri === 'fake://readme' ? 'Read me.' : `Hello, ${p.uri.split('/').pop()}!` }] };
    case 'resources/subscribe':
    case 'resources/unsubscribe':
    case 'logging/setLevel':
      return {};
    case 'prompts/list':
      return { prompts: [{ name: 'explain', arguments: [{ name: 'topic', required: true }] }] };
    case 'prompts/get':
      return { messages: [{ role: 'user', content: { type: 'text', text: `Explain ${p.arguments.topic}.` } }] };
    case 'completion/complete':
      return { completion: { values: ['Ada', 'Alan'].filter((v) => v.startsWith(p.argument.value)), hasMore: false } };
    default:
      if (m.id === undefined) return undefined;
      throw Object.assign(new Error(`no method ${m.method}`), { code: -32601 });
  }
}

async function answer(m) {
  try {
    const result = await handle(m);
    return m.id !== undefined && m.method ? { jsonrpc: '2.0', id: m.id, result } : undefined;
  } catch (e) {
    return { jsonrpc: '2.0', id: m.id, error: { code: e.code ?? -32603, message: e.message } };
  }
}

if (process.argv.includes('--http')) {
  // Streamable HTTP with plain JSON answers: a request gets its result as the POST's body
  const server = http.createServer((req, res) => {
    if (req.method !== 'POST') return void res.writeHead(405).end();
    let body = '';
    req.on('data', (c) => (body += c));
    req.on('end', async () => {
      const out = await answer(JSON.parse(body));
      if (!out) return void res.writeHead(202).end();
      res.writeHead(200, { 'content-type': 'application/json', 'mcp-session-id': 's1', 'x-seen-header': String(req.headers['x-test'] ?? '') });
      res.end(JSON.stringify(out));
    });
  });
  server.listen(0, '127.0.0.1', () => console.log(server.address().port));
} else {
  send = (m) => process.stdout.write(JSON.stringify(m) + '\n');
  process.stderr.write('fake server ready\n');
  readline.createInterface({ input: process.stdin }).on('line', async (line) => {
    const out = await answer(JSON.parse(line));
    if (out) send(out);
  });
}
