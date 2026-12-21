#!/bin/sh
# The AI archive of NuclearLang for this machine (ADR-installer-0003): a Python of its own with the MCP server, Nuclear
# Builder's set-up and Nuclear Chat's command installed in it, their launchers, and the teams' roles. Unpacked at
# <installation>/ai/, it needs nothing on the user's machine: no Python, no uv.
#   installer/dist/nuclearlang-ai-<version>-<os>-<arch>.tar.gz   (.zip on Windows)   and its .sha256
#
#   installer/release/ai-runtime.sh                 builds it, then tries it (each launcher)
#   NUCLEAR=<path to nuclear> installer/release/ai-runtime.sh     a nuclear other than the one on the PATH
#   AI_STAGE=<folder> installer/release/ai-runtime.sh             only stages it there (installer/install.sh --ai)
#
# It builds for the machine it runs on (the release runs it on a runner of each system). It needs uv and nuclear; the
# services' code is what `nuclear build` writes from their .nuc, the packages are installed from the MCP server's uv.lock.
set -eu
# Git Bash on Windows: the native path (D:/a/...), which uv reads; elsewhere `pwd -W` fails and `pwd` answers
REPO=$(cd "$(dirname "$0")/../.." && { pwd -W 2>/dev/null || pwd; })
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' "$REPO/Cargo.toml" | head -n 1)
NUCLEAR=${NUCLEAR:-nuclear}
MCP="$REPO/tools/mcp"
RUNTIME="$REPO/nuclear-synapsis-framework/platforms/backend/packages/synapsis-py"
BUILDER="$REPO/extensions/tools/nuclear-builder"
CHAT="$REPO/nuclear-chat/system"
CHAT_SERVICE="$REPO/nuclear-chat/nuclear_chat"

case "$(uname -s)" in
  Linux) os=linux ;;
  Darwin) os=macos ;;
  MINGW*|MSYS*|CYGWIN*) os=windows ;;
  *) echo "ai-runtime: unknown system $(uname -s)" >&2; exit 1 ;;
esac
case "$(uname -m)" in
  x86_64|amd64) arch=x86_64 ;;
  aarch64|arm64) arch=aarch64 ;;
  *) echo "ai-runtime: unknown architecture $(uname -m)" >&2; exit 1 ;;
esac
command -v uv >/dev/null 2>&1 || { echo "ai-runtime: needs uv (https://docs.astral.sh/uv/)" >&2; exit 1; }

name="nuclearlang-ai-$VERSION-$os-$arch"
dist="$REPO/installer/dist"
work="$dist/$name"
AI=${AI_STAGE:-$work/ai}
rm -rf "$work" "$AI"
mkdir -p "$AI/bin" "$work/tmp"

# 1. the Python: the exact build of runtimes.lock (relocatable, no system Python; ADR-platform-0018)
"$REPO/installer/release/runtimes.sh" "$AI" "$os-$arch" python
if [ "$os" = windows ]; then PY="$AI/python/python.exe"; else PY="$AI/python/bin/python3"; fi
# it is ours alone: packages go into it (python-build-standalone marks itself as managed by the system)
find "$AI/python" -name EXTERNALLY-MANAGED -delete

# 2. the services' code, from their .nuc
# quiet when it works; what failed is printed (a silent exit 1 in a CI log tells nothing)
build() {
  out=$(cd "$1" && "$NUCLEAR" build . 2>&1) || { echo "$out" >&2; echo "ai-runtime: nuclear build $1 failed" >&2; exit 1; }
}
build "$MCP"
build "$BUILDER"
build "$CHAT"
build "$CHAT_SERVICE"

# 3. the packages: the versions the MCP server's tests ran with (its uv.lock) bind the whole resolution; --no-sources,
# or an editable source of the server would install a link to this checkout instead of the package itself. The runtime
# is installed from its folder ($RUNTIME), never through the lock: a path is no constraint
uv export --quiet --project "$MCP" --frozen --no-dev --no-emit-project --no-emit-package synapsis-py --no-hashes \
  --output-file "$work/tmp/constraints.txt"
uv pip install --quiet --no-sources --python "$PY" --constraints "$work/tmp/constraints.txt" \
  "$RUNTIME[mcp]" "$BUILDER" "$CHAT" "websockets>=13" "httpx>=0.28"
# the MCP server is a Synapsis app too (its package is `app`, as Nuclear Chat's): its code and its manual go in a
# folder of their own, which its launcher puts first on the path
mkdir -p "$AI/nuclear-mcp"
cp -R "$MCP/build/app" "$AI/nuclear-mcp/"
cp -R "$MCP/manual" "$AI/nuclear-mcp/app/manual"
# Nuclear Chat's service is a Synapsis app too (its package is `app`): its code goes in a folder of
# its own, which `nuclear-chat serve` gives uvicorn (`--app-dir`); its packages are the ones above
mkdir -p "$AI/nuclear-chat"
cp -R "$CHAT_SERVICE/build/app" "$AI/nuclear-chat/"

# 4. the launchers: the console scripts of pip name the Python by an absolute path, these by their own place
# `-X utf8`: the services print ✓ ◆ and box lines; without it a Windows Python writes a pipe (CI, a redirected output)
# in cp1252 and fails on them (UnicodeEncodeError), as a Linux one does under the C locale
# `-I`: nothing of the machine gets in (PYTHONPATH, PYTHONHOME, the user's site-packages, the current folder)
launch() { # <name> <python code that runs it>
  if [ "$os" = windows ]; then
    printf '@"%%~dp0..\\python\\python.exe" -I -X utf8 -c "%s" %%*\r\n' "$2" > "$AI/bin/$1.cmd"
  else
    printf '#!/bin/sh\nexec "$(dirname "$(readlink -f "$0")")/../python/bin/python3" -I -X utf8 -c "%s" "$@"\n' "$2" > "$AI/bin/$1"
    chmod +x "$AI/bin/$1"
  fi
}
launch nuclear-mcp 'import os, sys; sys.path.insert(0, os.path.join(sys.prefix, \"..\", \"nuclear-mcp\")); from synapsis.mcp import main; sys.argv[0] = \"nuclear-mcp\"; sys.exit(main())'
launch nuclear-builder 'import sys; from nuclear_builder.cli import main; sys.argv[0] = \"nuclear-builder\"; sys.exit(main())'
launch nuclear-chat 'import os, sys; os.environ.setdefault(\"NUCLEAR_CHAT_SERVICE\", os.path.join(sys.prefix, \"..\", \"nuclear-chat\")); from nuclear_chat_system.cli import main; sys.argv[0] = \"nuclear-chat\"; sys.exit(main())'

# 5. the software factory's roles (rosters with their portraits, temperaments, team names) and the library of skills and
# agents: Nuclear Builder reads them from <ai>/nuclear-agents (rolesDir, libraryDir); without them the editor's teams
# have no members and no skills to choose
mkdir -p "$AI/nuclear-agents"
cp -R "$REPO/nuclear-agents/roles" "$REPO/nuclear-agents/skills" "$REPO/nuclear-agents/agents" "$AI/nuclear-agents/"
rm -rf "$AI/nuclear-agents/roles/build" "$AI/nuclear-agents/roles/.nuclear" "$AI/nuclear-agents/roles/.pytest_cache" "$AI/nuclear-agents/roles/tests"
cp "$REPO/LICENSE" "$AI/"
echo "$VERSION" > "$AI/VERSION"
find "$AI" -name __pycache__ -type d -prune -exec rm -rf {} +

# 6. try it before it is packed: nothing in it points into this checkout, each launcher starts
# (direct_url.json only records where a package was installed from: the builder's paths do not travel)
find "$AI/python" -name direct_url.json -path '*.dist-info/*' -delete
if grep -rlsF "$REPO" "$AI/python" --include='*.pth' | grep .; then
  echo "ai-runtime: these files point into $REPO, which a user's machine does not have" >&2; exit 1
fi
run() { # <launcher> <args>: a .cmd is run by cmd.exe
  l=$1; shift
  if [ "$os" = windows ]; then cmd.exe //c "$(cygpath -w "$AI/bin/$l.cmd")" "$@"; else "$AI/bin/$l" "$@"; fi
}
# the MCP server answers a client's handshake with its name (stdin closes after it)
printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"ai-runtime","version":"1"}}}' \
  | (cd / && run nuclear-mcp) | grep -q '"name":"nuclear"' || { echo "ai-runtime: nuclear-mcp does not answer a handshake" >&2; exit 1; }
run nuclear-builder setup --plan --json >/dev/null
# the teams' roster and library come from the archive itself, not from this checkout (NUCLEAR_ROLES unset, run from /)
roster=$(cd / && env -u NUCLEAR_ROLES -u NUCLEAR_LIBRARY NUCLEAR_AI_ROOT="$AI" "$PY" -X utf8 -c 'import sys; from nuclear_builder.cli import main; sys.argv = ["nuclear-builder", "team", "screen", "--lang", "en", "--json"]; sys.exit(main())' 2>/dev/null) || roster=""
printf '%s' "$roster" | "$PY" -c 'import json, sys; d = json.load(sys.stdin); r = d["roster"]; assert all(r.get(k) for k in ("analyst", "architect", "developer", "qa", "devops")), "empty roster"; assert d.get("library"), "empty library"; dev = r["developer"]; dev = dev["employees"] if isinstance(dev, dict) else dev; assert any(e.get("face") for e in dev), "no portraits"' \
  || { echo "ai-runtime: nuclear-builder finds no roster, library or portraits in $AI/nuclear-agents" >&2; exit 1; }
run nuclear-chat pack >/dev/null
(cd "$AI/nuclear-chat" && "$PY" -c "import app.main") >/dev/null
rm -rf "$work/tmp"

if [ -n "${AI_STAGE:-}" ]; then
  rm -rf "$work"
  echo "$AI"
  exit 0
fi

# 7. the archive and its checksum
cd "$work"
if [ "$os" = windows ]; then
  archive="$name.zip"
  rm -f "../$archive"
  if command -v zip >/dev/null 2>&1; then zip -qr "../$archive" ai
  else powershell -NoProfile -Command "Compress-Archive -Path ai -DestinationPath ../$archive"; fi
else
  archive="$name.tar.gz"
  tar -czf "../$archive" ai
fi
cd "$dist"
rm -rf "$name"
if command -v sha256sum >/dev/null 2>&1; then sha256sum "$archive" > "$archive.sha256"
else shasum -a 256 "$archive" > "$archive.sha256"; fi
echo "$dist/$archive"
