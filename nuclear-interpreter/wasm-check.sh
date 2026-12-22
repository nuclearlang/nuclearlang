#!/usr/bin/env bash
# Builds the interpreter for WebAssembly (WASI) and runs the language's program folders with it: each program must
# print what its .out says, as the native interpreter does (tests/parity.rs).
#   nuclear-interpreter/wasm-check.sh [folder/program...]
# Needs the Rust target wasm32-wasip1 (rustup target add wasm32-wasip1) and node 20 or later (its WASI runs the module).
# tests/wasm-pending.txt names the programs that need what WebAssembly does not give yet (threads).
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/.." && pwd)"
(cd "$root" && cargo build -q --release -p nuclear-interpreter --target wasm32-wasip1) || exit 2
wasm="$root/target/wasm32-wasip1/release/nuc.wasm"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cat > "$work/run.mjs" <<'JS'
// node run.mjs <nuc.wasm> <folder of the program> <program.nuc> <work folder>
import { readFile } from "node:fs/promises";
import { WASI } from "node:wasi";
const [wasm, folder, program, work] = process.argv.slice(2);
const wasi = new WASI({
  version: "preview1",
  args: ["nuc", `/src/${program}`],
  env: { NUCLEAR_TEST_DIR: "/work" },
  preopens: { "/src": folder, "/work": work },
  returnOnExit: true,
});
const module = await WebAssembly.compile(await readFile(wasm));
const instance = await WebAssembly.instantiate(module, wasi.getImportObject());
process.exitCode = wasi.start(instance);
JS
names=("$@")
if [ ${#names[@]} -eq 0 ]; then
  for folder in conformance semantics stdlib scripting; do
    for out in "$root/nuclearlang/examples/$folder"/*.out; do names+=("$folder/$(basename "$out" .out)"); done
  done
fi
pending="$here/tests/wasm-pending.txt"
fail=0; passed=0
for name in "${names[@]}"; do
  folder="$root/nuclearlang/examples/$(dirname "$name")"
  program="$(basename "$name")"
  input="$folder/$program.in"; [ -f "$input" ] || input=/dev/null
  mkdir -p "$work/$name"
  got="$(node --no-warnings "$work/run.mjs" "$wasm" "$folder" "$program.nuc" "$work/$name" < "$input" 2> "$work/err.txt")"
  listed=0; grep -qx "$name" "$pending" 2>/dev/null && listed=1
  if [ "$got" == "$(cat "$folder/$program.out")" ]; then
    passed=$((passed + 1))
    [ $listed -eq 0 ] || { echo "FAIL  $name passes: remove it from tests/wasm-pending.txt"; fail=1; }
  elif [ $listed -eq 0 ]; then
    echo "FAIL  $name"; diff <(echo "$got") "$folder/$program.out" | head -6; head -3 "$work/err.txt"; fail=1
  fi
done
echo "$passed of ${#names[@]} programs pass in WebAssembly; $(grep -cv "^#" "$pending") pending"
exit $fail
