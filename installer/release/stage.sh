#!/bin/sh
# Assembles an installation of NuclearLang in <dest>, the layout the binaries expect (nuclear_dialect::Home::install):
#   bin/  toolchains/{python,node}/  dialects/<language>/  platforms/<platform>/  docs/08-guides/  kinds/  packages/  tools/defs/  agents/skills/
# (the AI services come in an archive of their own, release/ai-runtime.sh; from source install.sh links ai/ to the tree)
# from the working tree. Used by installer/install.sh (from source) and by installer/release/package.sh (the archives
# the installers download).
#
#   installer/release/stage.sh <dest> <binary>...      the binaries: nuclear, nuclear-lsp, nuc (built before)
#   SYSTEM=<os>-<arch> installer/release/stage.sh ...  for another system than this machine's
set -eu
REPO=$(cd "$(dirname "$0")/../.." && pwd)
DEST=$1
shift
LANGUAGE="$REPO/nuclearlang"
FRAMEWORK="$REPO/nuclear-synapsis-framework"
GENERATORS="$REPO/tools/code_generator/platforms"

# a sealed installation is read-only (ADR-platform-0016): writable again before it is replaced
[ -d "$DEST" ] && chmod -R u+w "$DEST"
rm -rf "$DEST"
mkdir -p "$DEST/bin" "$DEST/packages"
for b in "$@"; do cp "$b" "$DEST/bin/"; done
# the dialects (each language with its frameworks, definitions and docs) and the framework's guides
cp -R "$LANGUAGE/dialects" "$DEST/dialects"
# what the code generator writes per platform (`<platform>/generators.toml`)
cp -R "$GENERATORS" "$DEST/generators"
mkdir -p "$DEST/docs"
cp -R "$FRAMEWORK/docs/08-guides" "$DEST/docs/"
for r in "$FRAMEWORK"/platforms/*/; do
  r=${r%/}
  [ -f "$r/platform.toml" ] || continue   # platforms/docs/: what is common to the three, not a platform
  name=$(basename "$r")
  # the platform's contract, its reference and guides, its kind packages
  mkdir -p "$DEST/platforms/$name/docs"
  cp "$r/platform.toml" "$DEST/platforms/$name/"
  for d in 07-reference 08-guides; do
    if [ -d "$r/docs/$d" ]; then cp -R "$r/docs/$d" "$DEST/platforms/$name/docs/"; fi
  done
  # the validated examples, their Nuclear only (`nuclear help example/<name>`: what an agent copies the style of)
  if [ -d "$r/examples" ]; then
    (cd "$r/examples" && find . \( -name build -o -name expected -o -name node_modules -o -name .dart_tool -o -name .nuclear \) -prune \
      -o \( -name '*.nuc' -o -name nuclear.toml \) -type f -print) | while read -r f; do
      mkdir -p "$DEST/platforms/$name/examples/$(dirname "$f")"
      cp "$r/examples/$f" "$DEST/platforms/$name/examples/$f"
    done
  fi
  if [ -d "$r/kinds" ]; then mkdir -p "$DEST/kinds"; cp -R "$r/kinds/." "$DEST/kinds/"; fi
  # its plugins (the databases, ADR-backend-0004): kind packages with Nuclear source, next to the contract that finds them
  if [ -d "$r/plugins" ]; then cp -R "$r/plugins" "$DEST/platforms/$name/"; fi
  # the runtimes: every package, as it is (a built JavaScript package needs its dist/)
  for p in "$r"/packages/*; do
    [ -d "$p" ] || continue
    if [ -f "$p/package.json" ] && grep -q '"main": *"dist/' "$p/package.json" && [ ! -d "$p/dist" ]; then
      echo "error: $p is not built (npm run build there)" >&2
      exit 1
    fi
    cp -R "$p" "$DEST/packages/"
  done
done
# what a build or a test leaves inside a package is never part of an installation (a stale build/ would also make
# pip reuse an old wheel)
find "$DEST/packages" -depth \( -name build -o -name .dart_tool -o -name node_modules -o -name __pycache__ \
  -o -name .pytest_cache -o -name .venv -o -name '*.egg-info' -o -name dist-test \) -type d -exec rm -rf {} +
find "$DEST/packages" -name pubspec.lock -type f -exec rm -f {} +
# the definitions generator `nuclear flutter add` runs (its `dart pub get` happens on first use)
mkdir -p "$DEST/tools/defs"
for f in bin pubspec.yaml pubspec.lock python typescript; do
  if [ -e "$LANGUAGE/tools/defs/$f" ]; then cp -R "$LANGUAGE/tools/defs/$f" "$DEST/tools/defs/"; fi
done
# the skill AI agents read (install.sh and the installers copy it into the agents' folders)
mkdir -p "$DEST/agents"
cp -R "$REPO/tools/cli/agent-files/skills" "$DEST/agents/"
# its own Python and Node.js, the exact builds of this version (ADR-platform-0018)
"$REPO/installer/release/runtimes.sh" "$DEST/toolchains" "${SYSTEM:-}"
# nothing installed names this working tree or the home of the machine that staged it (root rule 14, spec 016): an
# agent on the user's machine could not follow it. The binaries are left out (their debug paths are not read).
LEAKS=$(grep -rIlF -e "$REPO" -e "${HOME:-/nonexistent}/" "$DEST" --exclude-dir=bin 2>/dev/null || true)
if [ -n "$LEAKS" ]; then
  echo "error: these staged files name $REPO or $HOME (write a topic name or a relative path instead):" >&2
  echo "$LEAKS" >&2
  exit 1
fi
