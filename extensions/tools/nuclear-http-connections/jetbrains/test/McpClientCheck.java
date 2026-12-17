import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import dev.nuclearlang.editor.McpClient;

import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * The JetBrains MCP client (McpClient.java) against the raw JSON-RPC server of the VS Code tests
 * (../test/fake-mcp-server.mjs), over stdio and Streamable HTTP: the handshake, every page of a list, a tool with
 * structured content, the server asking back (sampling, elicitation, roots), resources, a template's completions, a
 * prompt, ping, the history; and mcp.json. Run by check.sh (no IDE needed: the JDK and Gson).
 */
public final class McpClientCheck {
    static void check(boolean ok, String what) {
        if (!ok) throw new AssertionError(what);
    }

    public static void main(String[] a) throws Exception {
        String server = Path.of(a[0]).toAbsolutePath().toString();
        List<String> log = new ArrayList<>();
        McpClient.Listener listener = new McpClient.Listener() {
            public void traffic(String dir, JsonObject m) {
                log.add(dir + " " + (m.has("method") ? (m.has("id") ? "request " : "notification ") + m.get("method").getAsString() : m.has("error") ? "error" : "result"));
            }

            public JsonObject sampling(JsonObject p) {
                return JsonParser.parseString("{\"role\":\"assistant\",\"model\":\"by hand\",\"content\":{\"type\":\"text\",\"text\":\"hi\"}}").getAsJsonObject();
            }

            public JsonObject elicitation(JsonObject p) {
                return JsonParser.parseString("{\"action\":\"accept\",\"content\":{\"name\":\"Ada\"}}").getAsJsonObject();
            }
        };
        JsonObject root = JsonParser.parseString("{\"uri\":\"file:///a\"}").getAsJsonObject();
        McpClient c = McpClient.connect(new McpClient.Entry("fake", "stdio", "node", List.of(server), Map.of(), null, null, Map.of()), List.of(root, root), 5000, listener);
        check("fake".equals(c.serverInfo().getAsJsonObject("serverInfo").get("name").getAsString()), "serverInfo");
        check(c.capability("tools") && !c.capability("nothing"), "capabilities");
        check(c.list("tools").stream().map(t -> t.get("name").getAsString()).toList().equals(List.of("add", "ask", "fail")), "every page of the tools");
        JsonObject args = JsonParser.parseString("{\"a\":2,\"b\":3}").getAsJsonObject();
        check(c.callTool("add", args, null).getAsJsonObject("structuredContent").get("sum").getAsInt() == 5, "add");
        check(c.callTool("fail", null, null).get("isError").getAsBoolean(), "isError");
        String asked = c.callTool("ask", null, null).getAsJsonArray("content").get(0).getAsJsonObject().get("text").getAsString();
        check(asked.equals("hi · accept:Ada · 2 roots"), asked);
        check(c.readResource("fake://readme").getAsJsonArray("contents").get(0).getAsJsonObject().get("text").getAsString().equals("Read me."), "read");
        check(c.list("resourceTemplates").size() == 1, "templates");
        check(c.complete("ref/resource", "fake://greeting/{name}", "name", "A").equals(List.of("Ada", "Alan")), "completions");
        c.subscribe("fake://readme", true);
        check(c.getPrompt("explain", JsonParser.parseString("{\"topic\":\"MCP\"}").getAsJsonObject()).toString().contains("Explain MCP."), "prompt");
        check(c.ping() >= 0, "ping");
        c.setLogLevel("debug");
        c.setRoots(List.of());
        try {
            c.request("nothing/here", null);
            check(false, "an unknown method is an error");
        } catch (McpClient.McpError e) {
            check(e.getMessage().contains("no method"), e.getMessage());
        }
        check(log.contains("out request initialize") && log.contains("in notification notifications/message") && log.contains("in request sampling/createMessage")
                && log.contains("out result") && log.contains("out notification notifications/roots/list_changed"), String.join("\n", log));
        c.close();
        check(c.isClosed(), "closed");
        System.out.println("mcp client over stdio: ok");

        Process http = new ProcessBuilder("node", server, "--http").start();
        try {
            String port = new java.io.BufferedReader(new java.io.InputStreamReader(http.getInputStream())).readLine().trim();
            McpClient h = McpClient.connect(new McpClient.Entry("fake", "http", null, List.of(), Map.of(), null, "http://127.0.0.1:" + port + "/mcp", Map.of("X-Test", "yes")), List.of(), 5000, listener);
            JsonObject sum = h.callTool("add", JsonParser.parseString("{\"a\":20,\"b\":22}").getAsJsonObject(), null);
            check(sum.getAsJsonObject("structuredContent").get("sum").getAsInt() == 42, "add over http");
            h.close();
            System.out.println("mcp client over streamable http: ok");
        } finally {
            http.destroy();
        }

        List<McpClient.Entry> read = McpClient.parseMcpJson("{\"mcpServers\":{\"local\":{\"command\":\"python\",\"args\":[\"-m\",\"x\"]},\"old\":{\"url\":\"https://e.com/sse\"},\"r\":{\"type\":\"streamable-http\",\"url\":\"https://e.com/x\"}}}");
        check(read.get(0).type().equals("stdio") && read.get(1).type().equals("sse") && read.get(2).type().equals("http"), "mcp.json types");
        check(McpClient.toJson(read.get(0), false).toString().equals("{\"type\":\"stdio\",\"command\":\"python\",\"args\":[\"-m\",\"x\"]}"), McpClient.toJson(read.get(0), false).toString());
        check(McpClient.splitCommand("python -m \"my server\"").equals(List.of("python", "-m", "my server")), "split");
        check(McpClient.templateVariables("notes://{noteId}/{+path}{?q,page}").equals(List.of("noteId", "path", "q", "page")), "variables");
        check(McpClient.fillTemplate("greeting://{name}", Map.of("name", "Ada Lovelace")).equals("greeting://Ada%20Lovelace"), "fill");
        check(McpClient.fillTemplate("files://{+path}{?q}", Map.of("path", "a/b", "q", "x")).equals("files://a/b?q=x"), McpClient.fillTemplate("files://{+path}{?q}", Map.of("path", "a/b", "q", "x")));
        System.out.println("mcp.json and templates: ok");
        System.exit(0);
    }
}
