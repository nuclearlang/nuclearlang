#!/bin/sh
# NuclearLang's own runtimes (ADR-platform-0018): the Python and the Node.js of runtimes.lock, unpacked as <dest>/python
# and <dest>/node. Each file is checked against its SHA-256 and kept in installer/dist/runtimes/. Nothing of the machine
# that will run them is needed: on Linux Node.js finds the C++ libraries it loads in its own lib/.
#
#   installer/release/runtimes.sh <dest> [<os>-<arch>] [python|node]     the system: this machine's by default
#
# It needs curl, tar and unzip (on Windows without unzip, the system's own tar.exe); for a Linux Node.js also zstd and
# patchelf.
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
DEST=$1
# Git Bash on Windows: GNU tar reads a native path (D:\a\...) as a remote host (host:path): its POSIX form
command -v cygpath >/dev/null 2>&1 && DEST=$(cygpath -u "$DEST")
SYSTEM=${2:-}
ONLY=${3:-}
case "$(uname -s)" in Linux) os=linux ;; Darwin) os=macos ;; *) os=windows ;; esac
case "$(uname -m)" in aarch64|arm64) arch=aarch64 ;; *) arch=x86_64 ;; esac
HOST="$os-$arch"
SYSTEM=${SYSTEM:-$HOST}
CACHE="$HERE/../dist/runtimes"
mkdir -p "$DEST" "$CACHE"

# a .zip into a folder: unzip, else Windows' own tar.exe (bsdtar reads zip; Git Bash on a runner has no unzip)
unzip_to() {
  if command -v unzip >/dev/null 2>&1; then unzip -q "$1" -d "$2"
  else "$(cygpath -u "$SYSTEMROOT")/System32/tar.exe" -xf "$(cygpath -w "$1")" -C "$(cygpath -w "$2")"; fi
}
sha() { if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d ' ' -f 1; }
# <name>: the checked file of this system, downloaded once
fetch() {
  set -- $(awk -v n="$1" -v s="$SYSTEM" '$1 == n && $3 == s { print $4, $5 }' "$HERE/runtimes.lock") "$1"
  [ $# = 3 ] || { echo "runtimes: runtimes.lock has no $1 for $SYSTEM" >&2; exit 1; }
  file="$CACHE/$(basename "$2" | sed 's/%2B/+/')"
  if [ ! -f "$file" ] || [ "$(sha "$file")" != "$1" ]; then
    curl -fsSL --retry 3 -o "$file.part" "$2"
    [ "$(sha "$file.part")" = "$1" ] || { rm -f "$file.part"; echo "runtimes: $2 is not the file of runtimes.lock (SHA-256)" >&2; exit 1; }
    mv "$file.part" "$file"
  fi
}

if [ "$ONLY" != node ]; then
  fetch python
  rm -rf "$DEST/python"
  tar -xzf "$file" -C "$DEST"
fi

if [ "$ONLY" != python ]; then
  fetch node
  rm -rf "$DEST/node" "$DEST/.unpack"
  mkdir -p "$DEST/.unpack"
  case "$file" in *.zip) unzip_to "$file" "$DEST/.unpack" ;; *) tar -xzf "$file" -C "$DEST/.unpack" ;; esac
  mv "$DEST"/.unpack/node-* "$DEST/node"
  # the headers and the manuals: nothing that runs reads them
  rm -rf "$DEST/node/include" "$DEST/node/share" "$DEST/node/CHANGELOG.md"
  case "$SYSTEM" in
    linux-*)
      for lib in libgcc libstdcxx; do
        fetch "$lib"
        unzip -p "$file" 'pkg-*.tar.zst' | zstd -dcq | tar -xf - -C "$DEST/.unpack"
      done
      for so in libatomic.so.1 libgcc_s.so.1 libstdc++.so.6; do cp -L "$DEST/.unpack/lib/$so" "$DEST/node/lib/$so"; done
      patchelf --set-rpath '$ORIGIN/../lib' "$DEST/node/bin/node"
      # libstdc++ loads libgcc_s: the one beside it
      patchelf --set-rpath '$ORIGIN' "$DEST/node/lib/libstdc++.so.6" ;;
  esac
  rm -rf "$DEST/.unpack"
fi

# on the system they are for, each runs before anything carries it
if [ "$SYSTEM" = "$HOST" ]; then
  for t in python node; do
    if [ -n "$ONLY" ] && [ "$ONLY" != "$t" ]; then continue; fi
    case "$os-$t" in
      windows-*) exe="$DEST/$t/$t.exe" ;; *-python) exe="$DEST/python/bin/python3" ;; *) exe="$DEST/node/bin/node" ;;
    esac
    want=$(awk -v n="$t" -v s="$SYSTEM" '$1 == n && $3 == s { print $2 }' "$HERE/runtimes.lock")
    "$exe" --version | grep -qF "$want" || { echo "runtimes: $exe is not $t $want" >&2; exit 1; }
  done
fi
