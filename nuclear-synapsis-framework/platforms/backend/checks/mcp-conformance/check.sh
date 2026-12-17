#!/bin/sh
# FastMCP 2.14.7's tests ported to Nuclear (spec 026, T2.3): builds this project with fastapi and runs its tests.
set -e
here=$(cd "$(dirname "$0")" && pwd)
root=${NUCLEAR_ROOT:-$(cd "$here/../../../../.." && pwd)}
V="$root/nuclearlang/tools/python/.venv/bin"
rm -rf "$here/build"
(cd "$root" && cargo run -q -p nuclear-cli -- build "$here")
cd "$here/build"
"$V/python" -m pytest -q -p no:warnings
