// The Nuclear workspaces of the editor (spec 022, src/workspaces.ts): the CLI's JSON, the recent list, the projects
// opened by hand of 0.63 to 0.83 (kept per VS Code folder) joining the editor's global list, the empty panel's reason,
// the dialects offered for a platform.
import assert from 'node:assert/strict';
import * as fs from 'node:fs';
import * as path from 'node:path';
import test from 'node:test';
import { afterReload, alive, appFolder, dialectsOf, editorWorkspaceOf, emptyState, markerOf, ownPage, parseCli, parseDialects, remember, savedHere, shownProjects } from '../src/workspaces';

const FIXTURES = path.resolve(__dirname, '..', '..', 'test', 'fixtures', 'compat');
const fixture = (f: string) => JSON.parse(fs.readFileSync(path.join(FIXTURES, f), 'utf8')) as Record<string, string[]>;
const SHOW = '{"apps":[{"dialect":"fastapi","exists":true,"folder":"demo_api","name":"demo_api","platform":"backend"},{"dialect":null,"exists":false,"folder":"web","name":"web","platform":"web"}],"description":"","name":"demo","root":"/w/demo"}';

test("the CLI's answer: the workspace, null outside one, a refusal thrown with its message", () => {
  const w = parseCli(SHOW, 0)!;
  assert.equal(w.name, 'demo');
  assert.deepEqual(w.apps.map((a) => [a.folder, a.platform, a.dialect, a.exists]), [['demo_api', 'backend', 'fastapi', true], ['web', 'web', null, false]]);
  // `add` prints `nuclear new`'s lines first: the last JSON line is the answer
  assert.equal(parseCli(`✓ backend project demo_api created. Next:\n  cd demo_api && nuclear build\n${SHOW}\n`, 0)!.apps.length, 2);
  assert.equal(parseCli('null\n', 0), null);
  assert.throws(() => parseCli('{"error":"\'flutter\' is a dialect of the mobile platform, not of \'web\'"}', 1), /dialect of the mobile platform/);
  // an older nuclear without `workspace` prints its usage: an error, never a workspace
  assert.throws(() => parseCli('usage:\n  nuclear help [<topic>]', 2));
});

test('the recent workspaces: the last opened first, each once, at most ten, only those still there', () => {
  let list = remember(undefined, { root: '/a', name: 'a' }, 1);
  list = remember(list, { root: '/b', name: 'b' }, 2);
  list = remember(list, { root: '/a', name: 'a2' }, 3);
  assert.deepEqual(list, [{ root: '/a', name: 'a2', openedAt: 3 }, { root: '/b', name: 'b', openedAt: 2 }]);
  for (let i = 0; i < 20; i++) list = remember(list, { root: `/x${i}`, name: `x${i}` }, 10 + i);
  assert.equal(list.length, 10);
  assert.equal(list[0].root, '/x19');
  assert.deepEqual(alive([{ root: '/a', name: 'a', openedAt: 1 }, { root: '/gone', name: 'g', openedAt: 1 }], (f) => f === markerOf('/a')).map((r) => r.root), ['/a']);
});

test("a window shows only the projects it opened by hand, those still on the disk (never another window's)", () => {
  const here = fixture('workspace-state-0.83.json')['nuclear.workspace.projects'];
  assert.deepEqual(savedHere([...here, here[0], '/gone/app'], (d) => d !== '/gone/app'), here);
  assert.deepEqual(savedHere(undefined, () => true), []);
});

test('the empty panel: no folder open, or a folder that is not a workspace; nothing when there is something', () => {
  const recent = [{ root: '/a', name: 'a', openedAt: 1 }];
  assert.deepEqual(emptyState(undefined, 0, [], recent), { reason: 'noFolder', recent });
  assert.deepEqual(emptyState(undefined, 0, ['/home/me/other'], []), { reason: 'notWorkspace', recent: [] });
  assert.equal(emptyState(parseCli(SHOW, 0)!, 0, [], recent), null);
  // the open workspace deleted from the disk: said, with the other recent workspaces
  const w = parseCli(SHOW, 0)!;
  assert.deepEqual(emptyState(w, 0, [], [...recent, { root: w.root, name: w.name, openedAt: 2 }], true), { reason: 'gone', recent });
  assert.equal(emptyState(undefined, 2, ['/f'], recent), null);
});

test("the dialects offered for a platform: the installed ones, the platform's default first", () => {
  const installed = parseDialects('dart         dart                         Dart 3\nfastapi      fastapi → python             Synapsis for Python\nnestjs       nestjs → nodejs → typescript Synapsis for NestJS\nreact        react → typescript           Synapsis for React\nflutter      flutter → dart               Flutter');
  assert.deepEqual(dialectsOf('backend', installed), ['fastapi', 'nestjs']);
  assert.deepEqual(dialectsOf('web', installed), ['react']);
  assert.deepEqual(dialectsOf('mobile', undefined), ['flutter']);
  assert.equal(appFolder(' citofony-api '), 'citofony_api');
});

test('an open workspace shows its apps only: never VS Code folders scanned nor projects opened by hand elsewhere', () => {
  const w = parseCli(SHOW, 0)!;
  const app = [{ root: '/ws/api' }], scan = [{ root: '/other/langgraph' }], byHand = [{ root: '/nuc/rick_and_morty' }, { root: '/other/langgraph' }];
  assert.deepEqual(shownProjects(true, w, () => app, () => scan, () => byHand), app);
  // not known yet (the CLI still answering): nothing, not the scan of a parent folder
  assert.deepEqual(shownProjects(false, undefined, () => app, () => scan, () => byHand), []);
  // no workspace: the folders' projects, then the ones opened by hand, each once
  assert.deepEqual(shownProjects(true, undefined, () => app, () => scan, () => byHand), [{ root: '/other/langgraph' }, { root: '/nuc/rick_and_morty' }]);
});

test('a failed reading after the marker changed keeps the workspace while its marker is there', () => {
  const w = parseCli(SHOW, 0)!;
  assert.equal(afterReload(w, null, true), w);
  assert.equal(afterReload(w, null, false), undefined);
  const fresh = { ...w, name: 'renamed' };
  assert.equal(afterReload(w, fresh, true), fresh);
});

test("the VS Code workspace of a window: a Nuclear workspace's, a built mobile project's, else none", () => {
  const dir = fs.mkdtempSync(path.join(require('node:os').tmpdir(), 'nuclear-editor-ws-'));
  const write = (f: string, text: string) => (fs.mkdirSync(path.dirname(path.join(dir, f)), { recursive: true }), fs.writeFileSync(path.join(dir, f), text));
  // a Nuclear workspace: its file in .workspace/
  write('shop/.workspace/workspace.nuc', 'workspace(name = "shop")\n');
  assert.equal(editorWorkspaceOf(path.join(dir, 'shop')), undefined);
  write('shop/.workspace/shop.code-workspace', '{"folders":[{"path":".."}]}');
  assert.equal(editorWorkspaceOf(path.join(dir, 'shop')), path.join(dir, 'shop/.workspace/shop.code-workspace'));
  // a mobile project: its build's file, once the app has its pubspec.yaml
  const mobile = '{"folders":[{"name":"phone (.nuc)","path":".."},{"name":"phone (app)","path":"app"}],"launch":{"configurations":[{"type":"dart"}]}}';
  write('phone/config.nuc', '');
  write('phone/build/phone.code-workspace', mobile);
  assert.equal(editorWorkspaceOf(path.join(dir, 'phone')), undefined);
  write('phone/build/app/pubspec.yaml', 'name: phone\n');
  assert.equal(editorWorkspaceOf(path.join(dir, 'phone')), path.join(dir, 'phone/build/phone.code-workspace'));
  // a backend's launch is not the Dart extension's: nothing to reopen
  write('api/config.nuc', '');
  write('api/build/app/pubspec.yaml', '');
  write('api/build/api.code-workspace', mobile.replace('"dart"', '"debugpy"'));
  assert.equal(editorWorkspaceOf(path.join(dir, 'api')), undefined);
  assert.equal(editorWorkspaceOf(path.join(dir, 'nothing')), undefined);
  fs.rmSync(dir, { recursive: true, force: true });
});

// The Flutter extension (Dart-Code) looks for Flutter projects as its code does, read in 3.140, 3.144, 3.146 and 3.148:
// from each folder of the window, `dart.projectSearchDepth` (5) levels down, never into `bin`, `cache` or a folder
// that is a folder of the window itself (no project twice). From 3.148 it also skips each folder named `build`
// without a `pubspec.yaml` (and hidden folders), where a Synapsis app is generated (`<project>/build/app`).
function dartCodeFinds(roots: string[], skipsBuild: boolean, depth = 5): string[] {
  const rootSet = new Set(roots);
  let level = [...roots];
  const all = [...roots];
  for (let i = 1; i < depth; i++) {
    const next: string[] = [];
    for (const dir of level) {
      const entries = fs.existsSync(dir) ? fs.readdirSync(dir, { withFileTypes: true }).filter((e) => e.isDirectory()) : [];
      for (const e of entries) {
        const child = path.join(dir, e.name);
        if (e.name === 'bin' || e.name === 'cache' || rootSet.has(child)) continue;
        if (skipsBuild && (e.name.startsWith('.') || (e.name === 'build' && !fs.existsSync(path.join(child, 'pubspec.yaml'))))) continue;
        next.push(child);
      }
    }
    all.push(...next);
    level = next;
  }
  return all.filter((f) => fs.existsSync(path.join(f, 'pubspec.yaml')));
}

test('the Flutter extension sees a workspace\'s mobile app exactly once, in its versions before and after 3.148', () => {
  const dir = fs.mkdtempSync(path.join(require('node:os').tmpdir(), 'nuclear-dart-code-'));
  const shop = path.join(dir, 'shop');
  const app = path.join(shop, 'phone', 'build', 'app');
  for (const d of [path.join(shop, '.workspace'), path.join(app, 'lib'), path.join(app, 'build', 'web')]) fs.mkdirSync(d, { recursive: true });
  fs.writeFileSync(markerOf(shop), 'workspace(name = "shop")\napp(folder = "phone", platform = "mobile")\n');
  fs.writeFileSync(path.join(shop, 'phone', 'config.nuc'), '');
  fs.writeFileSync(path.join(app, 'pubspec.yaml'), 'name: phone\n');
  // what `nuclear workspace` and a mobile build write (tools/cli: vscode::write_workspace)
  const file = path.join(shop, '.workspace', 'shop.code-workspace');
  fs.writeFileSync(file, JSON.stringify({ folders: [{ name: 'shop', path: '..' }, { name: 'phone (app)', path: '../phone/build/app' }] }));
  // the window on the bare folder: 3.146 found the app inside build/, 3.148 does not (the bug of 2026-12-02)
  assert.deepEqual(dartCodeFinds([shop], false), [app]);
  assert.deepEqual(dartCodeFinds([shop], true), []);
  // the window on the workspace's file (what the extension opens): both versions see it, once
  assert.equal(editorWorkspaceOf(shop), file);
  const folders = (JSON.parse(fs.readFileSync(file, 'utf8')) as { folders: { path: string }[] }).folders.map((f) => path.resolve(path.dirname(file), f.path));
  assert.deepEqual(dartCodeFinds(folders, false), [app]);
  assert.deepEqual(dartCodeFinds(folders, true), [app]);
  fs.rmSync(dir, { recursive: true, force: true });
});

test("a tab switch closes this extension's pages, never another extension's", () => {
  for (const own of ['mainThreadWebview-nuclear.builder', 'mainThreadWebview-nuclear.httpComponent', 'mainThreadWebview-nuclearRuntimeError', 'nuclear.monitor']) assert.ok(ownPage(own), own);
  for (const other of ['mainThreadWebview-claudeVSCodePanel', 'mainThreadWebview-markdown.preview', 'mainThreadWebview-other.nuclear', 'mainThreadWebview-nuclearlike']) assert.ok(!ownPage(other), other);
});
