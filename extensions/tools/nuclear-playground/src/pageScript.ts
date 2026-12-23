// @ts-nocheck
// The Nuclear Playground page's script (page.ts inlines it by its source): the tutorial's list of lessons, the code
// with its colours (a `<pre>` under a transparent `<textarea>`), the bar (test, run, stop, examples, console), the
// lesson's text, the tests' results and the output. It only posts messages: the host runs the interpreter and sends
// what it prints and each test's verdict. Every text is set as text, never as HTML; the only markup inserted is the
// static icons and the code's colours (escaped by `highlight`).
/* eslint-disable */

export function playPage(api, H, EXAMPLES, TOPICS, ICONS, LIMIT) {
  const { t, vscode } = api;
  const $ = (id) => document.getElementById(id);
  const el = (tag, cls, text) => {
    const n = document.createElement(tag);
    if (cls) n.className = cls;
    if (text !== undefined) n.textContent = text;
    return n;
  };
  const code = $('code');
  const colours = $('colours');
  const output = $('output');
  const status = $('status');
  const INDENT = '  ';
  const ALL = TOPICS.flatMap((topic) => topic.exercises.map((e) => ({ ...e, topic: topic.title })));
  const lesson = (id) => ALL.find((e) => e.id === id);
  /** `running`: '' | 'run' | 'test'. `at`: the open exercise, '' for free play. `progress`: id -> { code, solved }. */
  let S = { code: '', running: '', folder: '', at: '', progress: {} };
  let shown = null; // the exercise (or '') whose code the editor holds
  let saver = null;
  let tab = 'output';
  let verdicts = [];

  const paint = () => {
    // a last empty line needs a character to have its height
    colours.innerHTML = H.highlight(code.value) + '\n';
    colours.scrollTop = code.scrollTop;
    colours.scrollLeft = code.scrollLeft;
  };
  const save = () => {
    clearTimeout(saver);
    saver = null;
    if (shown === null) return;
    if (shown) (S.progress[shown] = S.progress[shown] || {}).code = code.value;
    else S.code = code.value;
    vscode.postMessage({ type: 'code', code: code.value, at: shown });
  };
  const changed = () => {
    paint();
    clearTimeout(saver);
    saver = setTimeout(save, 300);
  };
  /** Replaces the selection as a typed edit, so Ctrl+Z undoes it. */
  const insert = (text) => {
    if (!document.execCommand('insertText', false, text)) code.setRangeText(text, code.selectionStart, code.selectionEnd, 'end');
    changed();
  };
  /** Replaces all the code, as a typed edit. */
  const replace = (text) => {
    code.focus();
    code.select();
    insert(text);
    code.selectionStart = code.selectionEnd = 0;
    code.scrollTop = 0;
  };
  /** A text of a lesson: `code` between backticks, **strong** between stars; the rest as it is. */
  const rich = (into, text) => {
    for (const piece of text.split(/(`[^`]+`|\*\*[^*]+\*\*)/)) {
      if (piece.startsWith('`') && piece.length > 2) into.appendChild(el('code', '', piece.slice(1, -1)));
      else if (piece.startsWith('**') && piece.length > 4) into.appendChild(el('strong', '', piece.slice(2, -2)));
      else if (piece) into.appendChild(document.createTextNode(piece));
    }
    return into;
  };
  const icon = (name, cls) => {
    const span = el('span', 'ico' + (cls ? ' ' + cls : ''));
    span.innerHTML = ICONS[name];
    return span;
  };

  const say = (text, cls) => {
    status.textContent = text;
    status.className = 'status' + (cls ? ' ' + cls : '');
  };
  const show = (which) => {
    tab = which;
    for (const name of ['tests', 'output']) {
      $('tab-' + name).setAttribute('aria-selected', String(name === tab));
      $('panel-' + name).hidden = name !== tab;
    }
  };
  const clear = () => {
    output.textContent = '';
    $('empty').hidden = false;
    $('missing').hidden = true;
  };
  const print = (stream, text) => {
    $('empty').hidden = true;
    const stick = output.scrollHeight - output.scrollTop - output.clientHeight < 40;
    const last = output.lastChild;
    if (last && last.dataset.stream === stream) last.textContent += text;
    else {
      const span = el('span', stream === 'err' ? 'err' : '', text);
      span.dataset.stream = stream;
      output.appendChild(span);
    }
    if (stick) output.scrollTop = output.scrollHeight;
  };

  // --- the tests of an exercise
  const row = (label, text, cls) => {
    const r = el('div', 'row' + (cls ? ' ' + cls : ''));
    r.appendChild(el('span', 'label', label));
    r.appendChild(el('pre', text === '' ? 'none' : '', text === '' ? t('nothing') : text));
    return r;
  };
  const card = (v, index) => {
    const c = el('li', 'case ' + (v.passed ? 'good' : 'bad'));
    const head = el('div', 'head');
    head.appendChild(icon(v.passed ? 'ok' : 'bad'));
    head.appendChild(el('b', '', t(v.hidden ? 'hiddenN' : 'caseN', index + 1)));
    head.appendChild(el('span', 'verdict', t(v.passed ? 'passed' : 'failed')));
    head.appendChild(el('span', 'ms', v.ms + ' ms'));
    c.appendChild(head);
    if (v.slow) c.appendChild(el('div', 'why', t('slow', LIMIT)));
    if (v.hidden) {
      if (!v.passed && !v.slow) c.appendChild(el('div', 'why', t('hiddenNote')));
      return c;
    }
    if (v.call) c.appendChild(row(t('input'), (v.before ? v.before + '\n' : '') + v.call));
    if (v.passed && !v.printed) c.appendChild(row(t(v.call ? 'actual' : 'actualOutput'), v.actual));
    else {
      c.appendChild(row(t(v.call ? 'expected' : 'expectedOutput'), v.expect));
      if (!v.error || v.actual) c.appendChild(row(t(v.call ? 'actual' : 'actualOutput'), v.actual, v.passed ? '' : 'wrong'));
    }
    if (v.printed) c.appendChild(row(t('printed'), v.printed));
    if (v.error) c.appendChild(row(t('error'), v.error, 'wrong'));
    return c;
  };
  const drawTests = () => {
    const list = $('cases');
    list.textContent = '';
    verdicts.forEach((v, i) => list.appendChild(card(v, i)));
    const e = lesson(S.at);
    const total = e ? e.cases : 0;
    const good = verdicts.filter((v) => v.passed).length;
    const sum = $('summary');
    const ended = S.running !== 'test' && verdicts.length > 0;
    const missing = verdicts.some((v) => v.missing);
    $('missing').hidden = !missing && !$('missing').dataset.run;
    $('tests-empty').hidden = verdicts.length > 0 || S.running === 'test';
    sum.hidden = !ended || missing;
    $('next').hidden = true;
    if (!ended || missing) return;
    const all = good === total;
    sum.className = 'summary ' + (all ? 'good' : 'bad');
    sum.textContent = '';
    sum.appendChild(icon(all ? 'ok' : 'bad'));
    const stopped = verdicts.some((v) => v.stopped);
    sum.appendChild(el('span', '', stopped ? t('testsStopped') : all ? t('allPassed', total) : t('somePassed', good, total)));
    const after = ALL[ALL.indexOf(e) + 1];
    if (all && !after && ALL.every((x) => (S.progress[x.id] || {}).solved)) sum.appendChild(el('span', 'finished', t('finished')));
    $('next').hidden = !all || !after;
    say(sum.children[1].textContent, all ? 'good' : 'bad');
  };

  // --- the list of lessons and the open one
  const drawList = () => {
    const solved = ALL.filter((e) => (S.progress[e.id] || {}).solved).length;
    $('solved').textContent = t('solvedCount', solved, ALL.length);
    $('bar').style.width = (100 * solved) / ALL.length + '%';
    for (const b of document.querySelectorAll('#list button')) {
      const id = b.dataset.id;
      const done = !!(S.progress[id] || {}).solved;
      b.classList.toggle('solved', done);
      b.setAttribute('aria-current', String(id === S.at));
      const mark = b.querySelector('.mark');
      if (mark) mark.setAttribute('aria-label', done ? t('solvedMark') : '');
    }
  };
  const buildList = () => {
    const list = $('list');
    const item = (id, title, sub) => {
      const b = el('button', 'lesson');
      b.type = 'button';
      b.dataset.id = id;
      if (id) b.appendChild(icon('ok', 'mark'));
      b.appendChild(el('span', 'name', title));
      if (sub) b.title = sub;
      b.addEventListener('click', () => open(id));
      return b;
    };
    list.appendChild(item('', t('free'), t('freeHint'))).classList.add('free');
    for (const topic of TOPICS) {
      list.appendChild(el('h3', '', topic.title));
      for (const e of topic.exercises) list.appendChild(item(e.id, e.title));
    }
  };
  const open = (id) => {
    if (S.running || id === S.at) return;
    save();
    S.at = id;
    vscode.postMessage({ type: 'open', id });
    verdicts = [];
    load();
  };
  /** Puts the open exercise (or the free code) in the page. */
  const load = () => {
    const e = lesson(S.at);
    shown = e ? e.id : '';
    code.value = e ? ((S.progress[e.id] || {}).code ?? e.starter) : S.code;
    code.selectionStart = code.selectionEnd = 0;
    code.scrollTop = 0;
    paint();
    document.body.classList.toggle('in-lesson', !!e);
    $('lesson').hidden = !e;
    $('hint-text').hidden = true;
    $('hint').setAttribute('aria-expanded', 'false');
    if (e) {
      $('lesson-topic').textContent = e.topic + ' · ' + t('exerciseOf', ALL.indexOf(e) + 1, ALL.length);
      $('lesson-title').textContent = e.title;
      const body = $('lesson-text');
      body.textContent = '';
      for (const p of e.text) body.appendChild(rich(el('p'), p));
      $('hint-text').textContent = '';
      rich($('hint-text'), e.hint);
      $('lesson').scrollTop = 0;
    }
    clear();
    say('');
    show(e ? 'tests' : 'output');
    draw();
    code.focus();
  };
  const draw = () => {
    const e = lesson(S.at);
    $('test').hidden = !e || !!S.running;
    $('run').hidden = !!S.running;
    $('run').classList.toggle('primary', !e);
    $('stop').hidden = !S.running;
    $('examples').hidden = !!e;
    $('examples').disabled = !!S.running;
    $('tab-tests').hidden = !e;
    $('keys').textContent = t(e ? 'keysLesson' : 'keys');
    $('folder').textContent = S.folder ? t('folder', S.folder) : '';
    for (const b of document.querySelectorAll('#list button')) b.disabled = !!S.running;
    if (S.running) say(t(S.running === 'test' ? 'testing' : 'running'), 'busy');
    drawList();
    drawTests();
  };

  const run = () => {
    if (S.running) return;
    save();
    clear();
    delete $('missing').dataset.run;
    S.running = 'run';
    show('output');
    draw();
    vscode.postMessage({ type: 'run', code: code.value });
  };
  const test = () => {
    if (S.running || !lesson(S.at)) return;
    save();
    verdicts = [];
    delete $('missing').dataset.run;
    S.running = 'test';
    show('tests');
    draw();
    vscode.postMessage({ type: 'test', code: code.value, id: S.at });
  };

  code.addEventListener('input', changed);
  code.addEventListener('scroll', () => {
    colours.scrollTop = code.scrollTop;
    colours.scrollLeft = code.scrollLeft;
  });
  document.addEventListener('keydown', (e) => {
    if (e.key !== 'Enter' || !(e.ctrlKey || e.metaKey)) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.shiftKey || !lesson(S.at)) run();
    else test();
  }, true);
  code.addEventListener('keydown', (e) => {
    if (e.key === 'Tab' && !e.ctrlKey && !e.altKey && !e.metaKey) {
      // Tab indents; Escape then Tab leaves the editor (the keyboard never gets trapped)
      if (code.dataset.leave) return void delete code.dataset.leave;
      e.preventDefault();
      if (e.shiftKey) {
        const start = code.value.lastIndexOf('\n', code.selectionStart - 1) + 1;
        if (code.value.startsWith(INDENT, start)) {
          const at = code.selectionStart;
          code.setRangeText('', start, start + INDENT.length, 'preserve');
          code.selectionStart = code.selectionEnd = Math.max(start, at - INDENT.length);
          changed();
        }
      } else insert(INDENT);
    } else if (e.key === 'Escape') code.dataset.leave = '1';
    else if (e.key === 'Enter' && !e.shiftKey && !e.altKey && !e.ctrlKey && !e.metaKey) {
      // a new line keeps the indentation of the one it comes from
      e.preventDefault();
      const start = code.value.lastIndexOf('\n', code.selectionStart - 1) + 1;
      insert('\n' + /^[ ]*/.exec(code.value.slice(start, code.selectionStart))[0]);
    }
  });
  $('run').addEventListener('click', run);
  $('test').addEventListener('click', test);
  $('stop').addEventListener('click', () => vscode.postMessage({ type: 'stop' }));
  $('clear').addEventListener('click', () => (clear(), say('')));
  $('console').addEventListener('click', () => vscode.postMessage({ type: 'console' }));
  $('tab-tests').addEventListener('click', () => show('tests'));
  $('tab-output').addEventListener('click', () => show('output'));
  $('toggle').addEventListener('click', () => {
    const hide = !document.body.classList.toggle('no-list');
    $('toggle').setAttribute('aria-expanded', String(hide));
  });
  $('hint').addEventListener('click', () => {
    const hidden = !$('hint-text').hidden;
    $('hint-text').hidden = hidden;
    $('hint').setAttribute('aria-expanded', String(!hidden));
  });
  $('solution').addEventListener('click', () => lesson(S.at) && !S.running && replace(lesson(S.at).solution));
  $('reset').addEventListener('click', () => lesson(S.at) && !S.running && replace(lesson(S.at).starter));
  $('next').addEventListener('click', () => {
    const after = ALL[ALL.findIndex((e) => e.id === S.at) + 1];
    if (after) open(after.id);
  });
  $('examples').addEventListener('change', (e) => {
    const text = EXAMPLES[e.target.value];
    e.target.value = '';
    if (text !== undefined) replace(text);
  });

  buildList();
  if (window.innerWidth < 900) document.body.classList.add('no-list');
  window.addEventListener('message', (e) => {
    const m = e.data;
    if (m.type === 'state') {
      const first = shown === null;
      S = m.state;
      if (!lesson(S.at)) S.at = '';
      verdicts = m.verdicts || verdicts;
      if (first) load();
      else draw();
      if (!S.running && status.classList.contains('busy')) say('');
    } else if (m.type === 'out') print(m.stream, m.text);
    else if (m.type === 'verdict') {
      verdicts[m.index] = m.verdict;
      drawTests();
    } else if (m.type === 'judged') {
      S.running = '';
      verdicts = m.verdicts;
      if (m.solved) (S.progress[m.id] = S.progress[m.id] || {}).solved = true;
      say('');
      draw();
    } else if (m.type === 'done') {
      S.running = '';
      draw();
      const d = m.done;
      $('missing').hidden = !d.missing;
      if (d.missing) ($('missing').dataset.run = '1'), ($('empty').hidden = true), say('');
      else if (d.truncated) say(t('truncated'), 'bad');
      else if (d.stopped) say(t('stopped', d.ms), 'bad');
      else if (d.code === 0) say(t('ended', d.ms), 'good');
      else say(t('endedCode', d.code, d.ms), 'bad');
    }
  });
  vscode.postMessage({ type: 'ready' });
}
