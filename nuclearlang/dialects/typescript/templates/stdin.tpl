/** The program's standard input: one reader for every file of it, so what one has read ahead is not lost for another. */
class _Stdin {
  private rest: Buffer = Buffer.alloc(0);

  static get(): _Stdin {
    const shared = globalThis as { _nuclearStdin?: _Stdin };
    return (shared._nuclearStdin ??= new _Stdin());
  }

  /** The next bytes, or null at the end. */
  private next(): Buffer | null {
    const chunk = Buffer.alloc(65536);
    for (;;) {
      try {
        const n = fs.readSync(0, chunk);
        return n === 0 ? null : chunk.subarray(0, n);
      } catch (e) {
        const code = (e as { code?: string }).code;
        // Windows tells the end of a pipe with an error; a terminal or a pipe with nothing yet is asked again
        if (code === 'EOF') return null;
        if (code !== 'EAGAIN') throw e;
        Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 10);
      }
    }
  }

  line(prompt = ''): string | null {
    if (prompt !== '') process.stdout.write(prompt);
    let end = this.rest.indexOf(10);
    while (end < 0) {
      const more = this.next();
      if (more === null) {
        if (this.rest.length === 0) return null;
        end = this.rest.length;
      } else {
        const from = this.rest.length;
        this.rest = Buffer.concat([this.rest, more]);
        end = this.rest.indexOf(10, from);
      }
    }
    const line = this.rest.toString('utf8', 0, end);
    this.rest = this.rest.subarray(end + 1);
    return line.endsWith('\r') ? line.slice(0, -1) : line;
  }

  all(): string {
    const parts: Buffer[] = [this.rest];
    for (let more = this.next(); more !== null; more = this.next()) parts.push(more);
    this.rest = Buffer.alloc(0);
    return Buffer.concat(parts).toString('utf8').replaceAll('\r\n', '\n');
  }

  lines(): string[] {
    const lines = this.all().split('\n');
    if (lines.at(-1) === '') lines.pop();
    return lines;
  }
}
