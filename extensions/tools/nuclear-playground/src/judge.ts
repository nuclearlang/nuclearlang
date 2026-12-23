// The judge of an exercise: the learner's code run against each case in the interpreter, and what each gave. A case
// is its own run (`nuc -`): the learner's code, then the case's lines, then its call, a mark and the value the call
// gave, so what the code prints itself is told apart from the answer, and a case that never ends stops alone.
// No `vscode` import.

import { Case, Exercise } from './lessons/types';
import { Start, nucStart } from './run';

/** Printed before a case's answer: what comes before it is the learner's own output. */
export const MARK = '@@nuclear-playground-answer@@';
/** The seconds a case may take. */
export const LIMIT = 5;

export interface Verdict {
  passed: boolean;
  hidden: boolean;
  /** The call, or '' for a case about the program's whole output. Not given for a hidden case. */
  call: string;
  /** The lines the case runs before its call. */
  before: string;
  expect: string;
  actual: string;
  /** What the learner's code printed itself, and what the interpreter said (an error). */
  printed: string;
  error: string;
  ms: number;
  /** It took more than `LIMIT` seconds and was stopped. */
  slow: boolean;
  /** Stopped by the user. */
  stopped: boolean;
  /** The interpreter is not on this machine. */
  missing: boolean;
}

/** What stops a judging: `stop()` ends the case that runs, and no other starts. */
export class Control {
  stopped = false;
  current?: () => void;
  stop(): void {
    this.stopped = true;
    this.current?.();
  }
}

/** The program of a case. */
export function program(code: string, c: Case): string {
  const own = code.endsWith('\n') ? code : code + '\n';
  if (c.call === undefined) return own;
  // the call first: what it prints itself comes before the mark
  return `${own}${c.before ? c.before + '\n' : ''}playgroundAnswer = ${c.call}\nprint(${JSON.stringify(MARK)})\nprint(playgroundAnswer)\n`;
}

const tidy = (text: string) => text.replace(/\r/g, '').replace(/\n+$/, '');

export async function judgeCase(code: string, c: Case, cwd: string, start: Start = nucStart, limit = LIMIT, control?: Control): Promise<Verdict> {
  let out = '';
  let error = '';
  const run = start(program(code, c), cwd, (stream, text) => (stream === 'out' ? (out += text) : (error += text)));
  if (control) control.current = run.stop;
  let slow = false;
  const timer = setTimeout(() => ((slow = true), run.stop()), limit * 1000);
  const done = await run.done;
  clearTimeout(timer);
  const at = c.call === undefined ? -1 : out.indexOf(MARK);
  const answered = c.call === undefined || at >= 0;
  const actual = tidy(c.call === undefined ? out : at >= 0 ? out.slice(at + MARK.length).replace(/^\r?\n/, '') : '');
  const printed = tidy(c.call === undefined ? '' : at >= 0 ? out.slice(0, at) : out);
  const hidden = !!c.hidden;
  return {
    passed: !slow && !done.missing && done.code === 0 && answered && actual === c.expect,
    hidden,
    call: hidden ? '' : c.call ?? '',
    before: hidden ? '' : c.before ?? '',
    expect: hidden ? '' : c.expect,
    actual: hidden ? '' : actual,
    printed: hidden ? '' : printed,
    error: tidy(error),
    ms: done.ms,
    slow,
    stopped: done.stopped && !slow,
    missing: done.missing,
  };
}

/** Every case of an exercise, in order; `on` gets each verdict as it comes. Stops at a machine without the interpreter, and when `control` is stopped. */
export async function judge(e: Exercise, code: string, cwd: string, start: Start = nucStart, on?: (v: Verdict, index: number) => void, limit = LIMIT, control?: Control): Promise<Verdict[]> {
  const verdicts: Verdict[] = [];
  for (const [i, c] of e.cases.entries()) {
    const v = await judgeCase(code, c, cwd, start, limit, control);
    verdicts.push(v);
    on?.(v, i);
    if (v.missing || control?.stopped) break;
  }
  return verdicts;
}
