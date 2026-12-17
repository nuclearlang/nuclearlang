#!/bin/sh
# The JetBrains MCP client (src/.../McpClient.java) against the raw JSON-RPC server of the VS Code tests, with the JDK
# and the IDE's Gson only: IDE_HOME=/opt/android-studio ./check.sh
set -e
here=$(cd "$(dirname "$0")" && pwd)
ide=${IDE_HOME:-/opt/android-studio}
out=$(mktemp -d)
gson="$ide/lib/intellij.libraries.gson.jar"
javac --release 21 -nowarn -cp "$gson" -d "$out" "$here/../src/dev/nuclearlang/editor/McpClient.java" "$here/McpClientCheck.java"
java -cp "$out:$gson" McpClientCheck "$here/../../test/fake-mcp-server.mjs"
rm -rf "$out"
