#!/bin/sh
# Builds the fastapi example (examples/examples-fastapi/rick_api) and checks the generated Python:
# pyright --strict, its tests in Nuclear (pytest) and an end-to-end run (smoke.py: HTTP, agent, graph); then the MCP
# example (smoke_mcp.py: stdio and HTTP) and the parity of its runtime with FastMCP (checks/mcp-parity).
# Needs nuclearlang/tools/python/.venv (its requirements.txt + pip install -e packages/synapsis-py).
set -e
# `here` is this platform's folder, `root` the working tree (or NUCLEAR_ROOT)
here=$(cd "$(dirname "$0")/../.." && pwd)
root=${NUCLEAR_ROOT:-$(cd "$here/../../.." && pwd)}
V="$root/nuclearlang/tools/python/.venv/bin"
# a command's last line, and its whole output when it fails (a pipe to tail would hide the failure)
last() { out=$("$@" 2>&1) || { echo "$out"; exit 1; }; echo "$out" | tail -1; }
p="$here/examples/examples-fastapi/rick_api"
rm -rf "$p/build"
(cd "$root" && cargo run -q -p nuclear-cli -- build "$p")
cd "$p/build"
last "$V/pyright" --pythonpath "$V/python"
last "$V/python" -m pytest -q -p no:warnings
PYTHONPATH=. "$V/python" "$here/checks/fastapi-check/smoke.py"
last "$V/python" -m pytest -q -p no:warnings "$here/packages/synapsis-py/tests"
# spec 026: an MCP server (examples/examples-fastapi/mcp_tools): pyright, its tests, and a client over stdio and HTTP
p="$here/examples/examples-fastapi/mcp_tools"
rm -rf "$p/build"
(cd "$root" && cargo run -q -p nuclear-cli -- build "$p")
cd "$p/build"
last "$V/pyright" --pythonpath "$V/python"
last "$V/python" -m pytest -q -p no:warnings
"$V/python" -W ignore "$here/checks/fastapi-check/smoke_mcp.py" 2>/dev/null
# spec 026 §6: FastMCP's reference server and its twin in Nuclear answer the same (checks/mcp-parity)
q="$here/checks/mcp-parity"
rm -rf "$q/twin/build"
(cd "$root" && cargo run -q -p nuclear-cli -- build "$q/twin")
"$V/python" -W ignore "$q/compare.py" "$q/twin/build" 2>/dev/null
# spec 026 T2.3: FastMCP's tests ported to Nuclear
last sh "$here/checks/mcp-conformance/check.sh"
# ADR-synapsis-0002: the backend example (examples/examples-backend/tasks_api, written for nestjs) builds with fastapi too
c=$(mktemp -d)
cp -r "$here/examples/examples-backend/tasks_api/." "$c" && rm -rf "$c/build"
sed -i 's/dialect = "nestjs"/dialect = "fastapi"/' "$c/config.nuc"
(cd "$root" && cargo run -q -p nuclear-cli -- build "$c")
cd "$c/build"
last "$V/pyright" --pythonpath "$V/python"
last "$V/python" -m pytest -q -p no:warnings
PYTHONPATH=. "$V/python" "$here/checks/fastapi-check/smoke_tasks.py"
# ADR-backend-0001: its migrations, made from the entities and applied to a fresh SQLite; then nothing is left to make
export DATABASE="$c/fresh.sqlite"
last "$V/python" -m synapsis.migrate make "first" --dir "$c/migrations"
last "$V/python" -m synapsis.migrate up --dir "$c/migrations"
"$V/python" -m synapsis.migrate make "again" --dir "$c/migrations" | grep -q "no changes"
unset DATABASE
echo "migrations: made, applied, nothing left"
rm -rf "$c"
echo "conformance: tasks_api built with fastapi ok"
