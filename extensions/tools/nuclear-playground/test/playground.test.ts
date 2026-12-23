// Nuclear Playground's engine (run.ts) with node in the interpreter's place, the examples run by the real `nuc`
// when this tree has built one, and the code's colours (highlight.ts).
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as os from 'node:os';
import * as path from 'node:path';
import { test } from 'node:test';
import { highlight } from '../src/highlight';
import { PLAY } from '../src/l10n';
import { EXAMPLES, startWith, Stream } from '../src/run';

/** A fake interpreter: node runs the "program" of its standard input as JavaScript. */
const fake = (limit?: number) => startWith(process.execPath, ['-e', 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>eval(s))'], limit);

async function run(start: ReturnType<typeof startWith>, code: string, after?: (stop: () => void) => void) {
  const printed: [Stream, string][] = [];
  const r = start(code, os.tmpdir(), (stream, text) => printed.push([stream, text]));
  after?.(r.stop);
  const done = await r.done;
  const of = (s: Stream) => printed.filter(([stream]) => stream === s).map(([, text]) => text).join('');
  return { done, out: of('out'), err: of('err') };
}

test('a run gives what the program prints, each stream apart, and its exit code', async () => {
  const ok = await run(fake(), 'console.log("hi"); console.error("careful")');
  assert.equal(ok.out, 'hi\n');
  assert.equal(ok.err, 'careful\n');
  assert.deepEqual({ ...ok.done, ms: 0 }, { code: 0, ms: 0, stopped: false, truncated: false, missing: false });
  const failed = await run(fake(), 'process.exit(3)');
  assert.equal(failed.done.code, 3);
});

test('a run is stopped by the user', async () => {
  const r = await run(fake(), 'setInterval(() => {}, 1000)', (stop) => setTimeout(stop, 200));
  assert.equal(r.done.stopped, true);
  assert.notEqual(r.done.code, 0);
});

test('a program that prints for ever is stopped at the limit', async () => {
  const r = await run(fake(500), 'setInterval(() => console.log("x".repeat(99)), 1)');
  assert.equal(r.done.truncated, true);
  assert.equal(r.out.length, 500);
});

test('a machine without the interpreter is told apart from a failed run', async () => {
  const r = await run(startWith('nuc-that-is-not-installed', ['-']), 'print(1)');
  assert.equal(r.done.missing, true);
  assert.equal(r.err, '');
});

test('every example has its name in both languages', () => {
  for (const id of Object.keys(EXAMPLES)) {
    assert.ok(PLAY.en[`example.${id}` as keyof typeof PLAY.en], id);
    assert.ok(PLAY.es[`example.${id}` as keyof typeof PLAY.es], id);
    assert.ok(PLAY.en[`note.${id}` as keyof typeof PLAY.en], id);
    assert.ok(PLAY.es[`note.${id}` as keyof typeof PLAY.es], id);
  }
});

// the bundle runs from extensions/vscode/out/test: the tree's root is four folders up; of two builds, the last one
const nuc = ['release', 'debug']
  .map((p) => path.resolve(__dirname, '..', '..', '..', '..', 'target', p, process.platform === 'win32' ? 'nuc.exe' : 'nuc'))
  .filter((p) => fs.existsSync(p))
  .sort((a, b) => fs.statSync(b).mtimeMs - fs.statSync(a).mtimeMs)[0];

test('every example runs in the interpreter', { skip: nuc ? false : 'no nuc built in this tree (cargo build -p nuclear-interpreter)' }, () => {
  const out = (id: keyof typeof EXAMPLES) => execFileSync(nuc!, ['-'], { input: EXAMPLES[id], encoding: 'utf8' });
  assert.equal(out('hello'), 'Hello, Nuclear!\n42\n');
  assert.match(out('lists'), /^even: \[4, 2, 6\]\n[\s\S]*Eva is 44\n$/);
  assert.equal(out('classes'), 'Ana: 150.5\n');
  assert.equal(out('results'), '10 / 5 = 2.0\nrefused: cannot divide 10 by zero\n10 / 2 = 5.0\n');
  assert.match(out('async'), /^a \(300 ms\)\nb \(200 ms\)\nc \(100 ms\)\nall three in 3\d\dms\n$/);
});

test('the colours: comments, texts, numbers, keywords, types and calls; the code is escaped', () => {
  assert.equal(highlight('// a <b>\nx = 1'), '<span class="h-c">// a &lt;b&gt;</span>\nx = <span class="h-n">1</span>');
  assert.equal(
    highlight('if ok and Point(1).sum() > "a<b"'),
    '<span class="h-k">if</span> ok <span class="h-k">and</span> <span class="h-t">Point</span>(<span class="h-n">1</span>).<span class="h-f">sum</span>() &gt; <span class="h-s">"a&lt;b"</span>',
  );
  // a keyword inside a text or a comment is not one, and a text that is not closed still colours
  assert.equal(highlight('"for" // if'), '<span class="h-s">"for"</span> <span class="h-c">// if</span>');
  assert.equal(highlight('name = "open'), 'name = <span class="h-s">"open</span>');
  assert.equal(highlight('null'), '<span class="h-v">null</span>');
});
