// The diagram's reader, levels and layout against the compiler's own text of real apps (fixtures: `nuclear check` of
// the examples tasks_api and todos_app_lessons; test/fixtures/README.md).
import * as assert from 'node:assert/strict';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { test } from 'node:test';
import { around, drawn, home, layout, levelsOf, locate, opensOf, parse, sample, sceneOf, screensOf, shownGroups, up } from '../src/model';
import { pdf } from '../src/pdf';
import { TEXTS } from '../src/texts';

const read = (name: string) => parse(fs.readFileSync(path.join(__dirname, '../../../tools/nuclear-diagrams/test/fixtures', name + '.nucd'), 'utf8'))!;
const api = read('tasks_api'), app = read('todos_app');

test('the text is read whole: names, values in quotes, methods, routes, links by member', () => {
  assert.equal(api.app, 'tasks_api');
  const c = api.pieces.get('TasksController')!;
  assert.deepEqual([c.kind, c.group, c.file], ['controller', 'tasks', 'components/tasks/api/tasks_controller.nuc']);
  assert.equal(c.methods.find((m) => m.name === 'all')!.sign, '(done?: boolean) Result<Error, Task[]>');
  assert.equal(c.methods.find((m) => m.name === 'one')!.route, 'GET /tasks/{id}');
  assert.ok(api.links.some((l) => l.from === 'CreateTask' && l.to === 'TaskEvents' && l.kind === 'publishes' && l.text === 'tasks.created'));
  assert.ok(api.links.some((l) => l.from === 'TasksAppComponent' && l.fromMember === 'list' && l.to === 'ListTasks' && l.toMember === 'exec'));
});

test('a text of a newer compiler still draws; one that is no diagram is null', () => {
  const d = parse('diagram 9\napp x platform=backend\nshine a b=c\ncomponent one\n  node A kind=usecase file=a.nuc line=1 end=2 new=1 "say \\"hi\\""\n    glow z\nlink A -> Gone calls\n')!;
  assert.equal(d.pieces.get('A')!.text, 'say "hi"');
  assert.equal(d.links.length, 0);
  assert.equal(parse('nothing'), null);
  assert.equal(parse(''), null);
});

test('only the levels a project needs', () => {
  assert.deepEqual(levelsOf(api), ['context', 'app']);
  assert.deepEqual(levelsOf(app), ['screens', 'context', 'app']);
  const one = parse('diagram 1\napp x platform=backend\ncomponent a\n  node A kind=usecase file=a.nuc line=1 end=2\nfolder config\n  node C kind=appConfig file=c.nuc line=1 end=2\n')!;
  assert.deepEqual(levelsOf(one), []);
  assert.deepEqual(home(one), { level: 'group', group: 'a' });
  assert.equal(up(one, { level: 'group', group: 'a' }), null);
  assert.deepEqual(up(api, { level: 'group', group: 'tasks' }), { level: 'app', group: 'tasks' });
  assert.deepEqual(up(api, { level: 'app' }), { level: 'context' });
});

test('a file is located: its screen, the piece of a line, a test nowhere', () => {
  assert.deepEqual(locate(api, 'components/tasks/domain/usecases/create_task.nuc'), { level: 'group', group: 'tasks', piece: 'CreateTask' });
  assert.equal(locate(api, 'components/tasks/domain/models/task_models.nuc', 22)!.piece, 'Removed');
  assert.deepEqual(locate(app, 'components/todos/presentation/todos/todos_screen.nuc'), { level: 'screens', piece: 'TodosScreen' });
  assert.equal(locate(api, 'test/tasks_test.nuc'), null);
});

test('each level joins its links, and a model shows only when asked or chosen', () => {
  const context = sceneOf(api, { level: 'context' });
  assert.deepEqual(context.boxes.map((b) => b.id).sort(), ['Http', 'Ollama', 'SQLite', 'WebSocketServer', 'app:', 'client']);
  const top = sceneOf(api, { level: 'app' });
  assert.ok(top.wires.some((w) => w.from === 'group:assistant' && w.to === 'group:tasks'));
  assert.ok(!top.boxes.some((b) => b.id === 'group:config'));
  const inside = sceneOf(api, { level: 'group', group: 'tasks' });
  assert.ok(!inside.boxes.some((b) => b.id === 'NewTask'));
  assert.ok(inside.boxes.some((b) => b.id === 'TaskTools' && b.as === 'near'));
  assert.ok(sceneOf(api, { level: 'group', group: 'tasks' }, true).boxes.some((b) => b.id === 'NewTask'));
  assert.ok(sceneOf(api, { level: 'group', group: 'tasks', piece: 'NewTask' }).boxes.some((b) => b.id === 'NewTask'));
  for (const s of [context, top, inside]) for (const w of s.wires) assert.ok([w.from, w.to].every((id) => s.boxes.some((b) => b.id === id)), JSON.stringify(w));
  assert.deepEqual([...around(api, 'CreateTask').in.keys()], ['TasksAppComponent']);
});

test('a screen draws its richest state, and a view knows the screen it opens', () => {
  const todos = screensOf(app).find((s) => s.id === 'TodosScreen')!;
  const all = (picked?: Record<string, string>) => {
    const flat: ReturnType<typeof drawn> = [];
    const walk = (l: ReturnType<typeof drawn>) => l.forEach((n) => (flat.push(n), walk(n.children)));
    walk(drawn(app, todos, picked));
    return flat;
  };
  const states = all().find((n) => n.states.length)!;
  assert.deepEqual([states.states, states.state], [['loading', 'full', 'error'], 'full']);
  assert.ok(all({ [states.at]: 'loading' }).some((n) => n.view.name === 'CircularProgressIndicator'));
  assert.deepEqual(all().flatMap((n) => opensOf(app, n.view)), ['TodoDetailScreen', 'NewTodoScreen']);
});

test('a text of the code is seen with an example, by the type of its field', () => {
  const screen = (id: string) => screensOf(app).find((s) => s.id === id)!;
  const todos = screen('TodosScreen');
  assert.deepEqual([0, 1].map((row) => sample(app, todos, '{items[index].title}', row)), ['Todo 1', 'Todo 2']);
  assert.equal(sample(app, todos, '{e.message}'), 'Something went wrong');
  assert.equal(sample(app, screen('TodoDetailScreen'), 'Todo {id}: {todo.title}, {todo.completed}'), 'Todo 1: Todo 1, Yes');
  assert.equal(sample(app, todos, '{auth.name}, {i}, {items.length}'), 'Ana Torres, Item 1, 3');
  // nothing of the code is left to be read
  for (const s of screensOf(app)) {
    const walk = (all: ReturnType<typeof drawn>): void => all.forEach((n) => (assert.ok(!/[{}]/.test(sample(app, s, n.view.text)), n.view.text), walk(n.children)));
    walk(drawn(app, s));
  }
});

test('a view says how it looks, and a screen the piece that frames it', () => {
  const d = parse('diagram 1\napp x platform=mobile\ncomponent a\n  node Home kind=stateless file=a.nuc line=1 end=9 route=/ shell=Main tab=1\n    method build line=2 end=9 sign=()\n      view Text look="color:#A3F400;padding:16 40" "Hi"\n')!;
  const home = d.pieces.get('Home')!;
  assert.deepEqual([home.shell, home.tab, home.methods[0].views[0].look], ['Main', 1, { color: '#A3F400', padding: '16 40' }]);
});

test('a PDF says where each of its objects is', () => {
  const file = pdf([{ width: 4, height: 3, jpeg: Uint8Array.of(255, 216, 255) }, { width: 4, height: 3, jpeg: Uint8Array.of(255) }]);
  const text = Buffer.from(file).toString('latin1'), table = Number(/startxref\n(\d+)/.exec(text)![1]);
  assert.ok(text.startsWith('%PDF-1.4') && text.startsWith('xref', table));
  const at = [...text.slice(table).matchAll(/^(\d{10}) 00000 n $/gm)].map((m) => Number(m[1]));
  assert.equal(at.length, 8);
  at.forEach((o, i) => assert.ok(text.startsWith(`${i + 1} 0 obj`, o)));
});

test('the layout goes left to right, with no two boxes one over another, a cycle included', () => {
  const s = sceneOf(api, { level: 'group', group: 'tasks' }, true);
  const ids = s.boxes.map((b) => b.id), size = () => ({ w: 230, h: 100 });
  const at = layout(ids, s.wires, size);
  assert.equal(at.size, ids.length);
  for (const a of ids) for (const b of ids) if (a < b) {
    const p = at.get(a)!, q = at.get(b)!;
    assert.ok(Math.abs(p.x - q.x) >= 230 || Math.abs(p.y - q.y) >= 100, `${a} over ${b}`);
  }
  assert.ok(at.get('TasksController')!.x < at.get('TasksAppComponent')!.x && at.get('TasksAppComponent')!.x < at.get('CreateTask')!.x && at.get('CreateTask')!.x < at.get('TaskRepository')!.x);
  assert.equal(layout(['a', 'b'], [{ from: 'a', to: 'b' }, { from: 'b', to: 'a' }], size).size, 2);
});

test('both languages say every text', () => assert.deepEqual(Object.keys(TEXTS.es), Object.keys(TEXTS.en)));

test('a project just made, only its settings, has nothing to draw', () => {
  const d = parse('diagram 1\napp backend platform=backend\n\nfolder config\n  node ProjectConfig kind=appConfig file=config/project_config.nuc line=3 end=6\n\nsystem SQLite kind=database\n\nlink ProjectConfig -> SQLite configures\n')!;
  assert.deepEqual([d.pieces.size, shownGroups(d).length], [1, 0]);
});
