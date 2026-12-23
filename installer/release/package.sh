#!/bin/sh
# The release archive of NuclearLang for one target, what the installers download (install.sh, install.ps1):
#   installer/dist/nuclearlang-<version>-<os>-<arch>.tar.gz   (.zip for Windows)   and its .sha256
# holding nuclearlang/ = the installation's layout (installer/release/stage.sh) and its VERSION; and the interpreter
# alone, to try with nothing installed (the website's badge):
#   installer/dist/nuc-<os>-<arch>.tar.gz   (.zip for Windows)   and its .sha256
# holding one file, `nuc`. Its name carries no version: the address of the latest release's download never changes.
#
#   installer/release/package.sh                     for this machine
#   installer/release/package.sh <rust target>       x86_64-unknown-linux-musl, aarch64-apple-darwin, x86_64-pc-windows-msvc...
#
# The JavaScript runtimes are built before (npm run build in each packages/<name> with a package.json); the version is
# the one of the workspace (Cargo.toml [workspace.package]).
set -eu
REPO=$(cd "$(dirname "$0")/../.." && pwd)
TARGET=${1:-}
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' "$REPO/Cargo.toml" | head -n 1)

# os and arch of the archive's name, from the target (or this machine)
triple=${TARGET:-$(rustc -vV | sed -n 's/^host: //p')}
case "$triple" in
  *linux*) os=linux ;;
  *apple*) os=macos ;;
  *windows*) os=windows ;;
  *) echo "unknown target: $triple" >&2; exit 1 ;;
esac
case "$triple" in
  x86_64*) arch=x86_64 ;;
  aarch64*|arm64*) arch=aarch64 ;;
  *) echo "unknown architecture: $triple" >&2; exit 1 ;;
esac
EXE=""
[ "$os" = windows ] && EXE=".exe"

# the binaries: the command, the language server, the interpreter
cargo build --release --quiet --manifest-path "$REPO/Cargo.toml" -p nuclear-cli -p nuclear-lsp -p nuclear-interpreter ${TARGET:+--target "$TARGET"}
out=release
[ -n "$TARGET" ] && out="$TARGET/release"

name="nuclearlang-$VERSION-$os-$arch"
dist="$REPO/installer/dist"
stage="$dist/$name/nuclearlang"
rm -rf "$dist/$name"
SYSTEM="$os-$arch" "$REPO/installer/release/stage.sh" "$stage" \
  "$REPO/target/$out/nuclear$EXE" "$REPO/target/$out/nuclear-lsp$EXE" "$REPO/target/$out/nuc$EXE"
echo "$VERSION" > "$stage/VERSION"
# the AI services travel built, in their own archive (installer/release/ai-runtime.sh, ADR-installer-0003)
rm -rf "$stage/ai"

# the interpreter alone: the same file the installation has
solo="nuc-$os-$arch"
rm -rf "$dist/$solo" && mkdir -p "$dist/$solo" && cp "$stage/bin/nuc$EXE" "$dist/$solo/"
cd "$dist/$solo"
if [ "$os" = windows ]; then
  solo_archive="$solo.zip"
  rm -f "../$solo_archive"
  if command -v zip >/dev/null 2>&1; then zip -q "../$solo_archive" "nuc$EXE"
  else powershell -NoProfile -Command "Compress-Archive -Path nuc$EXE -DestinationPath ../$solo_archive"; fi
else
  solo_archive="$solo.tar.gz"
  tar -czf "../$solo_archive" "nuc"
fi
rm -rf "$dist/$solo"

cd "$dist/$name"
if [ "$os" = windows ]; then
  archive="$name.zip"
  rm -f "../$archive"
  if command -v zip >/dev/null 2>&1; then zip -qr "../$archive" nuclearlang
  else powershell -NoProfile -Command "Compress-Archive -Path nuclearlang -DestinationPath ../$archive"; fi
else
  archive="$name.tar.gz"
  tar -czf "../$archive" nuclearlang
fi
cd "$dist"
rm -rf "$name"
for file in "$archive" "$solo_archive"; do
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$file" > "$file.sha256"
  else shasum -a 256 "$file" > "$file.sha256"; fi
done
# `latest`: the version a mirror serves (NUCLEAR_DOWNLOAD of the installers)
echo "$VERSION" > "$dist/latest"
echo "$dist/$archive"
