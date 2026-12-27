package dev.nuclearlang.editor;

import com.intellij.ide.util.PropertiesComponent;
import com.intellij.openapi.application.PathManager;

import java.io.File;
import java.nio.file.Files;
import java.nio.file.Path;

/** Application-wide settings of the plugin and the files it ships (server binary, dialects, TextMate bundle). */
public final class NuclearSettings {
    private static final String DIALECT = "nuclear.dialect";
    private static final String SERVER_PATH = "nuclear.server.path";
    private static final String FOLLOW = "nuclear.debug.followInNuclear";
    private static final String EXPLAIN = "nuclear.debug.explainErrors";
    private static final String EXPERIMENTAL = "nuclear.experimental";

    private NuclearSettings() {}

    public static String dialect() {
        return PropertiesComponent.getInstance().getValue(DIALECT, "flutter");
    }

    public static void setDialect(String value) {
        PropertiesComponent.getInstance().setValue(DIALECT, value, "flutter");
    }

    public static String serverPath() {
        return PropertiesComponent.getInstance().getValue(SERVER_PATH, "");
    }

    public static void setServerPath(String value) {
        PropertiesComponent.getInstance().setValue(SERVER_PATH, value, "");
    }

    /** When a Synapsis app pauses, show and highlight the `.nuc` line of the paused code. */
    public static boolean followInNuclear() {
        return PropertiesComponent.getInstance().getBoolean(FOLLOW, true);
    }

    public static void setFollowInNuclear(boolean value) {
        PropertiesComponent.getInstance().setValue(FOLLOW, value, true);
    }

    /** Mark Dart run-time errors at their `.nuc` line and explain them in the "Nuclear Error" tool window. */
    public static boolean explainErrors() {
        return PropertiesComponent.getInstance().getBoolean(EXPLAIN, true);
    }

    public static void setExplainErrors(boolean value) {
        PropertiesComponent.getInstance().setValue(EXPLAIN, value, true);
    }

    /** Nuclear Builder is experimental: its tool window and its action only when this is on (off by default). */
    public static boolean experimental() {
        return PropertiesComponent.getInstance().getBoolean(EXPERIMENTAL, false);
    }

    public static void setExperimental(boolean value) {
        PropertiesComponent.getInstance().setValue(EXPERIMENTAL, value, false);
    }

    /** Root directory of the installed plugin. */
    public static Path pluginPath() {
        // <plugin>/lib/nuclearlang.jar
        String jar = PathManager.getJarPathForClass(NuclearSettings.class);
        return jar == null ? null : Path.of(jar).getParent().getParent();
    }

    /**
     * The nuclear-lsp binary: setting → the installer's (this system's own build) → PATH → bundled with the plugin.
     * The bundled one may be another system's build, so it is the last resort.
     */
    public static String findServer() {
        String configured = serverPath();
        if (!configured.isBlank()) {
            return configured;
        }
        String installed = findInstalled("nuclear-lsp");
        if (installed != null) return installed;
        String exe = System.getProperty("os.name").toLowerCase().contains("win") ? "nuclear-lsp.exe" : "nuclear-lsp";
        Path root = pluginPath();
        // the plugin has one zip for every system and bundles the server of Linux x86_64
        boolean ours = System.getProperty("os.name").equals("Linux") && System.getProperty("os.arch").equals("amd64");
        if (root != null && ours) {
            Path bundled = root.resolve("server").resolve(exe);
            if (Files.isRegularFile(bundled)) {
                bundled.toFile().setExecutable(true);
                return bundled.toString();
            }
        }
        return null;
    }

    /** A program of NuclearLang: the installer's, then the PATH (a desktop's PATH may not have the installer's folder). */
    static String findInstalled(String name) {
        boolean windows = System.getProperty("os.name").toLowerCase().contains("win");
        String exe = windows ? name + ".exe" : name;
        String install = System.getenv("NUCLEAR_INSTALL");
        if (install == null || install.isBlank()) {
            String local = System.getenv("LOCALAPPDATA");
            install = windows && local != null ? Path.of(local, "nuclearlang").toString()
                : Path.of(System.getProperty("user.home"), ".local", "share", "nuclearlang").toString();
        }
        Path installed = Path.of(install, "bin", exe);
        if (Files.isExecutable(installed)) {
            return installed.toString();
        }
        String path = System.getenv("PATH");
        if (path != null) {
            for (String dir : path.split(File.pathSeparator)) {
                Path candidate = Path.of(dir, exe);
                if (Files.isExecutable(candidate)) {
                    return candidate.toString();
                }
            }
        }
        return null;
    }
}
