#!/bin/sh
# Makes one of these packages ready for pub.dev in a folder of its own, and checks it. In the tree the packages take
# each other by path (an app is built with the runtimes of its installation); a published one takes them by version.
#   packages/publish.sh <package> [folder]
# Publishing is the last line it prints: `synapsis` first, then genkit and notifications, then the push_* ones.
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
P=${1:?usage: packages/publish.sh <package> [folder]}
OUT=${2:-${TMPDIR:-/tmp}/$P-pub}
[ -f "$HERE/$P/pubspec.yaml" ] || { echo "no package $P here"; exit 1; }
V=$("$HERE/../../../../installer/release/version.sh")
# only a folder this script made is replaced
if [ -e "$OUT" ] && [ ! -f "$OUT/.made-by-publish" ]; then echo "$OUT exists and is not of this script"; exit 1; fi
rm -rf "$OUT" && mkdir -p "$OUT" && : >"$OUT/.made-by-publish"

cd "$HERE/$P"
git ls-files --cached --others --exclude-standard | while read -r f; do
  mkdir -p "$OUT/$(dirname "$f")" && cp "$f" "$OUT/$f"
done
cd "$OUT"
printf '.made-by-publish\nbuild/\n' >>.pubignore
[ -f CHANGELOG.md ] || printf '## %s\n\n- The release %s of NuclearLang: https://github.com/nuclearlang/nuclearlang/releases/tag/v%s\n' "$V" "$V" "$V" >CHANGELOG.md
grep -q "^## $V" CHANGELOG.md || { echo "$P/CHANGELOG.md has no '## $V'"; exit 1; }

# `  synapsis:` + `    path: ../synapsis` → `  synapsis: ^<version>`
awk -v v="$V" '
  /^publish_to:/ { next }
  held != "" { if ($0 ~ /^    path: \.\.\//) { print held " ^" v; held = ""; next } print held; held = "" }
  /^  [a-z_]+:$/ { held = $0; next }
  { print }
  END { if (held != "") print held }' pubspec.yaml >pubspec.new && mv pubspec.new pubspec.yaml
if grep -q 'path: \.\./' pubspec.yaml; then echo "a dependency by path is left"; exit 1; fi

# checked against the packages of the tree: those of this version may not be on pub.dev yet
{ echo 'dependency_overrides:'; for d in synapsis synapsis_notifications; do [ "$d" = "$P" ] || printf '  %s:\n    path: %s\n' "$d" "$HERE/$d"; done; } >pubspec_overrides.yaml
flutter pub get >/dev/null
flutter analyze
if [ -d test ]; then flutter test; fi
rm -rf pubspec_overrides.yaml pubspec.lock .dart_tool build
echo
echo "checked. To publish it:  cd $OUT && dart pub publish"
