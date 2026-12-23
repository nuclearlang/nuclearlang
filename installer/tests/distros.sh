#!/bin/sh
# The public installer on each Linux distribution (spec 018 A1, A3), one container at a time (1 CPU, 1 GB, never
# --privileged: this machine has limits and a privileged container can crash its desktop), against the archive of
# this tree in installer/dist/ (installer/release/package.sh first).
#
#   installer/tests/distros.sh                 every distribution
#   installer/tests/distros.sh alpine fedora   only those
#
# In each: a new user (no sudo), the installer from the mirror without the AI services, then `nuclear new` of a
# backend and `nuclear check` of it, and the installer's summary when it fails. Then a user for each shell (bash,
# zsh, fish, tcsh) installs, and a new shell of that user, with nothing of another environment, must find `nuc` and
# run a program: a terminal (interactive) and, for bash and sh, a login.
#
# NUCLEAR_DIST=<folder>: another mirror (a published release: its archive, its .sha256 and `latest`).
set -u

ROOT=$(cd "$(dirname "$0")/../.." && pwd)
DIST=${NUCLEAR_DIST:-$ROOT/installer/dist}
[ -f "$DIST/latest" ] || { echo "no archive: run installer/release/package.sh first"; exit 2; }

# the image and how it gets what the installer needs (curl or wget, tar, a SHA-256 tool, a user)
image() {
  case $1 in
    debian) echo "debian:12|apt-get update -qq && apt-get install -y -qq curl ca-certificates zsh fish tcsh >/dev/null" ;;
    ubuntu) echo "ubuntu:24.04|apt-get update -qq && apt-get install -y -qq curl ca-certificates zsh fish tcsh >/dev/null" ;;
    fedora) echo "fedora:41|dnf install -y -q tar gzip shadow-utils util-linux zsh fish tcsh >/dev/null" ;;
    arch) echo "archlinux:latest|pacman -Sy --noconfirm --quiet tar gzip zsh fish tcsh >/dev/null" ;;
    opensuse) echo "opensuse/leap:15.6|zypper -q -n install tar gzip curl shadow zsh fish tcsh >/dev/null" ;;
    alpine) echo "alpine:3.20|apk add -q curl tar bash zsh fish tcsh" ;;
    *) return 1 ;;
  esac
}

# As root in the container: a user for each shell installs; then `nuc` from a new shell of that user, started with an
# empty environment (env -i), in each way that shell starts. One line: `SHELLS  bash:ok zsh:ok ...`.
SHELLS='
tried=""
try() { # user, name, the shell command that runs nuc
  got=$(su "$1" -s /bin/sh -c "cd && echo \"print(6 * 7)\" | env -i HOME=/home/$1 PATH=/usr/local/bin:/usr/bin:/bin TERM=dumb $3" 2>/dev/null | tail -n 1)
  if [ "$got" = 42 ]; then tried="$tried $2:ok"; else tried="$tried $2:FAIL"; fi
}
for s in bash zsh fish tcsh; do
  p=$(command -v $s) || { tried="$tried $s:FAIL(not-installed)"; continue; }
  u=u$s; (useradd -m -s "$p" $u 2>/dev/null || adduser -D -s "$p" $u) > /dev/null 2>&1
  # --no-ai ends "not complete" on purpose: what counts is that the command is there
  su - $u -c "env NUCLEAR_DOWNLOAD=file:///mirror sh /install.sh --no-ai --no-vscode" > /tmp/$s.log 2>&1
  [ -x /home/$u/.local/bin/nuc ] || { tried="$tried $s:FAIL(install)"; tail -n 8 /tmp/$s.log; continue; }
  case $s in
    bash) try $u bash-terminal "bash -ic nuc"; try $u bash-login "bash -lc nuc"; try $u sh-login "sh -lc nuc" ;;
    zsh) try $u zsh "zsh -ic nuc" ;;
    fish) try $u fish "fish -c nuc" ;;
    tcsh) try $u tcsh "tcsh -c nuc" ;;
  esac
done
echo "SHELLS $tried"
'

PASS=0; FAIL=0; FAILED=""
for d in ${*:-debian ubuntu fedora arch opensuse alpine}; do
  spec=$(image "$d") || { echo "unknown distribution: $d"; exit 2; }
  img=${spec%%|*}; prepare=${spec#*|}
  printf '%-9s ' "$d"
  # its own Python and Node.js run too (ADR-platform-0018); they need glibc, which Alpine has not
  runtimes='~/.local/bin/nuclear setup python && ~/.local/bin/nuclear setup node && '; [ "$d" = alpine ] && runtimes=''
  out=$(timeout 900 docker run --rm --memory 1g --cpus 1 -v "$DIST:/mirror:ro" -v "$ROOT/installer/release/install.sh:/install.sh:ro" \
    "$img" sh -c "$prepare && (useradd -m dev 2>/dev/null || adduser -D dev) && su dev -c '
      NUCLEAR_DOWNLOAD=file:///mirror sh /install.sh --no-ai --no-vscode > /tmp/install.log 2>&1
      ~/.local/bin/nuclear dialect list > /dev/null || { tail -n 15 /tmp/install.log; exit 1; }
      cd ~ && ~/.local/bin/nuclear new demo -p backend > /dev/null && cd demo && ~/.local/bin/nuclear check . && $runtimes echo INSTALLED-AND-CHECKED
    ' && $SHELLS" 2>&1)
  shells=$(printf '%s\n' "$out" | sed -n 's/^SHELLS //p')
  if printf '%s' "$out" | grep -q INSTALLED-AND-CHECKED && [ -n "$shells" ] && ! printf '%s' "$shells" | grep -q FAIL; then
    PASS=$((PASS + 1)); echo "✓ installed, nuclear new + check; nuc from$shells"
  else
    FAIL=$((FAIL + 1)); FAILED="$FAILED $d"; echo "✗${shells:+ nuc from$shells}"; printf '%s\n' "$out" | grep -v '^SHELLS ' | tail -n 12 | sed 's/^/    /'
  fi
done
echo ""
echo "$PASS passed, $FAIL failed${FAILED:+:$FAILED}"
[ "$FAIL" = 0 ]
