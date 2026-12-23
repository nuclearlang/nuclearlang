#!/bin/sh
# The interactive console of `nuc` in a real terminal (a pseudo-terminal): entries and their values, a block ended by
# an empty line, Ctrl-C that stops a loop and drops an entry, the history kept between two sessions, Ctrl-D.
# Needs python3 (its `pty`). The state folder is a temporary one: the user's history is not touched.
set -eu
REPO=$(cd "$(dirname "$0")/.." && pwd)
cargo build --quiet --manifest-path "$REPO/Cargo.toml" -p nuclear-interpreter
STATE=$(mktemp -d)
trap 'rm -rf "$STATE"' EXIT
python3 - "$REPO/target/debug/nuc" "$STATE" <<'PY'
import os, pty, re, select, signal, sys, time

nuc, state = sys.argv[1], sys.argv[2]


def session(keys):
    """Types `keys` (each with the seconds to wait after it) and gives the screen's text and the exit code."""
    pid, fd = pty.fork()
    if pid == 0:
        os.execve(nuc, [nuc], dict(os.environ, XDG_STATE_HOME=state, TERM="xterm"))
    out = b""

    def read(wait):
        nonlocal out
        end = time.time() + wait
        while time.time() < end:
            if select.select([fd], [], [], 0.05)[0]:
                try:
                    out += os.read(fd, 65536)
                except OSError:
                    return

    read(1)
    for text, wait in keys:
        os.write(fd, text.encode())
        read(wait)
    for _ in range(40):
        done, status = os.waitpid(pid, os.WNOHANG)
        if done:
            break
        time.sleep(0.1)
    else:
        os.kill(pid, signal.SIGKILL)
        os.waitpid(pid, 0)
        status = None
    text = re.sub(rb"\x1b\[[0-9;?]*[A-Za-z]", b"", out).decode(errors="replace").replace("\r", "")
    return text, None if status is None else os.waitstatus_to_exitcode(status)


def line(text):
    return (text + "\r", 0.4)


failed = 0


def check(name, ok, screen):
    global failed
    print(("ok    " if ok else "FAIL  ") + name)
    if not ok:
        failed += 1
        print(screen)


screen, code = session([
    line("x = 20"), line("x + 1"), line('"hi"'),
    line("fact(n: int) int"), line("  if n < 2"), line("    return 1"), line("  n * fact(n - 1)"), line(""),
    line("fact(10)"),
    line("while true"), line("  x += 1"), ("\r", 1.0), ("\x03", 1.0),
    line("x > 20"),
    ("oops(\x03", 0.4),
    line('throw Error("bad")'),
    line("help"),
    ("\x04", 0.5),
])
check("a value is shown, a text between quotes", ">>> x + 1\n21\n" in screen and '>>> "hi"\n"hi"\n' in screen, screen)
check("a block ends with an empty line", "...   n * fact(n - 1)\n... \n>>> fact(10)\n3628800\n" in screen, screen)
check("Ctrl-C stops a loop and the session goes on", "interrupted\n>>> x > 20\ntrue\n" in screen, screen)
check("Ctrl-C drops the entry being written", ">>> oops(\n>>> throw" in screen, screen)
check("an error is shown and the session goes on", 'throw Error("bad")\nbad\n>>> help\n' in screen, screen)
check("help says how the console works", "ends the block" in screen or "end the block" in screen, screen)
check("Ctrl-D leaves with 0", code == 0, screen)

# the arrow up brings the last entry of the session before
screen, code = session([("\x1b[A", 0.4), line(""), line("exit")])
check("the history is kept between sessions", 'throw Error("bad")\nbad\n' in screen and code == 0, screen)
sys.exit(1 if failed else 0)
PY
