#!/usr/bin/env bash
# JetBrains' Plugin Verifier on the built zip, against each IntelliJ IDEA given. The verifier ends with 0 whatever it
# finds, so its reports decide: what the store refuses (a compatibility problem, internal API) fails here.
#
#   ./verify.sh <verifier-cli-all.jar> <intellij-idea>...
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
verifier="$1"; shift
version="$(grep -o '<version>[^<]*' "$here/resources/META-INF/plugin.xml" | cut -d'>' -f2)"
reports="$here/build/verifier"
rm -rf "$reports"
java -jar "$verifier" check-plugin -verification-reports-dir "$reports" "$here/build/nuclearlang-$version.zip" "$@" > "$here/build/verifier.log" 2>&1 ||
  { tail -n 30 "$here/build/verifier.log"; exit 1; }

compatible=0
for verdict in "$reports"/*/plugins/dev.nuclearlang/"$version"/verification-verdict.txt; do
  [ -f "$verdict" ] || break
  dir="$(dirname "$verdict")"
  echo "$(echo "${dir#"$reports"/}" | cut -d/ -f1): $(cat "$verdict")"
  if grep -q '^Compatible' "$verdict" && ! ls "$dir"/internal-api-*usages.txt >/dev/null 2>&1; then compatible=$((compatible + 1))
  else cat "$dir"/compatibility-problems.txt "$dir"/internal-api-*usages.txt 2>/dev/null || true; fi
done
[ "$compatible" = "$#" ] || { echo "the plugin passed in $compatible of $# IDEs (build/verifier.log)"; exit 1; }
