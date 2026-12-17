// The MCP inspector as a user drives it: the real panel (mcpPanel.ts, its host and its page) with the webview bridged
// to a jsdom window (`vscode` is test/vscode-webview-stub.ts), against the raw JSON-RPC server over stdio
// (test/fake-mcp-server.mjs): connect, list and run a tool from its form, answer the server's sampling and elicitation
// on the page, read a template, get a prompt, ping, replay from the history, see the notifications, export mcp.json.
import * as assert from 'node:assert/strict';
import * as fs from 'node:fs';
import * as os from 'node:os';
import * as path from 'node:path';
import { test } from 'node:test';
import { JSDOM } from 'jsdom';
import { bridge, clip } from './vscode-webview-stub';
import { HttpModel } from '../src/httpConnections';
import { McpPanel } from '../src/mcpPanel';

const SERVER = path.resolve(__dirname, '../../../tools/nuclear-http-connections/test/fake-mcp-server.mjs');
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

test('the MCP inspector, end to end on its page', async () => {
  const queued: unknown[] = [];
  bridge.toPage = (m) => queued.push(m);
  const model = new HttpModel({ appendLine() {}, show() {} } as never, fs.mkdtempSync(path.join(os.tmpdir(), 'nuc-mcp-page-')));
  McpPanel.open({ extensionUri: {} } as never, model, { project: 'MCP servers', kind: 'mcpServer', owner: 'fake', component: 'MCP servers', verb: 'mcp', path: 'node', params: [], returns: '', mcp: { name: 'fake', type: 'stdio', command: process.execPath, args: [SERVER] } });
  const html = bridge.html!.replace(/<meta http-equiv="Content-Security-Policy"[^>]*>/, '');
  const w = new JSDOM(html, { runScripts: 'outside-only', pretendToBeVisual: true }).window as unknown as Window & typeof globalThis & { eval(s: string): void; acquireVsCodeApi(): unknown };
  const errors: string[] = [];
  w.addEventListener('error', (e) => errors.push((e as ErrorEvent).message));
  w.acquireVsCodeApi = () => ({ postMessage: (m: unknown) => setTimeout(() => bridge.fromPage!(JSON.parse(JSON.stringify(m)))) });
  Object.defineProperty(w.navigator, 'clipboard', { value: { writeText() {} } });
  w.eval(/<script nonce="[^"]+">([\s\S]*)<\/script>/.exec(html)![1]);
  bridge.toPage = (m) => w.dispatchEvent(new w.MessageEvent('message', { data: JSON.parse(JSON.stringify(m)) }));
  for (const m of queued) bridge.toPage(m);

  const $ = (id: string) => w.document.getElementById(id)!;
  const click = (e: Element | undefined) => e!.dispatchEvent(new w.MouseEvent('click', { bubbles: true }));
  const button = (box: string, text: string) => [...$(box).querySelectorAll('button')].find((b) => b.textContent === text);
  const section = (s: string) => click([...$('sections').querySelectorAll('span')].find((x) => (x as HTMLElement).dataset.s === s));
  const set = (box: string, name: string, value: string) => ((($(box).querySelector(`[data-name="${name}"]`) as HTMLInputElement).value = value));
  const until = async (f: () => boolean, what: string) => {
    for (let i = 0; i < 200 && !f(); i++) await sleep(25);
    assert.ok(f(), `${what}${$('error').textContent ? ' · ' + $('error').textContent : ''}`);
  };

  try {
    await until(() => $('form').style.display !== 'none', 'the server opens as a tab');
    assert.match($('target').getAttribute('value') ?? ($('target') as HTMLInputElement).value, /fake-mcp-server\.mjs/);
    click($('connect'));
    await until(() => $('stateText').textContent === 'connected', 'connected');
    assert.match($('info').textContent!, /server fake 1\.2\.3 · protocol \S+ · capabilities: .*tools/);
    await until(() => $('items-tools').querySelectorAll('.item').length === 3, 'its tools listed on connect');

    // a tool from its form, with its structured content
    click($('items-tools').querySelectorAll('.item')[0]);
    set('detail-tools', 'a', '2');
    set('detail-tools', 'b', '40');
    click(button('detail-tools', 'Run tool'));
    await until(() => /structured content/.test($('detail-tools').textContent!), 'the tool answers');
    assert.match($('detail-tools').querySelector('.box')!.textContent!, /^42structured content\{\s*"sum": 42\s*\}$/);

    // a tool that asks the client back: its sampling and its elicitation are answered on the page
    click($('items-tools').querySelectorAll('.item')[1]);
    click(button('detail-tools', 'Run tool'));
    await until(() => !!$('list-sampling').querySelector('textarea'), 'the sampling request is shown');
    ($('list-sampling').querySelector('textarea') as HTMLTextAreaElement).value = 'hello from the page';
    click(button('list-sampling', 'Approve'));
    await until(() => !!$('list-elicitations').querySelector('[data-name="name"]'), 'the elicitation is shown as a form');
    set('list-elicitations', 'name', 'Grace');
    click(button('list-elicitations', 'Accept'));
    section('tools');
    await until(() => / roots$/.test($('detail-tools').querySelector('.box')?.textContent?.trim() ?? ''), 'the answer drawn after coming back');
    assert.equal($('detail-tools').querySelector('.box')!.textContent!.trim(), 'hello from the page · accept:Grace · 0 roots');

    // a template filled and read; a prompt
    section('resources');
    await until(() => $('items-resources').querySelectorAll('.item').length === 2, 'a resource and a template');
    click($('items-resources').querySelectorAll('.item')[1]);
    set('detail-resources', 'name', 'Ada');
    click(button('detail-resources', 'Read'));
    await until(() => /Hello, Ada!/.test($('detail-resources').textContent!), 'the template read');
    section('prompts');
    await until(() => $('items-prompts').querySelectorAll('.item').length === 1, 'the prompt');
    click($('items-prompts').querySelectorAll('.item')[0]);
    set('detail-prompts', 'topic', 'MCP');
    click(button('detail-prompts', 'Get prompt'));
    await until(() => /Explain MCP\./.test($('detail-prompts').textContent!), 'the prompt got');

    // ping; the history replays a request; the server's notifications
    section('ping');
    click($('ping'));
    await until(() => /answered in \d+ ms/.test($('pings').textContent!), 'ping');
    section('history');
    assert.ok(Number($('count').textContent) > 20, $('count').textContent!);
    const getPrompt = [...$('log').querySelectorAll('.m')].filter((r) => /^request prompts\/get/.test(r.querySelector('.body')!.textContent!)).pop()!;
    click([...getPrompt.querySelectorAll('button')].find((b) => b.textContent === 'Replay'));
    assert.equal(($('rMethod') as HTMLInputElement).value, 'prompts/get');
    click($('rSend'));
    await until(() => /Explain MCP\./.test($('rOut').textContent!), 'the replay answered');
    section('notifications');
    assert.match($('notes').textContent!, /notifications\/message/);

    click($('export'));
    await until(() => clip.text !== '', 'mcp.json copied');
    assert.deepEqual(JSON.parse(clip.text), { mcpServers: { fake: { type: 'stdio', command: process.execPath, args: [SERVER] } } });
    click($('connect'));
    await until(() => $('stateText').textContent === 'disconnected', 'disconnected');
    assert.deepEqual(errors, []);
  } finally {
    bridge.fromPage!({ type: 'closeTab', tab: 'fake' });
    w.close();
  }
});
