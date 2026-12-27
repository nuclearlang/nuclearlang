#!/bin/sh
# Makes the pub.dev package `nuclearlang` of the platform's version (Cargo.toml) in a folder of its own, and checks it:
# the SHA-256 of the published release's interpreters, the Dart built from src/, the package's files. Publishing is the
# last line it prints. The release must be out first.
#   nuclear-interpreter/pub/publish.sh [folder]
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=${1:-${TMPDIR:-/tmp}/nuclearlang-pub}
V=$("$HERE/../../installer/release/version.sh")
URL="https://github.com/nuclearlang/nuclearlang/releases/download/v$V"
# only a folder this script made is replaced
if [ -e "$OUT" ] && [ ! -f "$OUT/.made-by-publish" ]; then echo "$OUT exists and is not of this script"; exit 1; fi
rm -rf "$OUT" && mkdir -p "$OUT/work" "$OUT/bin" "$OUT/example" && : >"$OUT/.made-by-publish"

cp -r "$HERE/src" "$HERE/nuclear.toml" "$OUT/work/"
{
  echo '// Written by publish.sh: the release this package runs and the SHA-256 of each of its interpreters.'
  echo "releaseVersion = \"$V\""
  echo 'checksums: <string, string> = {'
  for f in linux-x86_64.tar.gz linux-aarch64.tar.gz macos-x86_64.tar.gz macos-aarch64.tar.gz windows-x86_64.zip windows-aarch64.zip; do
    sum=$(curl -fsSL "$URL/nuc-$f.sha256" | cut -d ' ' -f 1)
    [ ${#sum} -eq 64 ] || { echo "no SHA-256 of nuc-$f in the release v$V"; exit 1; }
    echo "  \"nuc-$f\": \"$sum\","
  done
  echo '}'
} >"$OUT/work/src/release.nuc"
nuclear build "$OUT/work" -o "$OUT/made"
mv "$OUT/made/lib" "$OUT/lib"
rm -rf "$OUT/work" "$OUT/made"

# what the dialect does not write: the entry of the library and of the command
printf '/// Runs NuclearLang programs from Dart.\nlibrary;\n\nexport '"'src/nuclearlang.dart'"' show NuclearException, NuclearResult, interpreter, runNuclear;\n' >"$OUT/lib/nuclearlang.dart"
printf "export 'package:nuclearlang/src/command.dart' show main;\n" >"$OUT/bin/nuclearlang.dart"
cp "$HERE/README.md" "$HERE/../../LICENSE" "$OUT/"
cp "$HERE/example/nuclearlang_example.dart" "$OUT/example/"
printf '## %s\n\n- The interpreter of NuclearLang %s. What changed: https://github.com/nuclearlang/nuclearlang/releases/tag/v%s\n' "$V" "$V" "$V" >"$OUT/CHANGELOG.md"
printf '.made-by-publish\n' >"$OUT/.pubignore"
cat >"$OUT/pubspec.yaml" <<EOF
name: nuclearlang
description: >-
  Run NuclearLang programs from Dart or a terminal: the interpreter of the minimal language that becomes
  TypeScript, Dart and Python.
version: $V
homepage: https://nuclearlang.github.io
repository: https://github.com/nuclearlang/nuclearlang/tree/main/nuclear-interpreter/pub
documentation: https://nuclearlang.github.io/nuclearlang/guide/README
issue_tracker: https://github.com/nuclearlang/nuclearlang/issues
topics: [language, interpreter, cli, transpiler]

environment:
  sdk: ^3.5.0

platforms:
  linux:
  macos:
  windows:

executables:
  nuclearlang:

dependencies:
  crypto: ^3.0.6
EOF

cd "$OUT"
dart format -l 120 lib bin example >/dev/null
dart pub get >/dev/null
dart analyze --fatal-infos
# a clean cache: the download, the check and the run
CACHE=$(mktemp -d)
trap 'rm -rf "$CACHE"' EXIT
export XDG_CACHE_HOME="$CACHE" LOCALAPPDATA="$CACHE"
[ "$(dart run example/nuclearlang_example.dart)" = "coffee: 2.5
bread: 1.2" ] || { echo "the example printed something else"; exit 1; }
printf 'print("from a file")\n' >"$CACHE/a.nuc"
[ "$(dart run nuclearlang "$CACHE/a.nuc")" = "from a file" ] || { echo "the command printed something else"; exit 1; }
printf 'print(missing)\n' >"$CACHE/b.nuc"
if dart run nuclearlang "$CACHE/b.nuc" >/dev/null 2>&1; then echo "a program that fails must end with an error"; exit 1; fi
# a file that is not the released one is refused, and nothing of it stays
rm -rf "$CACHE/nuclearlang"
cp lib/src/release.dart "$CACHE/release.dart"
sed 's/: *'"'"'[0-9a-f]\{4\}/: '"'"'0000/g' "$CACHE/release.dart" >lib/src/release.dart
refused=$(dart run nuclearlang "$CACHE/a.nuc" 2>&1 || true)
cp "$CACHE/release.dart" lib/src/release.dart
case $refused in *"its SHA-256 is another one"*) ;; *) echo "a changed file was not refused: $refused"; exit 1 ;; esac
[ -z "$(find "$CACHE/nuclearlang" -type f 2>/dev/null)" ] || { echo "a refused file stayed in the cache"; exit 1; }
dart pub publish --dry-run
echo
echo "checked. To publish it:  cd $OUT && dart pub publish"
