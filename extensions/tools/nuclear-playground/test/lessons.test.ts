// The tutorial's exercises against the real interpreter: every solution passes every case, no starter does, and the
// lessons are whole in both languages. Also the judge with a fake interpreter (a slow case, a missing interpreter).
import assert from 'node:assert/strict';
import * as fs from 'node:fs';
import * as os from 'node:os';
import * as path from 'node:path';
import { test } from 'node:test';
import { judge, judgeCase, MARK, program } from '../src/judge';
import { EXERCISES, following, TOPICS } from '../src/lessons';
import { startWith } from '../src/run';

// the bundle runs from extensions/vscode/out/test: the tree's root is four folders up; of two builds, the last one
const nuc = ['release', 'debug']
  .map((p) => path.resolve(__dirname, '..', '..', '..', '..', 'target', p, process.platform === 'win32' ? 'nuc.exe' : 'nuc'))
  .filter((p) => fs.existsSync(p))
  .sort((a, b) => fs.statSync(b).mtimeMs - fs.statSync(a).mtimeMs)[0];
const skip = nuc ? false : 'no nuc built in this tree (cargo build -p nuclear-interpreter)';
const real = () => startWith(nuc!, ['-']);

test('every lesson is whole: an id of its topic, texts in both languages, a starter, a hint, a solution, cases', () => {
  const ids = new Set<string>();
  for (const t of TOPICS) {
    assert.ok(t.title.en && t.title.es, t.id);
    assert.ok(t.exercises.length > 0, t.id);
    for (const e of t.exercises) {
      assert.ok(e.id.startsWith(t.id + '/'), e.id);
      assert.ok(!ids.has(e.id), `${e.id} twice`);
      ids.add(e.id);
      for (const text of [e.title, e.hint, ...e.text]) assert.ok(text.en.trim() && text.es.trim(), e.id);
      assert.ok(e.text.length > 0 && e.cases.length > 0, e.id);
      assert.ok(e.starter.endsWith('\n') && e.solution.endsWith('\n') && e.starter !== e.solution, e.id);
      assert.ok(e.cases.some((c) => !c.hidden), `${e.id}: every case is hidden`);
      // a text names code the same way in both languages
      for (const text of e.text) assert.equal((text.en.match(/`/g) ?? []).length % 2, 0, `${e.id}: a backtick is not closed`);
    }
  }
  assert.equal(following(EXERCISES[0].id), EXERCISES[1]);
  assert.equal(following(EXERCISES[EXERCISES.length - 1].id), undefined);
});

test('the program of a case: the code, the case\'s lines, the mark, the call', () => {
  assert.equal(program('x = 1', { expect: '1' }), 'x = 1\n');
  assert.equal(program('f() int = 1\n', { before: 'y = 2', call: 'f() + y', expect: '3' }), `f() int = 1\ny = 2\nplaygroundAnswer = f() + y\nprint(${JSON.stringify(MARK)})\nprint(playgroundAnswer)\n`);
});

test('every solution passes every case of its exercise', { skip }, async () => {
  for (const e of EXERCISES) {
    const verdicts = await judge(e, e.solution, os.tmpdir(), real());
    assert.equal(verdicts.length, e.cases.length, e.id);
    for (const [i, v] of verdicts.entries()) assert.ok(v.passed, `${e.id} case ${i + 1}: expected ${JSON.stringify(e.cases[i].expect)}, got ${JSON.stringify(v.actual)} ${v.error}`);
  }
});

test('no starter passes its exercise: there is something to do in each', { skip }, async () => {
  for (const e of EXERCISES) {
    const verdicts = await judge(e, e.starter, os.tmpdir(), real());
    assert.ok(verdicts.some((v) => !v.passed), e.id);
  }
});

test('a verdict tells the answer from what the code prints, and says the error', { skip }, async () => {
  const noisy = await judgeCase('double(n: int) int\n  print("working")\n  n * 2\n', { call: 'double(4)', expect: '8' }, os.tmpdir(), real());
  assert.deepEqual([noisy.passed, noisy.actual, noisy.printed], [true, '8', 'working']);
  const wrong = await judgeCase('double(n: int) int = n\n', { call: 'double(4)', expect: '8' }, os.tmpdir(), real());
  assert.deepEqual([wrong.passed, wrong.expect, wrong.actual], [false, '8', '4']);
  const broken = await judgeCase('double(n: int) int\n  throw Error("no")\n', { call: 'double(4)', expect: '8' }, os.tmpdir(), real());
  assert.deepEqual([broken.passed, broken.actual, broken.error], [false, '', 'Uncaught error: no']);
  const syntax = await judgeCase('double(n: int int\n', { call: 'double(4)', expect: '8' }, os.tmpdir(), real());
  assert.ok(!syntax.passed && /<stdin>:1: N0/.test(syntax.error), syntax.error);
  const secret = await judgeCase('double(n: int) int = n\n', { call: 'double(4)', expect: '8', hidden: true }, os.tmpdir(), real());
  assert.deepEqual([secret.passed, secret.hidden, secret.call, secret.expect, secret.actual], [false, true, '', '', '']);
});

test('a case that never ends is stopped, and a machine without the interpreter ends the judging', async () => {
  const sleepy = startWith(process.execPath, ['-e', 'setInterval(() => {}, 1000)']);
  const slow = await judgeCase('x', { call: 'x', expect: '1' }, os.tmpdir(), sleepy, 0.3);
  assert.deepEqual([slow.passed, slow.slow], [false, true]);
  const none = await judge(EXERCISES[3], 'x', os.tmpdir(), startWith('nuc-that-is-not-installed', ['-']));
  assert.equal(none.length, 1);
  assert.ok(none[0].missing && !none[0].passed);
});
