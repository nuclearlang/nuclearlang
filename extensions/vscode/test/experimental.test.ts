// Nuclear Builder and the chat are experimental (src/experimental.ts): hidden until `nuclear.experimental` is on.
// Off (the default): no tool, section, step, key nor command of theirs; on: everything, as before the setting.
import assert from 'node:assert/strict';
import * as fs from 'node:fs';
import * as path from 'node:path';
import test from 'node:test';
import * as stub from '../../tools/nuclear-builder/test/vscode-stub';
import { experimental, EXPERIMENTAL, HIDDEN, shown, whenExperimental } from '../src/experimental';
import { html as settingsHtml } from '../src/settingsPanel';
import { SETTINGS } from '../src/settingsL10n';
import { html as setupHtml } from '../src/setupPanel';

const web = { cspSource: 'vscode-resource:' } as never;
const set = (on: boolean | undefined) => (on === undefined ? delete stub.store.globalValue[EXPERIMENTAL] : (stub.store.globalValue[EXPERIMENTAL] = on));
const read = (f: string) => JSON.parse(fs.readFileSync(path.resolve(__dirname, '..', '..', f), 'utf8'));
/** A `const NAME = …;` line of a page's script, run as the page runs it. */
const line = (page: string, name: string) => page.slice(page.indexOf(`const ${name} = `), page.indexOf('\n', page.indexOf(`const ${name} = `)));

test('off by default: the experimental tools, sections and steps are not shown; on: all of them', () => {
  set(undefined);
  assert.equal(experimental(), false);
  const tools = ['builder', 'teams', 'reports', 'atlas', 'http-connections', 'devices', 'settings'];
  assert.deepEqual(shown(tools, HIDDEN.tools), ['http-connections', 'devices', 'settings']);
  set(true);
  assert.deepEqual(shown(tools, HIDDEN.tools), tools);
  set(undefined);
});

test('a command of an experimental feature says where it is turned on, and runs once it is', async () => {
  const ran: unknown[] = [];
  const open = whenExperimental((root?: string) => ran.push(root));
  set(false);
  stub.asked.length = 0;
  await open('/app');
  assert.deepEqual(ran, []);
  assert.match(stub.asked[0].message, /Experimental/);
  set(true);
  await open('/app');
  assert.deepEqual(ran, ['/app']);
  set(undefined);
});

test('Settings and integrations: the button in the header, and the Builder, spending and chat sections only when on', () => {
  const page = settingsHtml(web);
  assert.match(page, /id="experimental" class="exp" aria-pressed="/);
  for (const lang of ['en', 'es'] as const) assert.ok(SETTINGS[lang].experimental === 'Experimental' && SETTINGS[lang].experimentalHint.length > 40, lang);
  const sections = (on: boolean) => new Function('S', `${line(page, 'SECTIONS')}\n${line(page, 'HIDDEN')}\n${line(page, 'sections')}\nreturn sections();`)({ experimental: on }) as string[];
  assert.deepEqual(sections(false), ['language', 'toolchains', 'ai', 'http', 'devices']);
  assert.deepEqual(sections(true), ['language', 'toolchains', 'ai', 'builder', 'spending', 'chat', 'http', 'devices']);
  // the click sends the setting as any other of the page, so the host checks it against what the extension contributes
  assert.ok(page.includes(`{ type: 'setSetting', key: '${EXPERIMENTAL}', value: !S.experimental }`));
});

test("the welcome's steps: the providers, the team and the spending only when on", () => {
  const pages = (on: boolean) => {
    set(on);
    const page = setupHtml(web);
    return new Function(`${line(page, 'EXP')}\n${line(page, 'PAGES')}\nreturn PAGES;`)() as string[];
  };
  assert.deepEqual(pages(false), ['machine', 'requirements', 'install', 'toolchains', 'tools', 'summary']);
  assert.deepEqual(pages(true), ['machine', 'requirements', 'install', 'toolchains', 'providers', 'team', 'spending', 'tools', 'summary']);
  set(undefined);
});

test('the manifest: the setting is off, and the keys and commands of the experimental tools need it', () => {
  const pkg = read('package.json') as { contributes: { configuration: { properties: Record<string, { default?: unknown }> }[]; keybindings: { command: string; args?: string; when?: string }[]; menus: { commandPalette: { command: string; when?: string }[] } } };
  const props = Object.assign({}, ...pkg.contributes.configuration.map((c) => c.properties)) as Record<string, { default?: unknown; description?: string }>;
  assert.equal(props[EXPERIMENTAL].default, false);
  const when = `config.${EXPERIMENTAL}`;
  for (const id of HIDDEN.tools) {
    const keys = pkg.contributes.keybindings.filter((k) => k.command === 'nuclear.workspace.tool' && k.args === id);
    assert.ok(keys.length === 1 && keys[0].when === when, id);
  }
  for (const command of ['nuclear.builder.teams', 'nuclear.builder.reports', 'nuclear.chat.open', 'nuclear.chat.gifKey'])
    assert.equal(pkg.contributes.menus.commandPalette.find((c) => c.command === command)?.when, when, command);
  for (const f of ['package.nls.json', 'package.nls.es.json']) {
    const texts = read(f) as Record<string, string>;
    assert.match(texts['nuclear.experimental.desc'], /^Experimental: /, f);
    for (const k of ['config.builder', 'config.spending', 'config.chat']) assert.match(texts[k], /\(experimental\)$/, `${f} ${k}`);
  }
});
