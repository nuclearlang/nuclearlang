package dev.nuclearlang.editor;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.intellij.ide.trustedProjects.TrustedProjects;
import com.intellij.openapi.application.ApplicationManager;
import com.intellij.openapi.ide.CopyPasteManager;
import com.intellij.openapi.project.Project;
import com.intellij.ui.JBColor;
import com.intellij.ui.OnePixelSplitter;
import com.intellij.ui.components.JBList;
import com.intellij.ui.components.JBScrollPane;
import com.intellij.ui.components.JBTextArea;
import com.intellij.ui.table.JBTable;

import javax.swing.*;
import javax.swing.table.DefaultTableModel;
import java.awt.*;
import java.awt.datatransfer.StringSelection;
import java.awt.event.KeyAdapter;
import java.awt.event.KeyEvent;
import java.time.LocalTime;
import java.time.format.DateTimeFormatter;
import java.util.ArrayList;
import java.util.Base64;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.atomic.AtomicReference;
import java.util.function.Consumer;
import java.util.function.Supplier;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * The MCP inspector of HTTP Connections in Android Studio / IntelliJ, the same as VS Code's (mcpPanel.ts): one server at a
 * time over stdio, Streamable HTTP or SSE (headers, a bearer token, environment variables, timeouts); its tools (a form
 * from the input schema, or JSON, with `_meta`), resources and templates (with completions), prompts, ping and log
 * level, the roots it is shared, the history of every JSON-RPC message (with replay) and the notifications. The
 * server's sampling and elicitation requests are asked to the user in a dialog. A stdio server is started only in a
 * trusted project. The client is {@link McpClient} (JDK and Gson).
 */
final class McpPanel extends JPanel {
    private static final Gson PRETTY = new GsonBuilder().setPrettyPrinting().disableHtmlEscaping().create();
    private static final Pattern VAR = Pattern.compile("\\{\\{\\s*([A-Za-z_][A-Za-z0-9_.-]*)\\s*}}");
    private static final DateTimeFormatter TIME = DateTimeFormatter.ofPattern("HH:mm:ss.SSS");
    private static final String[] LEVELS = {"debug", "info", "notice", "warning", "error", "critical", "alert", "emergency"};
    private static final int LOG_MAX = 1000;

    /** One JSON-RPC message of the history (or a line of the server's stderr, with `message` null). */
    record Logged(String time, String dir, JsonObject message, String text) {
        String summary() {
            if (message == null) return time + "  ·  " + text;
            String kind = message.has("method") ? (message.has("id") ? "request " : "notification ") + McpClient.str(message, "method") : message.has("error") ? "error" : "result";
            return time + "  " + ("in".equals(dir) ? "↓" : "↑") + "  " + kind + (message.has("id") ? " #" + message.get("id") : "");
        }
    }

    private final Project project;
    private final Supplier<HttpConnections.Environment> env;
    private final Consumer<McpClient.Entry> save;
    private String name = "";

    private final JComboBox<String> transport = new JComboBox<>(new String[]{"stdio", "http", "sse"});
    private final JTextField target = new JTextField();
    private final JButton connect = new JButton("Connect");
    private final JLabel state = new JLabel("disconnected");
    private final JLabel info = new JLabel(" ");
    private final DefaultTableModel headers = new DefaultTableModel(new Object[]{"Header", "Value"}, 0);
    private final DefaultTableModel envVars = new DefaultTableModel(new Object[]{"Variable", "Value"}, 0);
    private final JTextField token = new JTextField();
    private final JTextField cwd = new JTextField();
    private final JSpinner timeout = new JSpinner(new SpinnerNumberModel(60000, 0, 3_600_000, 1000));
    private final DefaultTableModel roots = new DefaultTableModel(new Object[]{"URI", "Name"}, 0);

    private final DefaultListModel<JsonObject> tools = new DefaultListModel<>();
    private final DefaultListModel<JsonObject> resources = new DefaultListModel<>();
    private final DefaultListModel<JsonObject> prompts = new DefaultListModel<>();
    private final JBList<JsonObject> toolList = new JBList<>(tools);
    private final JBList<JsonObject> resourceList = new JBList<>(resources);
    private final JBList<JsonObject> promptList = new JBList<>(prompts);
    private final JPanel toolDetail = new JPanel(new BorderLayout(4, 4));
    private final JPanel resourceDetail = new JPanel(new BorderLayout(4, 4));
    private final JPanel promptDetail = new JPanel(new BorderLayout(4, 4));
    private final JBTextArea pings = area();
    private final JComboBox<String> level = new JComboBox<>(LEVELS);
    private final DefaultListModel<Logged> history = new DefaultListModel<>();
    private final DefaultListModel<Logged> notes = new DefaultListModel<>();
    private final JTextField rMethod = new JTextField();
    private final JBTextArea rParams = area();
    private final JBTextArea rOut = area();

    private volatile McpClient client;

    McpPanel(Project project, Supplier<HttpConnections.Environment> env, Consumer<McpClient.Entry> save) {
        super(new BorderLayout(6, 6));
        this.project = project;
        this.env = env;
        this.save = save;
        setBorder(BorderFactory.createEmptyBorder(6, 8, 6, 8));

        JPanel top = new JPanel(new BorderLayout(6, 0));
        state.setPreferredSize(new Dimension(110, state.getPreferredSize().height));
        JPanel west = new JPanel(new FlowLayout(FlowLayout.LEFT, 4, 0));
        west.add(state);
        west.add(transport);
        top.add(west, BorderLayout.WEST);
        top.add(target, BorderLayout.CENTER);
        JPanel east = new JPanel(new FlowLayout(FlowLayout.RIGHT, 4, 0));
        JButton export = new JButton("mcp.json");
        export.setToolTipText("Copy this server as an mcp.json entry (MCP Inspector, Claude, Cursor)");
        export.addActionListener(e -> CopyPasteManager.getInstance().setContents(new StringSelection(mcpJson(entry()))));
        JButton keep = new JButton("Save in the environment");
        keep.addActionListener(e -> save.accept(entry()));
        east.add(connect);
        east.add(export);
        east.add(keep);
        top.add(east, BorderLayout.EAST);
        connect.addActionListener(e -> {
            if (client == null) connect();
            else disconnect();
        });
        JPanel head = new JPanel(new BorderLayout());
        head.add(top, BorderLayout.NORTH);
        info.setForeground(JBColor.GRAY);
        head.add(info, BorderLayout.SOUTH);
        add(head, BorderLayout.NORTH);

        JTabbedPane tabs = new JTabbedPane();
        tabs.addTab("Tools", split(toolList, toolDetail, "List", () -> list("tools")));
        tabs.addTab("Resources", split(resourceList, resourceDetail, "List", () -> list("resources")));
        tabs.addTab("Prompts", split(promptList, promptDetail, "List", () -> list("prompts")));
        tabs.addTab("Ping", pingPanel());
        tabs.addTab("Roots", rootsPanel());
        tabs.addTab("History", historyPanel());
        tabs.addTab("Notifications", logList(notes));
        tabs.addTab("Connection", connectionPanel());
        add(tabs, BorderLayout.CENTER);

        ListCellRenderer<JsonObject> named = (l, v, i, sel, focus) -> {
            JLabel c = new JLabel("<html><b>" + esc(first(v, "title", "name", "uri")) + "</b>  <font color=gray>" + esc(first(v, "uriTemplate", "uri", "description")) + "</font></html>");
            c.setOpaque(true);
            c.setBorder(BorderFactory.createEmptyBorder(3, 6, 3, 6));
            c.setBackground(sel ? l.getSelectionBackground() : l.getBackground());
            c.setForeground(sel ? l.getSelectionForeground() : l.getForeground());
            return c;
        };
        toolList.setCellRenderer(named);
        resourceList.setCellRenderer(named);
        promptList.setCellRenderer(named);
        toolList.addListSelectionListener(e -> { if (!e.getValueIsAdjusting()) showTool(toolList.getSelectedValue()); });
        resourceList.addListSelectionListener(e -> { if (!e.getValueIsAdjusting()) showResource(resourceList.getSelectedValue()); });
        promptList.addListSelectionListener(e -> { if (!e.getValueIsAdjusting()) showPrompt(promptList.getSelectedValue()); });
        transport.addActionListener(e -> target.setToolTipText("stdio".equals(transport.getSelectedItem()) ? "The command and its arguments" : "The server's url"));
    }

    // ---------- the target ----------

    /** A server to inspect: its form filled, the previous session closed. */
    void load(McpClient.Entry entry, String description) {
        disconnect();
        name = entry.name();
        transport.setSelectedItem(entry.type());
        target.setText("stdio".equals(entry.type()) ? String.join(" ", cmd(entry)) : entry.url());
        fill(headers, entry.headers());
        fill(envVars, entry.env());
        cwd.setText(entry.cwd() == null ? "" : entry.cwd());
        token.setText("");
        info.setText(description == null || description.isBlank() ? " " : description);
        tools.clear();
        resources.clear();
        prompts.clear();
        for (JPanel p : List.of(toolDetail, resourceDetail, promptDetail)) {
            p.removeAll();
            p.revalidate();
            p.repaint();
        }
    }

    private static List<String> cmd(McpClient.Entry e) {
        List<String> out = new ArrayList<>();
        if (e.command() != null) out.add(quote(e.command()));
        if (e.args() != null) e.args().forEach(a -> out.add(quote(a)));
        return out;
    }

    private static String quote(String w) {
        return w.matches(".*\\s.*") ? "\"" + w + "\"" : w;
    }

    private static void fill(DefaultTableModel t, Map<String, String> values) {
        t.setRowCount(0);
        if (values != null) values.forEach((k, v) -> t.addRow(new Object[]{k, v}));
    }

    private static Map<String, String> rows(DefaultTableModel t) {
        Map<String, String> out = new LinkedHashMap<>();
        for (int i = 0; i < t.getRowCount(); i++) {
            String k = String.valueOf(t.getValueAt(i, 0)).trim();
            if (!k.isEmpty() && !"null".equals(k)) out.put(k, String.valueOf(t.getValueAt(i, 1)));
        }
        return out;
    }

    /** The server as the form says it, `{{var}}` not resolved (what mcp.json and the environment keep). */
    McpClient.Entry entry() {
        String type = String.valueOf(transport.getSelectedItem());
        String text = target.getText().trim();
        if ("stdio".equals(type)) {
            List<String> words = McpClient.splitCommand(text);
            return new McpClient.Entry(name.isBlank() ? text : name, type, words.isEmpty() ? "" : words.get(0), words.size() > 1 ? words.subList(1, words.size()) : List.of(), rows(envVars), cwd.getText().trim(), null, Map.of());
        }
        return new McpClient.Entry(name.isBlank() ? text : name, type, null, List.of(), Map.of(), null, text, rows(headers));
    }

    static String mcpJson(McpClient.Entry e) {
        JsonObject servers = new JsonObject();
        servers.add(e.name(), McpClient.toJson(e, false));
        JsonObject root = new JsonObject();
        root.add("mcpServers", servers);
        return PRETTY.toJson(root) + "\n";
    }

    // ---------- the session ----------

    private String resolve(String text, Map<String, String> vars) {
        Matcher m = VAR.matcher(text == null ? "" : text);
        StringBuilder sb = new StringBuilder();
        while (m.find()) m.appendReplacement(sb, Matcher.quoteReplacement(vars.getOrDefault(m.group(1), m.group(0))));
        m.appendTail(sb);
        return sb.toString();
    }

    private void connect() {
        McpClient.Entry raw = entry();
        if ("stdio".equals(raw.type()) && !TrustedProjects.isProjectTrusted(project)) {
            info.setText("A stdio server runs a command: trust this project first");
            return;
        }
        HttpConnections.Environment e = env.get();
        Map<String, String> vars = e == null ? Map.of() : e.vars();
        Map<String, String> hs = new LinkedHashMap<>();
        if (e != null && !"stdio".equals(raw.type())) e.headers().forEach((k, v) -> hs.put(k, resolve(v, vars)));
        raw.headers().forEach((k, v) -> hs.put(k, resolve(v, vars)));
        if (!token.getText().isBlank()) hs.put("Authorization", "Bearer " + resolve(token.getText().trim(), vars));
        Map<String, String> ev = new LinkedHashMap<>();
        raw.env().forEach((k, v) -> ev.put(k, resolve(v, vars)));
        McpClient.Entry entry = new McpClient.Entry(raw.name(), raw.type(), resolve(raw.command(), vars), raw.args().stream().map(a -> resolve(a, vars)).toList(), ev,
                raw.cwd() == null ? null : resolve(raw.cwd(), vars), raw.url() == null ? null : resolve(raw.url(), vars), hs);
        String all = new Gson().toJson(entry);
        Matcher missing = VAR.matcher(all);
        if (missing.find()) {
            info.setText("A variable of " + missing.group(0) + " is not in the environment");
            return;
        }
        List<JsonObject> rs = rootsOf();
        long t = ((Number) timeout.getValue()).longValue();
        setState("connecting");
        ApplicationManager.getApplication().executeOnPooledThread(() -> {
            try {
                McpClient c = McpClient.connect(entry, rs, t, listener());
                client = c;
                JsonObject si = c.serverInfo();
                JsonObject server = si.has("serverInfo") ? si.getAsJsonObject("serverInfo") : new JsonObject();
                String text = "server " + McpClient.str(server, "name") + " " + McpClient.str(server, "version") + " · protocol " + McpClient.str(si, "protocolVersion")
                        + " · capabilities: " + (si.has("capabilities") ? String.join(", ", si.getAsJsonObject("capabilities").keySet()) : "")
                        + (McpClient.str(si, "instructions") == null ? "" : " · instructions: " + McpClient.str(si, "instructions"));
                ui(() -> {
                    setState("connected");
                    info.setText(text);
                    for (String w : List.of("tools", "resources", "prompts")) if (c.capability(w)) list(w);
                });
            } catch (Exception ex) {
                ui(() -> {
                    setState("disconnected");
                    info.setText("Could not connect: " + ex.getMessage());
                });
            }
        });
    }

    private McpClient.Listener listener() {
        return new McpClient.Listener() {
            @Override
            public void traffic(String dir, JsonObject message) {
                log(new Logged(LocalTime.now().format(TIME), dir, message, null));
            }

            @Override
            public JsonObject sampling(JsonObject params) throws Exception {
                return ask(() -> samplingDialog(params));
            }

            @Override
            public JsonObject elicitation(JsonObject params) throws Exception {
                return ask(() -> elicitationDialog(params));
            }

            @Override
            public void stderr(String text) {
                log(new Logged(LocalTime.now().format(TIME), "stderr", null, text));
            }

            @Override
            public void closed() {
                client = null;
                ui(() -> setState("disconnected"));
            }
        };
    }

    void disconnect() {
        McpClient c = client;
        client = null;
        if (c != null) ApplicationManager.getApplication().executeOnPooledThread(c::close);
        setState("disconnected");
    }

    private void setState(String s) {
        state.setText(s);
        connect.setText("disconnected".equals(s) ? "Connect" : "Disconnect");
        transport.setEnabled("disconnected".equals(s));
        target.setEnabled("disconnected".equals(s));
    }

    private static void ui(Runnable r) {
        ApplicationManager.getApplication().invokeLater(r);
    }

    private interface Call<T> {
        T run(McpClient c) throws Exception;
    }

    /** A request off the UI thread; its answer (or its error) shown by `done` on the UI thread. */
    private <T> void call(Call<T> what, Consumer<T> done, Consumer<String> failed) {
        McpClient c = client;
        if (c == null) {
            failed.accept("Connect first.");
            return;
        }
        ApplicationManager.getApplication().executeOnPooledThread(() -> {
            try {
                T v = what.run(c);
                ui(() -> done.accept(v));
            } catch (Exception e) {
                ui(() -> failed.accept(e.getMessage() == null ? e.toString() : e.getMessage()));
            }
        });
    }

    private void list(String what) {
        if (what.equals("resources")) {
            call(c -> {
                List<JsonObject> all = new ArrayList<>(c.list("resources"));
                if (c.capability("resources")) for (JsonObject t : c.list("resourceTemplates")) {
                    t.addProperty("_template", true);
                    all.add(t);
                }
                return all;
            }, items -> replace(resources, items), err -> info.setText(err));
            return;
        }
        call(c -> c.list(what), items -> replace(what.equals("tools") ? tools : prompts, items), err -> info.setText(err));
    }

    private static void replace(DefaultListModel<JsonObject> m, List<JsonObject> items) {
        m.clear();
        items.forEach(m::addElement);
    }

    // ---------- tools, resources, prompts ----------

    /** A field of a form from a JSON Schema property: a check box, a choice, a text (JSON for objects and arrays). */
    private record Field(String name, String kind, boolean required, JComponent input) {
        Object value() {
            if (input instanceof JCheckBox b) return b.isSelected();
            if (input instanceof JComboBox<?> c) return c.isEditable() ? String.valueOf(c.getEditor().getItem()) : c.getSelectedItem();
            if (input instanceof JBScrollPane s) return ((JTextArea) s.getViewport().getView()).getText();
            return ((JTextField) input).getText();
        }
    }

    private static List<Field> form(JsonObject schema) {
        List<Field> out = new ArrayList<>();
        if (schema == null || !schema.has("properties")) return out;
        List<String> required = new ArrayList<>();
        if (schema.has("required")) schema.getAsJsonArray("required").forEach(r -> required.add(r.getAsString()));
        for (Map.Entry<String, JsonElement> p : schema.getAsJsonObject("properties").entrySet()) {
            JsonObject s = p.getValue().isJsonObject() ? p.getValue().getAsJsonObject() : new JsonObject();
            String type = s.has("type") && s.get("type").isJsonPrimitive() ? s.get("type").getAsString() : s.has("type") && s.get("type").isJsonArray() ? firstType(s.getAsJsonArray("type")) : "";
            if (type.isEmpty() && s.has("anyOf")) type = firstType(s.getAsJsonArray("anyOf"));
            List<String> options = new ArrayList<>();
            if (s.has("enum")) s.getAsJsonArray("enum").forEach(x -> options.add(x.getAsString()));
            JComponent input;
            String kind;
            if (!options.isEmpty()) {
                if (!required.contains(p.getKey())) options.add(0, "");
                input = new JComboBox<>(options.toArray(String[]::new));
                kind = "string";
            } else if (type.equals("boolean")) {
                input = new JCheckBox();
                ((JCheckBox) input).setSelected(s.has("default") && s.get("default").getAsBoolean());
                kind = "boolean";
            } else if (type.equals("number") || type.equals("integer") || type.equals("string")) {
                input = new JTextField(s.has("default") ? s.get("default").getAsString() : "", 24);
                kind = type;
            } else {
                JBTextArea a = area();
                a.setRows(3);
                a.setEditable(true);
                if (s.has("default")) a.setText(PRETTY.toJson(s.get("default")));
                input = new JBScrollPane(a);
                kind = "json";
            }
            input.setToolTipText(s.has("description") ? s.get("description").getAsString() : null);
            out.add(new Field(p.getKey(), kind, required.contains(p.getKey()), input));
        }
        return out;
    }

    private static String firstType(JsonArray a) {
        for (JsonElement x : a) {
            String t = x.isJsonPrimitive() ? x.getAsString() : x.isJsonObject() && x.getAsJsonObject().has("type") ? x.getAsJsonObject().get("type").getAsString() : "";
            if (!t.isEmpty() && !t.equals("null")) return t;
        }
        return "";
    }

    /** The arguments of a form, each converted to its kind; an empty optional field left out. Throws on a bad value. */
    private static JsonObject arguments(List<Field> fields) {
        JsonObject out = new JsonObject();
        for (Field f : fields) {
            Object v = f.value();
            if (f.kind().equals("boolean")) {
                out.addProperty(f.name(), (Boolean) v);
                continue;
            }
            String text = v == null ? "" : String.valueOf(v);
            if (text.isEmpty()) {
                if (f.required()) throw new IllegalArgumentException(f.name() + ": required");
                continue;
            }
            try {
                switch (f.kind()) {
                    case "integer" -> out.addProperty(f.name(), Long.parseLong(text.trim()));
                    case "number" -> out.addProperty(f.name(), Double.parseDouble(text.trim()));
                    case "json" -> out.add(f.name(), JsonParser.parseString(text));
                    default -> out.addProperty(f.name(), text);
                }
            } catch (Exception e) {
                throw new IllegalArgumentException(f.name() + ": not " + (f.kind().equals("json") ? "JSON" : "a " + f.kind()));
            }
        }
        return out;
    }

    private static JPanel formPanel(List<Field> fields) {
        JPanel p = new JPanel(new GridBagLayout());
        GridBagConstraints c = new GridBagConstraints();
        c.insets = new Insets(2, 0, 2, 6);
        c.anchor = GridBagConstraints.WEST;
        int row = 0;
        for (Field f : fields) {
            c.gridx = 0;
            c.gridy = row;
            c.weightx = 0;
            c.fill = GridBagConstraints.NONE;
            p.add(new JLabel(f.name() + (f.required() ? " *" : "")), c);
            c.gridx = 1;
            c.weightx = 1;
            c.fill = GridBagConstraints.HORIZONTAL;
            p.add(f.input(), c);
            row++;
        }
        return p;
    }

    /** Fields of texts whose suggestions come from `completion/complete` when the server offers it. */
    private List<Field> textFields(List<String[]> names, String refType, String refName) {
        List<Field> out = new ArrayList<>();
        McpClient c = client;
        boolean complete = c != null && c.capability("completions");
        for (String[] n : names) {
            JComponent input;
            if (complete) {
                JComboBox<String> box = new JComboBox<>();
                box.setEditable(true);
                JTextField editor = (JTextField) box.getEditor().getEditorComponent();
                editor.addKeyListener(new KeyAdapter() {
                    @Override
                    public void keyReleased(KeyEvent e) {
                        if (e.getKeyCode() == KeyEvent.VK_ENTER || e.getKeyCode() == KeyEvent.VK_ESCAPE) return;
                        String typed = editor.getText();
                        call(cl -> cl.complete(refType, refName, n[0], typed), values -> {
                            box.removeAllItems();
                            values.forEach(box::addItem);
                            editor.setText(typed);
                            if (!values.isEmpty() && editor.isFocusOwner()) box.showPopup();
                        }, err -> {});
                    }
                });
                input = box;
            } else input = new JTextField(24);
            input.setToolTipText(n[1]);
            out.add(new Field(n[0], "string", "true".equals(n[2]), input));
        }
        return out;
    }

    private void showTool(JsonObject t) {
        toolDetail.removeAll();
        if (t == null) return;
        JPanel north = new JPanel();
        north.setLayout(new BoxLayout(north, BoxLayout.Y_AXIS));
        north.add(new JLabel("<html><b>" + esc(first(t, "title", "name")) + "</b><br>" + esc(McpClient.str(t, "description")) + "</html>"));
        if (t.has("annotations")) north.add(new JLabel("annotations: " + t.get("annotations")));
        List<Field> fields = form(t.has("inputSchema") ? t.getAsJsonObject("inputSchema") : null);
        JPanel formPanel = formPanel(fields);
        JBTextArea raw = area();
        raw.setEditable(true);
        raw.setRows(5);
        JBScrollPane rawPane = new JBScrollPane(raw);
        rawPane.setVisible(false);
        JCheckBox asJson = new JCheckBox("Edit as JSON");
        asJson.addActionListener(e -> {
            if (asJson.isSelected()) {
                try {
                    raw.setText(PRETTY.toJson(arguments(fields)));
                } catch (Exception ex) {
                    raw.setText("{}");
                }
            }
            formPanel.setVisible(!asJson.isSelected());
            rawPane.setVisible(asJson.isSelected());
            toolDetail.revalidate();
        });
        JTextField meta = new JTextField();
        meta.setToolTipText("_meta (JSON, optional)");
        JButton run = new JButton("Run tool");
        JLabel problem = new JLabel();
        problem.setForeground(JBColor.RED);
        JPanel result = new JPanel(new BorderLayout());
        run.addActionListener(e -> {
            JsonObject args;
            JsonObject m = null;
            try {
                args = asJson.isSelected() ? JsonParser.parseString(raw.getText().isBlank() ? "{}" : raw.getText()).getAsJsonObject() : arguments(fields);
                if (!meta.getText().isBlank()) m = JsonParser.parseString(meta.getText()).getAsJsonObject();
            } catch (Exception ex) {
                problem.setText(ex.getMessage());
                return;
            }
            problem.setText("");
            JsonObject metaValue = m;
            long start = System.currentTimeMillis();
            call(c -> c.callTool(McpClient.str(t, "name"), args, metaValue), r -> show(result, r, System.currentTimeMillis() - start), err -> show(result, err));
        });
        north.add(formPanel);
        north.add(rawPane);
        JPanel actions = new JPanel(new FlowLayout(FlowLayout.LEFT, 4, 0));
        actions.add(run);
        actions.add(asJson);
        actions.add(new JLabel("_meta"));
        meta.setColumns(18);
        actions.add(meta);
        actions.add(problem);
        north.add(actions);
        for (Component c : north.getComponents()) ((JComponent) c).setAlignmentX(LEFT_ALIGNMENT);
        toolDetail.add(north, BorderLayout.NORTH);
        toolDetail.add(result, BorderLayout.CENTER);
        toolDetail.revalidate();
        toolDetail.repaint();
    }

    private void showResource(JsonObject r) {
        resourceDetail.removeAll();
        if (r == null) return;
        boolean template = r.has("_template");
        JPanel north = new JPanel();
        north.setLayout(new BoxLayout(north, BoxLayout.Y_AXIS));
        north.add(new JLabel("<html><b>" + esc(first(r, "title", "name")) + "</b>  <font color=gray>" + esc(first(r, "uriTemplate", "uri")) + "</font><br>" + esc(McpClient.str(r, "description")) + "</html>"));
        List<Field> fields = template
                ? textFields(McpClient.templateVariables(McpClient.str(r, "uriTemplate")).stream().map(v -> new String[]{v, v, "true"}).toList(), "ref/resource", McpClient.str(r, "uriTemplate"))
                : List.of();
        north.add(formPanel(fields));
        JPanel result = new JPanel(new BorderLayout());
        JButton read = new JButton("Read");
        read.addActionListener(e -> {
            Map<String, String> values = new LinkedHashMap<>();
            for (Field f : fields) values.put(f.name(), String.valueOf(f.value()));
            String uri = template ? McpClient.fillTemplate(McpClient.str(r, "uriTemplate"), values) : McpClient.str(r, "uri");
            long start = System.currentTimeMillis();
            call(c -> c.readResource(uri), res -> show(result, res, System.currentTimeMillis() - start), err -> show(result, err));
        });
        JPanel actions = new JPanel(new FlowLayout(FlowLayout.LEFT, 4, 0));
        actions.add(read);
        if (!template) {
            JToggleButton sub = new JToggleButton("Subscribe");
            sub.addActionListener(e -> call(c -> {
                c.subscribe(McpClient.str(r, "uri"), sub.isSelected());
                return true;
            }, ok -> sub.setText(sub.isSelected() ? "Unsubscribe" : "Subscribe"), err -> {
                sub.setSelected(!sub.isSelected());
                show(result, err);
            }));
            actions.add(sub);
        }
        north.add(actions);
        for (Component c : north.getComponents()) ((JComponent) c).setAlignmentX(LEFT_ALIGNMENT);
        resourceDetail.add(north, BorderLayout.NORTH);
        resourceDetail.add(result, BorderLayout.CENTER);
        resourceDetail.revalidate();
        resourceDetail.repaint();
    }

    private void showPrompt(JsonObject p) {
        promptDetail.removeAll();
        if (p == null) return;
        JPanel north = new JPanel();
        north.setLayout(new BoxLayout(north, BoxLayout.Y_AXIS));
        north.add(new JLabel("<html><b>" + esc(first(p, "title", "name")) + "</b><br>" + esc(McpClient.str(p, "description")) + "</html>"));
        List<String[]> names = new ArrayList<>();
        if (p.has("arguments")) for (JsonElement a : p.getAsJsonArray("arguments")) {
            JsonObject o = a.getAsJsonObject();
            names.add(new String[]{McpClient.str(o, "name"), McpClient.str(o, "description"), String.valueOf(o.has("required") && o.get("required").getAsBoolean())});
        }
        List<Field> fields = textFields(names, "ref/prompt", McpClient.str(p, "name"));
        north.add(formPanel(fields));
        JPanel result = new JPanel(new BorderLayout());
        JButton get = new JButton("Get prompt");
        JLabel problem = new JLabel();
        problem.setForeground(JBColor.RED);
        get.addActionListener(e -> {
            JsonObject args;
            try {
                args = arguments(fields);
            } catch (Exception ex) {
                problem.setText(ex.getMessage());
                return;
            }
            problem.setText("");
            long start = System.currentTimeMillis();
            call(c -> c.getPrompt(McpClient.str(p, "name"), args), r -> show(result, r, System.currentTimeMillis() - start), err -> show(result, err));
        });
        JPanel actions = new JPanel(new FlowLayout(FlowLayout.LEFT, 4, 0));
        actions.add(get);
        actions.add(problem);
        north.add(actions);
        for (Component c : north.getComponents()) ((JComponent) c).setAlignmentX(LEFT_ALIGNMENT);
        promptDetail.add(north, BorderLayout.NORTH);
        promptDetail.add(result, BorderLayout.CENTER);
        promptDetail.revalidate();
        promptDetail.repaint();
    }

    /** A result: its text blocks and JSON, its images drawn, `isError` in red, the time it took. */
    private static void show(JPanel box, JsonObject r, long ms) {
        box.removeAll();
        JPanel blocks = new JPanel();
        blocks.setLayout(new BoxLayout(blocks, BoxLayout.Y_AXIS));
        JLabel head = new JLabel("Result · " + ms + " ms" + (r.has("isError") && r.get("isError").getAsBoolean() ? " · the tool answered an error" : ""));
        if (r.has("isError") && r.get("isError").getAsBoolean()) head.setForeground(JBColor.RED);
        blocks.add(head);
        for (String key : List.of("content", "contents", "messages")) {
            if (!r.has(key)) continue;
            for (JsonElement x : r.getAsJsonArray(key)) {
                JsonObject b = x.getAsJsonObject();
                if (b.has("role")) blocks.add(new JLabel(b.get("role").getAsString() + ":"));
                JsonObject c = b.has("content") && b.get("content").isJsonObject() ? b.getAsJsonObject("content") : b;
                String type = McpClient.str(c, "type");
                String data = McpClient.str(c, "data") != null ? McpClient.str(c, "data") : McpClient.str(c, "blob");
                String mime = McpClient.str(c, "mimeType");
                if (data != null && ("image".equals(type) || (mime != null && mime.startsWith("image/")))) {
                    try {
                        blocks.add(new JLabel(new ImageIcon(Base64.getDecoder().decode(data))));
                        continue;
                    } catch (Exception ignored) {
                    }
                }
                JBTextArea a = area();
                String text = McpClient.str(c, "text");
                a.setText(text != null ? pretty(text) : PRETTY.toJson(c));
                blocks.add(a);
            }
        }
        if (r.has("structuredContent")) {
            blocks.add(new JLabel("structured content"));
            JBTextArea a = area();
            a.setText(PRETTY.toJson(r.get("structuredContent")));
            blocks.add(a);
        }
        if (blocks.getComponentCount() == 1) {
            JBTextArea a = area();
            a.setText(PRETTY.toJson(r));
            blocks.add(a);
        }
        for (Component c : blocks.getComponents()) ((JComponent) c).setAlignmentX(LEFT_ALIGNMENT);
        box.add(new JBScrollPane(blocks), BorderLayout.CENTER);
        box.revalidate();
        box.repaint();
    }

    private static void show(JPanel box, String error) {
        box.removeAll();
        JBTextArea a = area();
        a.setForeground(JBColor.RED);
        a.setText(error);
        box.add(a, BorderLayout.NORTH);
        box.revalidate();
        box.repaint();
    }

    private static String pretty(String text) {
        try {
            return PRETTY.toJson(JsonParser.parseString(text));
        } catch (Exception e) {
            return text;
        }
    }

    // ---------- what the server asks the client ----------

    private interface Ask {
        JsonObject run() throws Exception;
    }

    /** A request of the server answered by the user on the UI thread; the client's thread waits for it. */
    private JsonObject ask(Ask dialog) throws Exception {
        AtomicReference<JsonObject> out = new AtomicReference<>();
        AtomicReference<Exception> err = new AtomicReference<>();
        ApplicationManager.getApplication().invokeAndWait(() -> {
            try {
                out.set(dialog.run());
            } catch (Exception e) {
                err.set(e);
            }
        });
        if (err.get() != null) throw err.get();
        return out.get();
    }

    private JsonObject samplingDialog(JsonObject params) throws Exception {
        JPanel p = new JPanel(new BorderLayout(4, 4));
        StringBuilder sb = new StringBuilder();
        if (params.has("systemPrompt")) sb.append("system: ").append(params.get("systemPrompt").getAsString()).append("\n\n");
        if (params.has("messages")) for (JsonElement m : params.getAsJsonArray("messages")) {
            JsonObject o = m.getAsJsonObject();
            JsonObject c = o.has("content") && o.get("content").isJsonObject() ? o.getAsJsonObject("content") : new JsonObject();
            sb.append(McpClient.str(o, "role")).append(": ").append(c.has("text") ? c.get("text").getAsString() : c.toString()).append("\n");
        }
        sb.append("\nmaxTokens ").append(params.has("maxTokens") ? params.get("maxTokens") : "—");
        JBTextArea asked = area();
        asked.setText(sb.toString());
        JBTextArea reply = area();
        reply.setEditable(true);
        reply.setRows(5);
        JTextField model = new JTextField("human");
        JPanel south = new JPanel(new BorderLayout(4, 4));
        south.add(new JBScrollPane(reply), BorderLayout.CENTER);
        south.add(model, BorderLayout.SOUTH);
        p.add(new JLabel("The server asks the client's model to answer:"), BorderLayout.NORTH);
        p.add(new JBScrollPane(asked), BorderLayout.CENTER);
        p.add(south, BorderLayout.SOUTH);
        p.setPreferredSize(new Dimension(520, 360));
        int choice = JOptionPane.showOptionDialog(this, p, "MCP sampling", JOptionPane.DEFAULT_OPTION, JOptionPane.QUESTION_MESSAGE, null, new String[]{"Approve", "Reject"}, "Approve");
        if (choice != 0) throw new Exception("the user rejected the sampling request");
        JsonObject r = new JsonObject();
        r.addProperty("role", "assistant");
        r.addProperty("model", model.getText().isBlank() ? "human" : model.getText());
        r.addProperty("stopReason", "endTurn");
        JsonObject content = new JsonObject();
        content.addProperty("type", "text");
        content.addProperty("text", reply.getText());
        r.add("content", content);
        return r;
    }

    private JsonObject elicitationDialog(JsonObject params) {
        List<Field> fields = form(params.has("requestedSchema") ? params.getAsJsonObject("requestedSchema") : null);
        JPanel p = new JPanel(new BorderLayout(4, 4));
        p.add(new JLabel("<html>The server asks you:<br><b>" + esc(McpClient.str(params, "message")) + "</b></html>"), BorderLayout.NORTH);
        p.add(formPanel(fields), BorderLayout.CENTER);
        while (true) {
            int choice = JOptionPane.showOptionDialog(this, p, "MCP elicitation", JOptionPane.DEFAULT_OPTION, JOptionPane.QUESTION_MESSAGE, null, new String[]{"Accept", "Decline", "Cancel"}, "Accept");
            JsonObject r = new JsonObject();
            if (choice != 0) {
                r.addProperty("action", choice == 1 ? "decline" : "cancel");
                return r;
            }
            try {
                r.addProperty("action", "accept");
                r.add("content", arguments(fields));
                return r;
            } catch (IllegalArgumentException e) {
                JOptionPane.showMessageDialog(this, e.getMessage(), "MCP elicitation", JOptionPane.ERROR_MESSAGE);
            }
        }
    }

    // ---------- ping, roots, history, connection ----------

    private JComponent pingPanel() {
        JPanel p = new JPanel(new BorderLayout(4, 4));
        JPanel top = new JPanel(new FlowLayout(FlowLayout.LEFT, 4, 0));
        JButton ping = new JButton("Send ping");
        ping.addActionListener(e -> call(McpClient::ping, ms -> pings.append(LocalTime.now().format(TIME) + "  answered in " + ms + " ms\n"), err -> pings.append(err + "\n")));
        level.setSelectedItem("info");
        level.addActionListener(e -> call(c -> {
            c.setLogLevel(String.valueOf(level.getSelectedItem()));
            return true;
        }, ok -> pings.append("log level: " + level.getSelectedItem() + "\n"), err -> pings.append(err + "\n")));
        top.add(ping);
        top.add(new JLabel("log level"));
        top.add(level);
        p.add(top, BorderLayout.NORTH);
        p.add(new JBScrollPane(pings), BorderLayout.CENTER);
        return p;
    }

    private JComponent rootsPanel() {
        JPanel p = new JPanel(new BorderLayout(4, 4));
        p.add(new JLabel("The folders and files the client shares with the server (roots/list); a change is sent as roots/list_changed."), BorderLayout.NORTH);
        p.add(new JBScrollPane(new JBTable(roots)), BorderLayout.CENTER);
        JPanel south = new JPanel(new FlowLayout(FlowLayout.LEFT, 4, 0));
        JButton add = new JButton("+ root");
        add.addActionListener(e -> roots.addRow(new Object[]{"file:///", ""}));
        JButton apply = new JButton("Save the roots");
        apply.addActionListener(e -> call(c -> {
            c.setRoots(rootsOf());
            return true;
        }, ok -> {}, err -> info.setText(err)));
        south.add(add);
        south.add(apply);
        p.add(south, BorderLayout.SOUTH);
        return p;
    }

    private List<JsonObject> rootsOf() {
        List<JsonObject> out = new ArrayList<>();
        for (int i = 0; i < roots.getRowCount(); i++) {
            String uri = String.valueOf(roots.getValueAt(i, 0)).trim();
            if (uri.isEmpty() || "null".equals(uri)) continue;
            JsonObject r = new JsonObject();
            r.addProperty("uri", uri);
            String n = String.valueOf(roots.getValueAt(i, 1)).trim();
            if (!n.isEmpty() && !"null".equals(n)) r.addProperty("name", n);
            out.add(r);
        }
        return out;
    }

    private void log(Logged l) {
        ui(() -> {
            history.addElement(l);
            if (history.size() > LOG_MAX) history.remove(0);
            if (l.message() != null && "in".equals(l.dir()) && l.message().has("method") && !l.message().has("id")) notes.addElement(l);
        });
    }

    private JComponent logList(DefaultListModel<Logged> model) {
        JBList<Logged> list = new JBList<>(model);
        list.setCellRenderer((l, v, i, sel, focus) -> {
            JLabel c = new JLabel(v.summary());
            c.setFont(new Font(Font.MONOSPACED, Font.PLAIN, c.getFont().getSize()));
            c.setOpaque(true);
            c.setBackground(sel ? l.getSelectionBackground() : l.getBackground());
            c.setForeground(sel ? l.getSelectionForeground() : v.message() != null && v.message().has("error") ? JBColor.RED : l.getForeground());
            return c;
        });
        JBTextArea detail = area();
        list.addListSelectionListener(e -> {
            Logged v = list.getSelectedValue();
            if (v == null) return;
            detail.setText(v.message() == null ? v.text() : PRETTY.toJson(v.message()));
            if (v.message() != null && "out".equals(v.dir()) && v.message().has("method") && v.message().has("id")) {
                rMethod.setText(McpClient.str(v.message(), "method"));
                rParams.setText(v.message().has("params") ? PRETTY.toJson(v.message().get("params")) : "");
            }
        });
        OnePixelSplitter s = new OnePixelSplitter(true, 0.55f);
        s.setFirstComponent(new JBScrollPane(list));
        s.setSecondComponent(new JBScrollPane(detail));
        return s;
    }

    private JComponent historyPanel() {
        JPanel p = new JPanel(new BorderLayout(4, 4));
        JPanel replay = new JPanel(new BorderLayout(4, 4));
        JPanel row = new JPanel(new BorderLayout(4, 0));
        row.add(new JLabel("Replay: method"), BorderLayout.WEST);
        row.add(rMethod, BorderLayout.CENTER);
        JButton send = new JButton("Send");
        JButton clear = new JButton("clear");
        clear.addActionListener(e -> {
            history.clear();
            notes.clear();
        });
        JPanel buttons = new JPanel(new FlowLayout(FlowLayout.RIGHT, 4, 0));
        buttons.add(send);
        buttons.add(clear);
        row.add(buttons, BorderLayout.EAST);
        replay.add(row, BorderLayout.NORTH);
        rParams.setEditable(true);
        rParams.setRows(3);
        replay.add(new JBScrollPane(rParams), BorderLayout.CENTER);
        replay.add(new JBScrollPane(rOut), BorderLayout.SOUTH);
        rOut.setRows(4);
        send.addActionListener(e -> {
            JsonObject params;
            try {
                params = rParams.getText().isBlank() ? null : JsonParser.parseString(rParams.getText()).getAsJsonObject();
            } catch (Exception ex) {
                rOut.setText("params: not JSON: " + ex.getMessage());
                return;
            }
            call(c -> c.request(rMethod.getText().trim(), params), r -> rOut.setText(PRETTY.toJson(r)), err -> rOut.setText(err));
        });
        p.add(logList(history), BorderLayout.CENTER);
        p.add(replay, BorderLayout.SOUTH);
        return p;
    }

    private JComponent connectionPanel() {
        JPanel p = new JPanel(new GridLayout(1, 3, 10, 0));
        JPanel http = new JPanel(new BorderLayout(4, 4));
        http.add(new JLabel("Headers (Streamable HTTP and SSE)"), BorderLayout.NORTH);
        http.add(new JBScrollPane(new JBTable(headers)), BorderLayout.CENTER);
        JPanel hs = new JPanel(new BorderLayout(4, 4));
        JButton addHeader = new JButton("+ header");
        addHeader.addActionListener(e -> headers.addRow(new Object[]{"", ""}));
        hs.add(addHeader, BorderLayout.NORTH);
        hs.add(labeled("Bearer token ({{variable}} allowed)", token), BorderLayout.SOUTH);
        http.add(hs, BorderLayout.SOUTH);
        JPanel stdio = new JPanel(new BorderLayout(4, 4));
        stdio.add(new JLabel("Environment variables (stdio)"), BorderLayout.NORTH);
        stdio.add(new JBScrollPane(new JBTable(envVars)), BorderLayout.CENTER);
        JPanel ss = new JPanel(new BorderLayout(4, 4));
        JButton addVar = new JButton("+ variable");
        addVar.addActionListener(e -> envVars.addRow(new Object[]{"", ""}));
        ss.add(addVar, BorderLayout.NORTH);
        ss.add(labeled("Working folder", cwd), BorderLayout.SOUTH);
        stdio.add(ss, BorderLayout.SOUTH);
        JPanel t = new JPanel(new BorderLayout());
        t.add(labeled("Request timeout (ms, 0: none)", timeout), BorderLayout.NORTH);
        p.add(http);
        p.add(stdio);
        p.add(t);
        return p;
    }

    private static JPanel labeled(String text, JComponent c) {
        JPanel p = new JPanel(new BorderLayout(2, 2));
        p.add(new JLabel(text), BorderLayout.NORTH);
        p.add(c, BorderLayout.CENTER);
        return p;
    }

    private static JComponent split(JComponent list, JComponent detail, String button, Runnable action) {
        JPanel side = new JPanel(new BorderLayout(4, 4));
        JButton b = new JButton(button);
        b.addActionListener(e -> action.run());
        JPanel top = new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0));
        top.add(b);
        side.add(top, BorderLayout.NORTH);
        side.add(new JBScrollPane(list), BorderLayout.CENTER);
        OnePixelSplitter s = new OnePixelSplitter(false, 0.34f);
        s.setFirstComponent(side);
        s.setSecondComponent(new JBScrollPane(detail));
        return s;
    }

    private static JBTextArea area() {
        JBTextArea a = new JBTextArea();
        a.setEditable(false);
        a.setLineWrap(true);
        a.setWrapStyleWord(true);
        a.setFont(new Font(Font.MONOSPACED, Font.PLAIN, a.getFont().getSize()));
        return a;
    }

    private static String first(JsonObject o, String... keys) {
        for (String k : keys) if (McpClient.str(o, k) != null) return McpClient.str(o, k);
        return "";
    }

    private static String esc(String s) {
        return s == null ? "" : s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;");
    }
}
