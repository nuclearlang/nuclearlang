package dev.nuclearlang.editor;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.stream.Stream;

/**
 * An MCP client in plain Java (JDK and Gson, no IDE), the JetBrains side of the MCP inspector of HTTP Connections: the
 * same session as VS Code's (mcp.ts) over stdio, Streamable HTTP or SSE. Every JSON-RPC message either way goes to
 * {@link Listener#traffic}; the server's requests to the client (sampling, elicitation, roots, ping) are answered
 * through the listener. The protocol is MCP's 2025 handshake (`initialize`, then `notifications/initialized`).
 */
public final class McpClient {
    static final String PROTOCOL = "2025-06-18";

    /** A server as `mcp.json` names it: a command (stdio) or a url (http, sse). */
    public record Entry(String name, String type, String command, List<String> args, Map<String, String> env, String cwd, String url, Map<String, String> headers) {}

    /** What the session tells its owner. `sampling` and `elicitation` may block until the user answers. */
    public interface Listener {
        void traffic(String dir, JsonObject message);

        JsonObject sampling(JsonObject params) throws Exception;

        JsonObject elicitation(JsonObject params) throws Exception;

        default void stderr(String text) {}

        default void closed() {}
    }

    /** A JSON-RPC error answered by the server, or a request that took too long. */
    public static final class McpError extends Exception {
        McpError(String message) {
            super(message);
        }
    }

    /** HTTP/1.1: an http:// server (uvicorn) refuses the HTTP/2 upgrade Java's client asks for by default. */
    private static final HttpClient HTTP = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).connectTimeout(Duration.ofSeconds(10)).build();

    private final Listener listener;
    private final Transport transport;
    private final AtomicInteger ids = new AtomicInteger(1);
    private final Map<Integer, CompletableFuture<JsonObject>> pending = new ConcurrentHashMap<>();
    private volatile List<JsonObject> roots = new ArrayList<>();
    private volatile boolean closed;
    private JsonObject initialized = new JsonObject();
    /** Each request's timeout, in milliseconds (0: none). */
    volatile long timeout = 60000;

    private McpClient(Entry entry, Listener listener) throws IOException {
        this.listener = listener;
        this.transport = switch (entry.type()) {
            case "stdio" -> new Stdio(entry);
            case "sse" -> new Sse(entry);
            default -> new StreamableHttp(entry);
        };
    }

    /** Connects and runs the handshake; the server's answer to `initialize` is {@link #serverInfo()}. */
    public static McpClient connect(Entry entry, List<JsonObject> roots, long timeout, Listener listener) throws Exception {
        McpClient c = new McpClient(entry, listener);
        c.roots = new ArrayList<>(roots);
        c.timeout = timeout;
        try {
            c.transport.start();
            JsonObject params = new JsonObject();
            params.addProperty("protocolVersion", PROTOCOL);
            JsonObject caps = new JsonObject();
            caps.add("sampling", new JsonObject());
            JsonObject elicitation = new JsonObject();
            elicitation.add("form", new JsonObject());
            caps.add("elicitation", elicitation);
            JsonObject rootsCap = new JsonObject();
            rootsCap.addProperty("listChanged", true);
            caps.add("roots", rootsCap);
            params.add("capabilities", caps);
            JsonObject info = new JsonObject();
            info.addProperty("name", "nuclear-http-connections");
            info.addProperty("version", "1.0.0");
            params.add("clientInfo", info);
            c.initialized = c.request("initialize", params);
            c.transport.protocolVersion = str(c.initialized, "protocolVersion");
            c.notify("notifications/initialized", null);
            c.transport.listen();
            return c;
        } catch (Exception e) {
            c.close();
            throw e;
        }
    }

    /** The server's answer to `initialize`: `serverInfo`, `protocolVersion`, `capabilities`, `instructions`. */
    public JsonObject serverInfo() {
        return initialized;
    }

    public boolean capability(String name) {
        return initialized.has("capabilities") && initialized.getAsJsonObject("capabilities").has(name);
    }

    // ---------- requests ----------

    /** Sends a request and waits for its result; a JSON-RPC error or the timeout is an {@link McpError}. */
    public JsonObject request(String method, JsonObject params) throws Exception {
        int id = ids.getAndIncrement();
        JsonObject m = new JsonObject();
        m.addProperty("jsonrpc", "2.0");
        m.addProperty("id", id);
        m.addProperty("method", method);
        if (params != null) m.add("params", params);
        CompletableFuture<JsonObject> answer = new CompletableFuture<>();
        pending.put(id, answer);
        try {
            send(m);
            JsonObject r = timeout > 0 ? answer.get(timeout, TimeUnit.MILLISECONDS) : answer.get();
            if (r.has("error")) {
                JsonObject e = r.getAsJsonObject("error");
                throw new McpError(str(e, "message") + " (" + (e.has("code") ? e.get("code").getAsString() : "?") + ")");
            }
            return r.has("result") && r.get("result").isJsonObject() ? r.getAsJsonObject("result") : new JsonObject();
        } catch (java.util.concurrent.TimeoutException e) {
            throw new McpError("no answer after " + timeout + " ms (the request's timeout)");
        } catch (java.util.concurrent.ExecutionException e) {
            throw e.getCause() instanceof Exception x ? x : e;
        } finally {
            pending.remove(id);
        }
    }

    public void notify(String method, JsonObject params) throws IOException {
        JsonObject m = new JsonObject();
        m.addProperty("jsonrpc", "2.0");
        m.addProperty("method", method);
        if (params != null) m.add("params", params);
        send(m);
    }

    /** Every item of a list (`tools`, `resources`, `resourceTemplates`, `prompts`), every page walked. */
    public List<JsonObject> list(String what) throws Exception {
        String method = switch (what) {
            case "resourceTemplates" -> "resources/templates/list";
            default -> what + "/list";
        };
        List<JsonObject> out = new ArrayList<>();
        String cursor = null;
        for (int page = 0; page < 1000; page++) {
            JsonObject params = new JsonObject();
            if (cursor != null) params.addProperty("cursor", cursor);
            JsonObject r = request(method, params);
            if (r.has(what) && r.get(what).isJsonArray()) for (JsonElement x : r.getAsJsonArray(what)) if (x.isJsonObject()) out.add(x.getAsJsonObject());
            String next = str(r, "nextCursor");
            if (next == null || next.equals(cursor)) break;
            cursor = next;
        }
        return out;
    }

    public JsonObject callTool(String name, JsonObject args, JsonObject meta) throws Exception {
        JsonObject p = new JsonObject();
        p.addProperty("name", name);
        p.add("arguments", args == null ? new JsonObject() : args);
        if (meta != null) p.add("_meta", meta);
        return request("tools/call", p);
    }

    public JsonObject readResource(String uri) throws Exception {
        JsonObject p = new JsonObject();
        p.addProperty("uri", uri);
        return request("resources/read", p);
    }

    public void subscribe(String uri, boolean on) throws Exception {
        JsonObject p = new JsonObject();
        p.addProperty("uri", uri);
        request(on ? "resources/subscribe" : "resources/unsubscribe", p);
    }

    public JsonObject getPrompt(String name, JsonObject args) throws Exception {
        JsonObject p = new JsonObject();
        p.addProperty("name", name);
        p.add("arguments", args == null ? new JsonObject() : args);
        return request("prompts/get", p);
    }

    /** The values the server offers for an argument (`completion/complete`); `ref` is `ref/prompt` or `ref/resource`. */
    public List<String> complete(String refType, String refName, String argument, String value) throws Exception {
        JsonObject ref = new JsonObject();
        ref.addProperty("type", refType);
        ref.addProperty(refType.equals("ref/prompt") ? "name" : "uri", refName);
        JsonObject arg = new JsonObject();
        arg.addProperty("name", argument);
        arg.addProperty("value", value);
        JsonObject p = new JsonObject();
        p.add("ref", ref);
        p.add("argument", arg);
        JsonObject r = request("completion/complete", p);
        List<String> out = new ArrayList<>();
        if (r.has("completion")) for (JsonElement v : r.getAsJsonObject("completion").getAsJsonArray("values")) out.add(v.getAsString());
        return out;
    }

    /** The round trip of a `ping`, in milliseconds. */
    public long ping() throws Exception {
        long start = System.currentTimeMillis();
        request("ping", null);
        return System.currentTimeMillis() - start;
    }

    public void setLogLevel(String level) throws Exception {
        JsonObject p = new JsonObject();
        p.addProperty("level", level);
        request("logging/setLevel", p);
    }

    /** Changes the roots the client shares and tells the server. */
    public void setRoots(List<JsonObject> roots) throws IOException {
        this.roots = new ArrayList<>(roots);
        notify("notifications/roots/list_changed", null);
    }

    public void close() {
        if (closed) return;
        closed = true;
        transport.close();
        pending.values().forEach(f -> f.completeExceptionally(new McpError("the connection closed")));
        listener.closed();
    }

    public boolean isClosed() {
        return closed;
    }

    // ---------- messages ----------

    private void send(JsonObject m) throws IOException {
        if (closed) throw new IOException("not connected: connect first");
        listener.traffic("out", m);
        transport.send(m);
    }

    /** A message from the server: a result for a request of ours, a request to the client, or a notification. */
    void receive(JsonObject m) {
        listener.traffic("in", m);
        boolean request = m.has("method") && m.has("id");
        if (!m.has("method") && m.has("id")) {
            CompletableFuture<JsonObject> f = pending.get(m.get("id").getAsInt());
            if (f != null) f.complete(m);
            return;
        }
        if (!request) return;
        // the server's request: answered off the reader's thread (the user may take a while)
        CompletableFuture.runAsync(() -> {
            JsonObject answer = new JsonObject();
            answer.addProperty("jsonrpc", "2.0");
            answer.add("id", m.get("id"));
            try {
                JsonObject params = m.has("params") && m.get("params").isJsonObject() ? m.getAsJsonObject("params") : new JsonObject();
                JsonObject result = switch (str(m, "method")) {
                    case "sampling/createMessage" -> listener.sampling(params);
                    case "elicitation/create" -> listener.elicitation(params);
                    case "roots/list" -> {
                        JsonObject r = new JsonObject();
                        JsonArray a = new JsonArray();
                        roots.forEach(a::add);
                        r.add("roots", a);
                        yield r;
                    }
                    case "ping" -> new JsonObject();
                    default -> throw new McpError("Method not found: " + str(m, "method"));
                };
                answer.add("result", result);
            } catch (Exception e) {
                JsonObject err = new JsonObject();
                err.addProperty("code", e instanceof McpError && e.getMessage().startsWith("Method not found") ? -32601 : -1);
                err.addProperty("message", e.getMessage() == null ? e.toString() : e.getMessage());
                answer.add("error", err);
            }
            try {
                send(answer);
            } catch (IOException ignored) {
            }
        });
    }

    static String str(JsonObject o, String key) {
        return o != null && o.has(key) && o.get(key).isJsonPrimitive() ? o.get(key).getAsString() : null;
    }

    // ---------- transports ----------

    private abstract class Transport {
        volatile String protocolVersion;

        abstract void start() throws Exception;

        abstract void send(JsonObject m) throws IOException;

        abstract void close();

        /** After the handshake: the stream of what the server sends on its own (Streamable HTTP's GET). */
        void listen() {}

        void lines(Stream<String> lines) {
            // a Server-Sent Events stream: each `data:` of an event is a message (an `endpoint` event is the SSE transport's)
            StringBuilder data = new StringBuilder();
            String[] event = {"message"};
            Iterator<String> it = lines.iterator();
            while (it.hasNext() && !closed) {
                String line = it.next();
                if (line.isEmpty()) {
                    if (!data.isEmpty()) event(event[0], data.toString());
                    data.setLength(0);
                    event[0] = "message";
                } else if (line.startsWith("data:")) {
                    if (!data.isEmpty()) data.append('\n');
                    data.append(line.substring(5).stripLeading());
                } else if (line.startsWith("event:")) event[0] = line.substring(6).trim();
            }
            if (!data.isEmpty()) event(event[0], data.toString());
        }

        void event(String name, String data) {
            if ("message".equals(name)) parse(data);
        }

        void parse(String text) {
            try {
                JsonElement e = JsonParser.parseString(text);
                if (e.isJsonArray()) for (JsonElement x : e.getAsJsonArray()) receive(x.getAsJsonObject());
                else if (e.isJsonObject()) receive(e.getAsJsonObject());
            } catch (Exception ignored) {
                listener.stderr("not JSON-RPC: " + text);
            }
        }
    }

    private final class Stdio extends Transport {
        private final Entry entry;
        private Process process;
        private OutputStream in;

        Stdio(Entry entry) {
            this.entry = entry;
        }

        @Override
        void start() throws IOException {
            if (entry.command() == null || entry.command().isBlank()) throw new IOException("a stdio server needs its command");
            List<String> cmd = new ArrayList<>();
            cmd.add(entry.command().trim());
            if (entry.args() != null) cmd.addAll(entry.args());
            ProcessBuilder pb = new ProcessBuilder(cmd);
            if (entry.env() != null) pb.environment().putAll(entry.env());
            if (entry.cwd() != null && !entry.cwd().isBlank()) pb.directory(new java.io.File(entry.cwd()));
            process = pb.start();
            in = process.getOutputStream();
            Thread out = new Thread(() -> {
                try (BufferedReader r = new BufferedReader(new InputStreamReader(process.getInputStream(), StandardCharsets.UTF_8))) {
                    String line;
                    while ((line = r.readLine()) != null) if (!line.isBlank()) parse(line);
                } catch (IOException ignored) {
                }
                if (!closed) McpClient.this.close();
            }, "mcp-stdout");
            out.setDaemon(true);
            out.start();
            Thread err = new Thread(() -> {
                try (BufferedReader r = new BufferedReader(new InputStreamReader(process.getErrorStream(), StandardCharsets.UTF_8))) {
                    String line;
                    while ((line = r.readLine()) != null) listener.stderr(line);
                } catch (IOException ignored) {
                }
            }, "mcp-stderr");
            err.setDaemon(true);
            err.start();
        }

        @Override
        synchronized void send(JsonObject m) throws IOException {
            in.write((m + "\n").getBytes(StandardCharsets.UTF_8));
            in.flush();
        }

        @Override
        void close() {
            if (process != null) {
                process.destroy();
                process.onExit().orTimeout(2, TimeUnit.SECONDS).exceptionally(e -> {
                    process.destroyForcibly();
                    return null;
                });
            }
        }
    }

    /** Streamable HTTP: each message is a POST; its answer is JSON or an SSE stream (which may carry the server's
     * requests before the result). The session id the server gives is sent back on every request. */
    private final class StreamableHttp extends Transport {
        private final Entry entry;
        private final HttpClient http = HTTP;
        private volatile String session;

        StreamableHttp(Entry entry) {
            this.entry = entry;
        }

        @Override
        void start() {
            URI.create(entry.url());
        }

        @Override
        void send(JsonObject m) throws IOException {
            HttpRequest.Builder b = HttpRequest.newBuilder(URI.create(entry.url()))
                    .header("Content-Type", "application/json")
                    .header("Accept", "application/json, text/event-stream")
                    .POST(HttpRequest.BodyPublishers.ofString(m.toString()));
            if (entry.headers() != null) entry.headers().forEach(b::header);
            if (session != null) b.header("Mcp-Session-Id", session);
            if (protocolVersion != null) b.header("MCP-Protocol-Version", protocolVersion);
            CompletableFuture<HttpResponse<Stream<String>>> sent = http.sendAsync(b.build(), HttpResponse.BodyHandlers.ofLines());
            sent.thenAccept(res -> {
                res.headers().firstValue("mcp-session-id").ifPresent(s -> session = s);
                String type = res.headers().firstValue("content-type").orElse("");
                if (res.statusCode() >= 400) {
                    String body = String.join("\n", res.body().toList());
                    failFor(m, "HTTP " + res.statusCode() + (body.isBlank() ? "" : ": " + body));
                } else if (type.startsWith("text/event-stream")) lines(res.body());
                else {
                    String body = String.join("\n", res.body().toList());
                    if (!body.isBlank()) parse(body);
                }
            }).exceptionally(e -> {
                failFor(m, "the server did not answer: " + (e.getCause() == null ? e : e.getCause()).getMessage());
                return null;
            });
        }

        private CompletableFuture<?> stream;

        @Override
        void listen() {
            // the server's own requests and notifications (roots/list, list changes): a server without it answers 405
            HttpRequest.Builder b = HttpRequest.newBuilder(URI.create(entry.url())).header("Accept", "text/event-stream").GET();
            if (entry.headers() != null) entry.headers().forEach(b::header);
            if (session != null) b.header("Mcp-Session-Id", session);
            if (protocolVersion != null) b.header("MCP-Protocol-Version", protocolVersion);
            stream = http.sendAsync(b.build(), HttpResponse.BodyHandlers.ofLines()).thenAccept(res -> {
                if (res.statusCode() == 200 && res.headers().firstValue("content-type").orElse("").startsWith("text/event-stream")) lines(res.body());
                else res.body().close();
            });
        }

        @Override
        void close() {
            if (stream != null) stream.cancel(true);
            if (session == null) return;
            HttpRequest.Builder b = HttpRequest.newBuilder(URI.create(entry.url())).header("Mcp-Session-Id", session).DELETE();
            if (entry.headers() != null) entry.headers().forEach(b::header);
            http.sendAsync(b.build(), HttpResponse.BodyHandlers.discarding());
        }
    }

    /** The SSE transport (MCP's earlier one): a GET opens the stream, whose `endpoint` event says where to POST. */
    private final class Sse extends Transport {
        private final Entry entry;
        private final HttpClient http = HTTP;
        private final CompletableFuture<URI> endpoint = new CompletableFuture<>();
        private CompletableFuture<?> stream;

        Sse(Entry entry) {
            this.entry = entry;
        }

        @Override
        void start() throws Exception {
            HttpRequest.Builder b = HttpRequest.newBuilder(URI.create(entry.url())).header("Accept", "text/event-stream").GET();
            if (entry.headers() != null) entry.headers().forEach(b::header);
            stream = http.sendAsync(b.build(), HttpResponse.BodyHandlers.ofLines()).thenAccept(res -> {
                if (res.statusCode() >= 400) endpoint.completeExceptionally(new IOException("HTTP " + res.statusCode()));
                else lines(res.body());
                if (!closed) McpClient.this.close();
            }).exceptionally(e -> {
                endpoint.completeExceptionally(e);
                return null;
            });
            endpoint.get(timeout > 0 ? timeout : 30000, TimeUnit.MILLISECONDS);
        }

        @Override
        void event(String name, String data) {
            if ("endpoint".equals(name)) endpoint.complete(URI.create(entry.url()).resolve(data.trim()));
            else super.event(name, data);
        }

        @Override
        void send(JsonObject m) throws IOException {
            HttpRequest.Builder b = HttpRequest.newBuilder(endpoint.join()).header("Content-Type", "application/json").POST(HttpRequest.BodyPublishers.ofString(m.toString()));
            if (entry.headers() != null) entry.headers().forEach(b::header);
            http.sendAsync(b.build(), HttpResponse.BodyHandlers.ofString()).thenAccept(res -> {
                if (res.statusCode() >= 400) failFor(m, "HTTP " + res.statusCode() + ": " + res.body());
            });
        }

        @Override
        void close() {
            if (stream != null) stream.cancel(true);
        }
    }

    /** A request that failed before the server answered it fails at once (not after the timeout). */
    private void failFor(JsonObject m, String message) {
        if (!m.has("id") || !m.has("method")) return;
        CompletableFuture<JsonObject> f = pending.get(m.get("id").getAsInt());
        if (f != null) f.completeExceptionally(new McpError(message));
    }

    // ---------- the servers file ----------

    /** The servers of an `mcp.json` (`mcpServers` or VS Code's `servers`), as VS Code's side reads them (mcp.ts). */
    public static List<Entry> parseMcpJson(String text) {
        JsonObject o = JsonParser.parseString(text).getAsJsonObject();
        JsonObject servers = o.has("mcpServers") ? o.getAsJsonObject("mcpServers") : o.has("servers") ? o.getAsJsonObject("servers") : new JsonObject();
        List<Entry> out = new ArrayList<>();
        for (String name : servers.keySet()) {
            if (!servers.get(name).isJsonObject()) continue;
            out.add(entryOf(name, servers.getAsJsonObject(name)));
        }
        return out;
    }

    /** One server of `mcp.json`, or of the `mcp` list of an environment (which carries its `name`). */
    public static Entry entryOf(String name, JsonObject s) {
        String raw = (str(s, "type") != null ? str(s, "type") : str(s, "transport") != null ? str(s, "transport") : "").toLowerCase();
        String url = str(s, "url") != null ? str(s, "url") : str(s, "serverUrl");
        String command = str(s, "command");
        String type = raw.equals("sse") ? "sse" : raw.equals("stdio") ? "stdio" : !raw.isEmpty() ? "http" : command != null ? "stdio" : url != null && url.matches(".*/sse/?$") ? "sse" : "http";
        List<String> args = new ArrayList<>();
        if (s.has("args") && s.get("args").isJsonArray()) s.getAsJsonArray("args").forEach(a -> args.add(a.getAsString()));
        return new Entry(name, type, command, args, map(s, "env"), str(s, "cwd"), url, map(s, "headers"));
    }

    private static Map<String, String> map(JsonObject s, String key) {
        Map<String, String> out = new LinkedHashMap<>();
        if (s.has(key) && s.get(key).isJsonObject()) for (Map.Entry<String, JsonElement> e : s.getAsJsonObject(key).entrySet()) out.put(e.getKey(), e.getValue().getAsString());
        return out;
    }

    /** One server as an `mcp.json` entry (with `name` when `withName`, as an environment keeps it). */
    public static JsonObject toJson(Entry e, boolean withName) {
        JsonObject o = new JsonObject();
        if (withName) o.addProperty("name", e.name());
        o.addProperty("type", e.type());
        if ("stdio".equals(e.type())) {
            o.addProperty("command", e.command());
            JsonArray a = new JsonArray();
            if (e.args() != null) e.args().forEach(a::add);
            o.add("args", a);
            if (e.env() != null && !e.env().isEmpty()) o.add("env", new com.google.gson.Gson().toJsonTree(e.env()));
            if (e.cwd() != null && !e.cwd().isBlank()) o.addProperty("cwd", e.cwd());
        } else {
            o.addProperty("url", e.url());
            if (e.headers() != null && !e.headers().isEmpty()) o.add("headers", new com.google.gson.Gson().toJsonTree(e.headers()));
        }
        return o;
    }

    /** A command line as its words, with "double" or 'single' quotes keeping spaces. */
    public static List<String> splitCommand(String line) {
        List<String> out = new ArrayList<>();
        java.util.regex.Matcher m = java.util.regex.Pattern.compile("\"([^\"]*)\"|'([^']*)'|(\\S+)").matcher(line);
        while (m.find()) out.add(m.group(1) != null ? m.group(1) : m.group(2) != null ? m.group(2) : m.group(3));
        return out;
    }

    /** The names of a URI template's variables, in order. */
    public static List<String> templateVariables(String template) {
        List<String> out = new ArrayList<>();
        java.util.regex.Matcher m = java.util.regex.Pattern.compile("\\{([+#./;?&]?)([^}]+)}").matcher(template);
        while (m.find()) for (String v : m.group(2).split(",")) {
            String n = v.replaceAll("\\*$", "").replaceAll(":\\d+$", "").trim();
            if (!out.contains(n)) out.add(n);
        }
        return out;
    }

    /** A URI template filled with its values (simple and reserved expansion; `{?a,b}` as a query). */
    public static String fillTemplate(String template, Map<String, String> values) {
        java.util.regex.Matcher m = java.util.regex.Pattern.compile("\\{([+#./;?&]?)([^}]+)}").matcher(template);
        StringBuilder out = new StringBuilder();
        while (m.find()) {
            String op = m.group(1);
            List<String> names = new ArrayList<>();
            for (String v : m.group(2).split(",")) names.add(v.replaceAll("\\*$", "").replaceAll(":\\d+$", "").trim());
            java.util.function.Function<String, String> enc = v -> op.equals("+") || op.equals("#") ? v.replace(" ", "%20") : java.net.URLEncoder.encode(v, StandardCharsets.UTF_8).replace("+", "%20");
            String rep;
            if (op.equals("?") || op.equals("&")) {
                List<String> pairs = names.stream().filter(n -> values.getOrDefault(n, "").length() > 0).map(n -> n + "=" + enc.apply(values.get(n))).toList();
                rep = pairs.isEmpty() ? "" : (op.equals("?") ? "?" : "&") + String.join("&", pairs);
            } else {
                List<String> parts = names.stream().map(n -> enc.apply(values.getOrDefault(n, ""))).toList();
                String sep = op.equals("/") ? "/" : op.equals(".") ? "." : ",";
                rep = (op.equals("#") ? "#" : op.equals("/") ? "/" : op.equals(".") ? "." : "") + String.join(sep, parts);
            }
            m.appendReplacement(out, java.util.regex.Matcher.quoteReplacement(rep));
        }
        m.appendTail(out);
        return out.toString();
    }
}
