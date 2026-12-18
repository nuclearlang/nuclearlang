// The toolchains' cards of the welcome and of Settings (TC_JS in src/toolchainHost.ts), run as the page runs them:
// a toolchain is needed only for the platforms chosen, none at all before a choice, and the steps are this system's.
import assert from 'node:assert/strict';
import test from 'node:test';
import { TC_JS, TC_TEXTS } from '../src/toolchainHost';

const en = (TC_TEXTS as unknown as { en: Record<string, string> }).en;
function cards(tc: Record<string, unknown>, onboarding = true): string {
  const t = (key: string, ...args: string[]) => (en[key] ?? key).replace(/\{(\d)\}/g, (_m, i) => args[Number(i)] ?? '');
  const esc = (s: string) => String(s);
  const document = { addEventListener: () => undefined };
  // eslint-disable-next-line @typescript-eslint/no-implied-eval
  const run = new Function('t', 'esc', 'document', 'vscode', `${TC_JS}; return toolchainCards;`);
  return run(t, esc, document, {})(tc, onboarding, {});
}
const base = { paths: {}, onPath: {}, statuses: [{ id: 'python', where: 'included', path: '/i/python3' }, { id: 'node', where: 'included', path: '/i/node' }, { id: 'flutter', where: 'missing', tag: '3.47.8' }] };

test('backend and web only: Flutter is never asked, and nothing is needed', () => {
  const html = cards({ ...base, platforms: ['backend', 'web'], workspace: [], os: 'darwin' });
  assert.ok(!html.includes('Flutter'));
  assert.ok(!html.includes('class="warn">!'));
});

test('no platform chosen yet: every toolchain is optional, Flutter included', () => {
  const html = cards({ ...base, platforms: [], workspace: [], os: 'darwin' });
  assert.ok(html.includes(en['tc.choose']));
  assert.ok(html.includes('only for Mobile (Flutter)') && !html.includes('needed for'));
});

test("mobile on a Mac without Flutter: needed, the Mac's steps, NuclearLang's install marked as not tried there", () => {
  const html = cards({ ...base, platforms: ['mobile'], workspace: [], os: 'darwin' });
  assert.ok(html.includes('needed for Mobile (Flutter)'));
  assert.ok(html.includes('Flutter 3.47.8, the version it supports') && !html.includes('brew'));
  assert.ok(html.includes('Not tried yet on a clean Mac'));
});

test("NuclearLang's own Flutter is the main action on every system", () => {
  for (const os of ['win32', 'darwin', 'linux']) assert.match(cards({ ...base, platforms: ['mobile'], workspace: [], os }), /data-tc="tcInstall" data-tc-id="flutter" class="primary"/);
});

test('a Flutter of a version NuclearLang does not support is said, with the one it installs', () => {
  const html = cards({ ...base, statuses: [{ id: 'flutter', where: 'path', path: '/f', version: '3.50.3', supported: false, tag: '3.47.8' }], platforms: ['mobile'], workspace: [], os: 'linux' });
  assert.ok(html.includes('Found, but NuclearLang supports 3.47.8 · 3.50.3') && html.includes('data-tc="tcInstall"'));
});

test('Python and Node.js come with NuclearLang: a missing one is repaired, never installed from somewhere else', () => {
  const html = cards({ ...base, statuses: [{ id: 'node', where: 'missing' }], platforms: ['web'], workspace: [], os: 'linux' });
  assert.ok(html.includes('nuclear update --reinstall'));
  assert.ok(!html.includes('data-tc="tcInstall"') && !html.includes('nodejs.org'));
});
