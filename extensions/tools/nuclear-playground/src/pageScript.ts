// @ts-nocheck
// The Nuclear Playground page's script (page.ts inlines it by its source): the code with its colours (a `<pre>` under
// a transparent `<textarea>`), the bar (examples, run, stop, clear, console) and the output. It only posts messages:
// the host runs the interpreter and sends what it prints. The output and every message are set as text, never as
// HTML; the only markup inserted is the static icons and the code's colours (escaped by `highlight`).
/* eslint-disable */

export function playPage(api, H, EXAMPLES) {
  const { t, vscode } = api;
  const $ = (id) => document.getElementById(id);
  const code = $('code');
  const colours = $('colours');
  const output = $('output');
  const status = $('status');
  const INDENT = '  ';
  let S = { code: '', running: false, folder: '' };
  let first = true;
  let saver = null;

  const paint = () => {
    // a last empty line needs a character to have its height
    colours.innerHTML = H.highlight(code.value) + '\n';
    colours.scrollTop = code.scrollTop;
    colours.scrollLeft = code.scrollLeft;
  };
  const changed = () => {
    paint();
    clearTimeout(saver);
    saver = setTimeout(() => vscode.postMessage({ type: 'code', code: code.value }), 300);
  };
  /** Replaces the selection as a typed edit, so Ctrl+Z undoes it. */
  const insert = (text) => {
    if (!document.execCommand('insertText', false, text)) code.setRangeText(text, code.selectionStart, code.selectionEnd, 'end');
    changed();
  };

  const say = (text, cls) => {
    status.textContent = text;
    status.className = 'status' + (cls ? ' ' + cls : '');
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
      const span = document.createElement('span');
      span.dataset.stream = stream;
      if (stream === 'err') span.className = 'err';
      span.textContent = text;
      output.appendChild(span);
    }
    if (stick) output.scrollTop = output.scrollHeight;
  };
  const draw = () => {
    $('run').hidden = S.running;
    $('stop').hidden = !S.running;
    $('examples').disabled = S.running;
    $('folder').textContent = S.folder ? t('folder', S.folder) : '';
    if (S.running) say(t('running'), 'busy');
  };
  const run = () => {
    if (S.running) return;
    clear();
    S.running = true;
    draw();
    vscode.postMessage({ type: 'run', code: code.value });
  };

  code.addEventListener('input', changed);
  code.addEventListener('scroll', () => {
    colours.scrollTop = code.scrollTop;
    colours.scrollLeft = code.scrollLeft;
  });
  code.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      run();
    } else if (e.key === 'Tab' && !e.ctrlKey && !e.altKey && !e.metaKey) {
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
    else if (e.key === 'Enter' && !e.shiftKey && !e.altKey) {
      // a new line keeps the indentation of the one it comes from
      e.preventDefault();
      const start = code.value.lastIndexOf('\n', code.selectionStart - 1) + 1;
      insert('\n' + /^[ ]*/.exec(code.value.slice(start, code.selectionStart))[0]);
    }
  });
  $('run').addEventListener('click', run);
  $('stop').addEventListener('click', () => vscode.postMessage({ type: 'stop' }));
  $('clear').addEventListener('click', () => (clear(), say('')));
  $('console').addEventListener('click', () => vscode.postMessage({ type: 'console' }));
  $('examples').addEventListener('change', (e) => {
    const text = EXAMPLES[e.target.value];
    e.target.value = '';
    if (text === undefined) return;
    code.focus();
    code.select();
    insert(text);
    code.selectionStart = code.selectionEnd = 0;
    code.scrollTop = 0;
  });

  window.addEventListener('message', (e) => {
    const m = e.data;
    if (m.type === 'state') {
      S = m.state;
      if (first) {
        first = false;
        code.value = S.code;
        paint();
        code.focus();
      }
      draw();
      if (!S.running && status.classList.contains('busy')) say('');
    } else if (m.type === 'out') print(m.stream, m.text);
    else if (m.type === 'done') {
      S.running = false;
      draw();
      const d = m.done;
      $('missing').hidden = !d.missing;
      if (d.missing) ($('empty').hidden = true), say('');
      else if (d.truncated) say(t('truncated'), 'bad');
      else if (d.stopped) say(t('stopped', d.ms), 'bad');
      else if (d.code === 0) say(t('ended', d.ms), 'good');
      else say(t('endedCode', d.code, d.ms), 'bad');
    }
  });
  vscode.postMessage({ type: 'ready' });
}
