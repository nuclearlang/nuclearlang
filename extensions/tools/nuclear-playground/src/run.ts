// What Nuclear Playground runs: the code of the page given to the interpreter (`nuc -`, the program on its
// standard input), its output as it comes, how it ended. No `vscode` import: the tests drive it with another
// command in the interpreter's place.

import { spawn } from 'child_process';
import { toolEnv } from '../../nuclear-builder/src/support';

/** The most output of one run the page keeps: past it the run is stopped (a loop that prints for ever). */
export const MAX_OUTPUT = 1_000_000;

export type Stream = 'out' | 'err';

export interface Done {
  /** The exit code; -1 when the process was stopped or never started. */
  code: number;
  ms: number;
  /** Stopped by the user. */
  stopped: boolean;
  /** Stopped because it printed more than `MAX_OUTPUT`. */
  truncated: boolean;
  /** The interpreter is not on this machine: the process could not start. */
  missing: boolean;
}

export interface Run {
  stop(): void;
  done: Promise<Done>;
}

/** Starts a run of `code` in `cwd`; `on` gets each piece of output. Injected, so the tests use a fake. */
export type Start = (code: string, cwd: string, on: (stream: Stream, text: string) => void) => Run;

/** A `Start` over a command that reads the program on its standard input. */
export function startWith(command: string, args: string[], limit = MAX_OUTPUT): Start {
  return (code, cwd, on) => {
    const began = Date.now();
    const p = spawn(command, args, { cwd, env: toolEnv() });
    let stopped = false;
    let truncated = false;
    let missing = false;
    let printed = 0;
    const take = (stream: Stream) => (data: Buffer) => {
      if (truncated) return;
      let text = data.toString('utf8');
      if (printed + text.length > limit) {
        text = text.slice(0, Math.max(0, limit - printed));
        truncated = true;
        p.kill();
      }
      printed += text.length;
      if (text) on(stream, text);
    };
    p.stdout.on('data', take('out'));
    p.stderr.on('data', take('err'));
    p.stdin.on('error', () => undefined);
    p.stdin.end(code);
    const done = new Promise<Done>((resolve) => {
      const end = (code: number) => resolve({ code, ms: Date.now() - began, stopped, truncated, missing });
      p.on('error', (e: NodeJS.ErrnoException) => {
        missing = e.code === 'ENOENT';
        if (!missing) on('err', String(e) + '\n');
        end(-1);
      });
      p.on('close', (code) => end(code ?? -1));
    });
    return {
      stop: () => {
        stopped = true;
        p.kill();
      },
      done,
    };
  };
}

/** The interpreter the installers link: `nuc`, found on the PATH the tools use. */
export const nucStart: Start = startWith('nuc', ['-']);

/** The examples of the page: short programs that show one thing each. Their names are the page's texts. */
export const EXAMPLES = {
  hello: `// Press Run (Ctrl+Enter): this code runs in the interpreter, with no build.
name = "Nuclear"
print("Hello, \${name}!")

double(n: int) int = n * 2
print(double(21))
`,
  lists: `// Lists and maps: the standard library is built in.
numbers = [3, 1, 4, 1, 5, 9, 2, 6]
print("even:", numbers.filter((n) => n % 2 == 0))
print("squares:", numbers.map((n) => n * n))
print("sum:", numbers.sum(), "max:", numbers.max() ?? 0)

ages = {"Ana": 31, "Luis": 27}
ages["Eva"] = 44
for name, age in ages
  print("\${name} is \${age}")
`,
  classes: `// A class: its fields in the brackets, its methods below.
Account(owner: string, balance: double = 0.0)
  deposit(amount: double) void
    balance += amount

  summary() string = "\${owner}: \${balance}"

account = Account("Ana")
account.deposit(120.5)
account.deposit(30.0)
print(account.summary())
`,
  results: `// An error is a value: a function gives Ok or Err, and match reads both.
divide(a: int, b: int) Result<string, double>
  if b == 0
    return Err("cannot divide \${a} by zero")
  Ok(a / b)

for divisor in [5, 0, 2]
  match divide(10, divisor)
    Ok(value) -> print("10 / \${divisor} = \${value}")
    Err(reason) -> print("refused: \${reason}")
`,
  async: `// ~ makes a function asynchronous and waits for a call: the three downloads run at the same time.
~download(name: string, ms: int) string
  ~delay(ms)
  "\${name} (\${ms} ms)"

~main() void
  started = DateTime.now()
  files = ~awaitAll([download("a", 300), download("b", 200), download("c", 100)])
  for file in files
    print(file)
  print("all three in \${DateTime.now().difference(started)}")
`,
} as const;

export type Example = keyof typeof EXAMPLES;
