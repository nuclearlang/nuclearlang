package dev.nuclearlang.editor;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.intellij.execution.ExecutionListener;
import com.intellij.execution.configurations.ConfigurationTypeUtil;
import com.intellij.execution.configurations.RunConfiguration;
import com.intellij.execution.process.ProcessEvent;
import com.intellij.execution.process.ProcessHandler;
import com.intellij.execution.process.ProcessListener;
import com.intellij.execution.runners.ExecutionUtil;
import com.intellij.execution.runners.ExecutionEnvironment;
import com.intellij.ide.trustedProjects.TrustedProjects;
import com.intellij.ide.util.PropertiesComponent;
import com.intellij.notification.Notification;
import com.intellij.notification.NotificationAction;
import com.intellij.notification.NotificationGroupManager;
import com.intellij.notification.NotificationType;
import com.intellij.openapi.actionSystem.ActionManager;
import com.intellij.openapi.actionSystem.ActionPlaces;
import com.intellij.openapi.actionSystem.AnAction;
import com.intellij.openapi.application.ApplicationManager;
import com.intellij.openapi.application.WriteAction;
import com.intellij.openapi.diagnostic.Logger;
import com.intellij.openapi.editor.Editor;
import com.intellij.openapi.fileEditor.FileEditorManager;
import com.intellij.openapi.module.Module;
import com.intellij.openapi.progress.ProgressIndicator;
import com.intellij.openapi.progress.ProgressManager;
import com.intellij.openapi.progress.Task;
import com.intellij.openapi.util.Key;
import com.intellij.openapi.module.ModuleManager;
import com.intellij.openapi.roots.ModuleRootManager;
import com.intellij.openapi.roots.OrderRootType;
import com.intellij.openapi.roots.libraries.Library;
import com.intellij.openapi.roots.libraries.LibraryTable;
import com.intellij.openapi.roots.libraries.LibraryTablesRegistrar;
import com.intellij.openapi.vfs.VfsUtilCore;
import com.intellij.util.ThrowableRunnable;
import com.intellij.openapi.vfs.VirtualFile;
import com.intellij.openapi.project.Project;
import com.intellij.openapi.project.ProjectManager;
import com.intellij.openapi.startup.ProjectActivity;
import com.intellij.openapi.vfs.LocalFileSystem;
import com.intellij.openapi.vfs.newvfs.BulkFileListener;
import com.intellij.openapi.vfs.newvfs.events.VFileContentChangeEvent;
import com.intellij.openapi.vfs.newvfs.events.VFileEvent;
import kotlin.Unit;
import kotlin.coroutines.Continuation;
import org.jetbrains.annotations.NotNull;
import org.jetbrains.annotations.Nullable;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.regex.Pattern;
import java.util.stream.Stream;

/**
 * Synapsis mobile projects (a folder whose `config.nuc` says `platform = "mobile"`) work like a
 * Flutter project: the Flutter app in `build/app` is a module of the project, so the Flutter plugin gives the
 * device selector, the `main.dart` run configuration, Run/Debug and hot reload; saving a `.nuc` transpiles the
 * project and hot reloads the running app.
 */
public final class NuclearSynapsis {
    private static final Logger LOG = Logger.getInstance(NuclearSynapsis.class);
    private static final String GROUP = "NuclearLang";
    /** The Flutter plugin's "Hot Reload All" action: it does nothing when no app is running. */
    private static final String RELOAD_ACTION = "Flutter.Toolbar.ReloadAllAction";
    private static final String RESTART_ACTION = "Flutter.Toolbar.RestartAllAction";
    /** Exit code of `nuclear build` when the `.nuc` have errors: repairing the app cannot fix them. */
    private static final int CODE_ERRORS = 2;
    // Flutter's own text (flutter_tools run_hot.dart) and a Dart compile error.
    private static final Pattern RELOAD_REJECTED = Pattern.compile("Hot reload was rejected");
    private static final Pattern RELOAD_FAILED = Pattern.compile("\\.dart:\\d+:\\d+: Error: ");
    /** The running app of the project, when the last Ctrl+S reloaded it and when it was last repaired. */
    private static final Key<ExecutionEnvironment> RUNNING = Key.create("synapsis.running");
    private static final Key<Long> RELOAD_AT = Key.create("synapsis.reloadAt");
    private static final Key<Long> REPAIRED_AT = Key.create("synapsis.repairedAt");

    private static final Pattern MOBILE = Pattern.compile("(?m)^\\s*synapsis\\([^)]*\\bplatform\\s*=\\s*\"mobile\"");
    /** The Flutter plugin's run configuration type. */
    private static final String FLUTTER_RUN = "FlutterRunConfigurationType";
    /** The project was already reopened once by the plugin: never again by itself. */
    private static final String REOPENED = "nuclear.synapsis.appReopened";

    record Info(Path root, Path app, String synapsis, Map<String, String> env) {}

    /** Exit code and output of a `nuclear` command. */
    record Outcome(int code, String out) {
        boolean ok() {
            return code == 0;
        }
    }

    private NuclearSynapsis() {}

    /** The project's mobile app: the opened folder, or a folder in it (a Nuclear workspace: app, API, web). */
    // shortcut: only the first mobile app of a workspace, by name; choose by the open file when one has two
    static @Nullable Info find(@NotNull Project project) {
        String base = project.getBasePath();
        if (base == null || !TrustedProjects.isProjectTrusted(project)) return null;
        Path root = Path.of(base);
        if (isMobile(root)) return info(root);
        try (Stream<Path> children = Files.list(root)) {
            return children.sorted().filter(NuclearSynapsis::isMobile).findFirst().map(NuclearSynapsis::info).orElse(null);
        } catch (IOException e) {
            return null;
        }
    }

    /** By its `config.nuc` and not by what a build writes: a fresh clone has no `build/` yet. */
    static boolean isMobile(@NotNull Path dir) {
        Path config = dir.resolve("config.nuc");
        try {
            return Files.isRegularFile(config) && MOBILE.matcher(Files.readString(config)).find();
        } catch (IOException e) {
            return false;
        }
    }

    private static Info info(Path root) {
        String nuclear = NuclearSettings.findInstalled("nuclear");
        return new Info(root, root.resolve("build").resolve("app"), nuclear == null ? "nuclear" : nuclear, flutterRoot(root));
    }

    /**
     * The Flutter SDK the last build found, from `build/<name>.code-workspace`. Only that variable is taken, and never
     * the command: the file comes with a cloned project and could name any program.
     */
    private static Map<String, String> flutterRoot(Path root) {
        try (Stream<Path> files = Files.list(root.resolve("build"))) {
            for (Path ws : files.filter(p -> p.toString().endsWith(".code-workspace")).toList()) {
                JsonObject settings = JsonParser.parseString(Files.readString(ws)).getAsJsonObject().getAsJsonObject("settings");
                if (settings != null && settings.has("dart.flutterSdkPath")) {
                    return Map.of("FLUTTER_ROOT", settings.get("dart.flutterSdkPath").getAsString());
                }
            }
        } catch (IOException | RuntimeException e) {
            // never built, or not readable: `nuclear` looks for Flutter by itself
        }
        return Map.of();
    }

    /** `nuclear build`, and `nuclear repair` when it failed for something else than the `.nuc` code. */
    static Outcome buildOrRepair(@NotNull Info d) {
        Outcome o = run(d, "build");
        return o.ok() || o.code() == CODE_ERRORS ? o : run(d, "repair");
    }

    /** `nuclear <args>`, one at a time. */
    static synchronized Outcome run(@NotNull Info d, String... args) {
        String command = String.join(" ", args);
        try {
            ProcessBuilder pb = new ProcessBuilder(Stream.concat(Stream.of(d.synapsis()), Stream.of(args)).toList()).directory(d.root().toFile()).redirectErrorStream(true);
            pb.environment().putAll(d.env());
            pb.environment().put("NO_COLOR", "1");
            Process p = pb.start();
            String out = new String(p.getInputStream().readAllBytes(), StandardCharsets.UTF_8);
            int code = p.waitFor();
            if (code != 0) LOG.warn("synapsis " + command + " failed:\n" + out);
            LocalFileSystem.getInstance().refreshNioFiles(
                    List.of(d.app().resolve("lib"), d.app().resolve("pubspec.yaml"), d.app().resolve(".dart_tool/nuclear_lines.json")),
                    true, true, null);
            return new Outcome(code, out);
        } catch (IOException e) {
            LOG.warn("cannot run " + d.synapsis(), e);
            return new Outcome(-1, "cannot run " + d.synapsis() + ": " + e.getMessage());
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            return new Outcome(-1, "interrupted");
        }
    }

    static void notifyError(@NotNull Project project, String title, String out) {
        NotificationGroupManager.getInstance().getNotificationGroup(GROUP).createNotification(
                title, "<pre>" + escape(tail(out)) + "</pre>", NotificationType.ERROR).notify(project);
    }

    private static String tail(String out) {
        String[] lines = out.strip().split("\n");
        return String.join("\n", java.util.Arrays.copyOfRange(lines, Math.max(0, lines.length - 15), lines.length));
    }

    private static String escape(String s) {
        return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;");
    }

    /**
     * `nuclear repair` in the background (build; pub get + build_runner from scratch; flutter clean and everything
     * again) and, if it worked, the same Run/Debug again.
     */
    // shortcut: at most one automatic repair every 5 minutes (a restart may build a new environment, so a flag on
    // it would not stop a loop); track the run configuration instead if 5 minutes turns out wrong.
    static void repairAndRestart(@NotNull Project project, @NotNull ExecutionEnvironment env, String why) {
        Info d = find(project);
        if (d == null) return;
        Long last = project.getUserData(REPAIRED_AT);
        if (last != null && System.currentTimeMillis() - last < 5 * 60_000) {
            notifyError(project, "Synapsis: " + why + " again after repairing the app",
                    "flutter clean included; see the Run console");
            return;
        }
        project.putUserData(REPAIRED_AT, System.currentTimeMillis());
        new Task.Backgroundable(project, "Synapsis: " + why + ", repairing the app", false) {
            @Override
            public void run(@NotNull ProgressIndicator indicator) {
                Outcome o = NuclearSynapsis.run(d, "repair");
                project.putUserData(REPAIRED_AT, System.currentTimeMillis());
                ApplicationManager.getApplication().invokeLater(() -> {
                    if (project.isDisposed()) return;
                    if (o.ok()) ExecutionUtil.restart(env);
                    else notifyError(project, "Synapsis: " + why + "; it still fails after flutter clean", o.out());
                });
            }
        }.queue();
    }

    private static void runAction(@NotNull Project project, String id) {
        AnAction action = ActionManager.getInstance().getAction(id);
        if (action == null || project.isDisposed()) return;
        Editor editor = FileEditorManager.getInstance(project).getSelectedTextEditor();
        ActionManager.getInstance().tryToExecute(action, null,
                editor == null ? null : editor.getContentComponent(), ActionPlaces.UNKNOWN, true);
    }

    /**
     * Run/Debug of any configuration (the Flutter plugin's `main.dart`) first runs `nuclear build`, so the app
     * gets the packages, assets and native splash its `.nuc` files need before Gradle or Xcode compile it. It
     * takes milliseconds when nothing changed. Only when something fails (the build, the launch or a hot reload)
     * it runs `nuclear repair` and the same Run/Debug again.
     */
    public static final class BeforeRun implements ExecutionListener {
        private final Project project;

        public BeforeRun(@NotNull Project project) {
            this.project = project;
        }

        /** A run of the app by the Flutter plugin: a test or a Gradle task is not repaired, a device builds by itself. */
        private static boolean isFlutterRun(@NotNull ExecutionEnvironment env) {
            return env.getRunProfile() instanceof RunConfiguration c && FLUTTER_RUN.equals(c.getType().getId());
        }

        @Override
        public void processStartScheduled(@NotNull String executorId, @NotNull ExecutionEnvironment env) {
            Info d = isFlutterRun(env) ? find(project) : null;
            if (d == null) return;
            Outcome[] result = {null};
            Runnable task = () -> result[0] = buildOrRepair(d);
            if (ApplicationManager.getApplication().isDispatchThread()) {
                ProgressManager.getInstance().runProcessWithProgressSynchronously(task, "nuclear build", false, project);
            } else {
                task.run();
            }
            if (!result[0].ok()) notifyError(project, "nuclear build failed", result[0].out());
        }

        @Override
        public void processStarted(@NotNull String executorId, @NotNull ExecutionEnvironment env, @NotNull ProcessHandler handler) {
            if (!isFlutterRun(env) || find(project) == null) return;
            project.putUserData(RUNNING, env);
            NuclearDebug.OutputErrors errors = new NuclearDebug.OutputErrors(project);
            handler.addProcessListener(new ProcessListener() {
                @Override
                public void onTextAvailable(@NotNull ProcessEvent event, @NotNull Key outputType) {
                    errors.feed(event.getText());
                    NuclearReload.heard(project, event.getText());
                    // only right after a reload of Ctrl+S: a compile error during the launch ends the process
                    Long at = project.getUserData(RELOAD_AT);
                    if (at == null || System.currentTimeMillis() - at > 30_000) return;
                    String text = event.getText();
                    boolean rejected = RELOAD_REJECTED.matcher(text).find();
                    if (!rejected && !RELOAD_FAILED.matcher(text).find()) return;
                    project.putUserData(RELOAD_AT, null);
                    // a reload the VM cannot apply needs a restart; a compile error after a clean transpile means
                    // stale generated code or packages
                    if (rejected) ApplicationManager.getApplication().invokeLater(() -> runAction(project, RESTART_ACTION));
                    else {
                        NuclearReload.failed(project, "the app does not compile");
                        repairAndRestart(project, env, "hot reload failed");
                    }
                }
            });
        }

        /** Ended with an error and not stopped by the user: the launch failed (Gradle, Xcode, pub, stale build). */
        @Override
        public void processTerminated(@NotNull String executorId, @NotNull ExecutionEnvironment env,
                @NotNull ProcessHandler handler, int exitCode) {
            if (project.getUserData(RUNNING) == env) project.putUserData(RUNNING, null);
            if (exitCode == 0 || Boolean.TRUE.equals(handler.getUserData(ProcessHandler.TERMINATION_REQUESTED))) return;
            if (isFlutterRun(env) && find(project) != null) repairAndRestart(project, env, "the app did not start");
        }
    }

    /** On open: transpile, and make the Flutter app a module (once; the Flutter plugin sets it up as the project opens). */
    public static final class Startup implements ProjectActivity {
        @Override
        public Object execute(@NotNull Project project, @NotNull Continuation<? super Unit> continuation) {
            Info d = find(project);
            if (d == null) return Unit.INSTANCE;
            // the first build takes most of a minute (packages): it is seen in the status bar
            new Task.Backgroundable(project, "Synapsis: preparing " + d.root().getFileName(), false) {
                @Override
                public void run(@NotNull ProgressIndicator indicator) {
                    prepare(project, d);
                }
            }.queue();
            return Unit.INSTANCE;
        }

        private static void prepare(Project project, Info d) {
            NuclearDevice.ensureConfiguration(project, d);
            Outcome built = NuclearSynapsis.run(d, "build");
            if (!built.ok()) notifyError(project, "nuclear build failed", built.out());
            if (!Files.isDirectory(d.app())) return;
            if (ConfigurationTypeUtil.findConfigurationType(FLUTTER_RUN) == null) {
                NotificationGroupManager.getInstance().getNotificationGroup(GROUP).createNotification("Synapsis",
                        "Install the Flutter plugin (Settings > Plugins) to run the app on a phone or an emulator. "
                                + "A Synapsis device runs without it.", NotificationType.WARNING).notify(project);
                return;
            }
            NuclearDebug.syncLater(project);
            boolean changed = false;
            try {
                // A project the IDE knew opens from a cache, and seconds later the IDE reads .idea again and drops what is
                // not saved there; until then a save writes nothing. So: add, save, and again until it is in the files.
                for (int i = 0; ; i++) {
                    boolean added = addDartSdk(project, d.root());
                    added |= addModule(project, d.app());
                    changed |= added;
                    if (!changed || !added && isSaved(d, project)) break;
                    if (i == 60) throw new IOException("the IDE does not save the project's modules in .idea");
                    ApplicationManager.getApplication().invokeAndWait(project::save);
                    Thread.sleep(500);
                }
            } catch (IOException | RuntimeException e) {
                LOG.warn("cannot prepare the Flutter app", e);
                notifyError(project, "Synapsis: the app is not ready to run", String.valueOf(e.getMessage()));
                return;
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                return;
            }
            if (!changed) return;
            PropertiesComponent state = PropertiesComponent.getInstance(project);
            if (!state.getBoolean(REOPENED)) {
                state.setValue(REOPENED, true);
                ApplicationManager.getApplication().invokeLater(() -> {
                    if (project.isDisposed()) return;
                    // a reopen reads the modules from .idea again: what is not saved there is lost
                    project.save();
                    ProjectManager.getInstance().reloadProject(project);
                });
                return;
            }
            Notification n = NotificationGroupManager.getInstance().getNotificationGroup(GROUP).createNotification(
                    "Synapsis",
                    "The Flutter app is now part of the project. Reopen it to enable devices, Run and hot reload.",
                    NotificationType.INFORMATION);
            n.addAction(NotificationAction.createSimpleExpiring("Reopen Project",
                    () -> {
                        project.save();
                        ProjectManager.getInstance().reloadProject(project);
                    }));
            n.notify(project);
        }

        /** Whether the app's module is in the files of `.idea`, which is what a reopened project starts from. */
        private static boolean isSaved(Info d, Project project) throws IOException {
            Path modules = Path.of(project.getBasePath(), ".idea", "modules.xml");
            return Files.isRegularFile(modules) && Files.readString(modules).contains(iml(d.app()).getFileName().toString());
        }

        /**
         * The project library "Dart SDK", the one the Dart plugin looks for by its name and its `lib/core`. The Flutter
         * plugin would guess it only after it has already looked for devices, and Run would stay disabled.
         */
        private static boolean addDartSdk(Project project, Path root) throws IOException {
            String flutter = flutterRoot(root).get("FLUTTER_ROOT");
            LibraryTable table = LibraryTablesRegistrar.getInstance().getLibraryTable(project);
            if (flutter == null || table.getLibraryByName("Dart SDK") != null) return false;
            Path lib = Path.of(flutter, "bin", "cache", "dart-sdk", "lib");
            if (!Files.isDirectory(lib.resolve("core"))) return false;
            List<Path> folders;
            try (Stream<Path> files = Files.list(lib)) {
                folders = files.filter(p -> Files.isDirectory(p) && !p.getFileName().toString().startsWith("_")).sorted().toList();
            }
            write(() -> {
                Library.ModifiableModel sdk = table.createLibrary("Dart SDK").getModifiableModel();
                for (Path p : folders) sdk.addRoot(VfsUtilCore.pathToUrl(p.toString().replace('\\', '/')), OrderRootType.CLASSES);
                sdk.commit();
            });
            return true;
        }

        private static boolean addModule(Project project, Path app) throws IOException {
            ModuleManager modules = ModuleManager.getInstance(project);
            for (Module m : modules.getModules()) {
                for (VirtualFile content : ModuleRootManager.getInstance(m).getContentRoots()) {
                    if (app.equals(Path.of(content.getPath()))) return false;
                }
            }
            Path iml = iml(app);
            write(() -> modules.loadModule(iml));
            return true;
        }

        /**
         * The app's module file: flutter create writes <name>.iml in the app; a copy with another name avoids clashing with
         * the project's own module, which usually has the same name.
         */
        private static Path iml(Path app) throws IOException {
            try (Stream<Path> files = Files.list(app)) {
                Path original = files.filter(p -> p.toString().endsWith(".iml")).findFirst().orElse(null);
                if (original == null) throw new IOException("no .iml in " + app + ": run `nuclear repair`");
                String name = original.getFileName().toString().replace(".iml", "").replace("_flutter_app", "");
                Path iml = app.resolve(name + "_flutter_app.iml");
                if (!Files.exists(iml)) Files.copy(original, iml);
                return iml;
            }
        }

        private static void write(ThrowableRunnable<Exception> action) {
            ApplicationManager.getApplication().invokeAndWait(() -> WriteAction.run(() -> {
                try {
                    action.run();
                } catch (Exception e) {
                    throw new IllegalStateException(e);
                }
            }));
        }
    }

    /** Saving a `.nuc` of the project (Ctrl+S) transpiles it and hot reloads the running app. */
    public static final class OnSave implements BulkFileListener {
        private final Project project;

        public OnSave(@NotNull Project project) {
            this.project = project;
        }

        @Override
        public void after(@NotNull List<? extends @NotNull VFileEvent> events) {
            Info d = null;
            boolean byUser = false;
            for (VFileEvent e : events) {
                if (!(e instanceof VFileContentChangeEvent) || !e.getPath().endsWith(".nuc")) continue;
                d = find(project);
                if (d == null) return;
                Path p = Path.of(e.getPath());
                if (p.startsWith(d.root()) && !p.startsWith(d.root().resolve("build"))) {
                    byUser = e.isFromSave() && NuclearReload.isSavedByUser();
                    break;
                }
                d = null;
            }
            if (d == null) return;
            Info info = d;
            boolean savedByUser = byUser;
            long began = System.nanoTime();
            ApplicationManager.getApplication().executeOnPooledThread(() -> {
                NuclearReload.say(project, "transpiling…", null);
                Outcome o = run(info, "build");
                ExecutionEnvironment running = project.getUserData(RUNNING);
                if (!o.ok()) {
                    if (o.code() == CODE_ERRORS) {
                        NuclearReload.sayErrors(project, info.root(), o.out(), savedByUser);
                        return;
                    }
                    NuclearReload.failed(project, "the build failed");
                    if (running != null) repairAndRestart(project, running, "the build failed");
                    else notifyError(project, "nuclear build failed", o.out());
                    return;
                }
                project.putUserData(RELOAD_AT, System.currentTimeMillis());
                // before asking: a device answers in milliseconds
                if (running != null || NuclearDevice.isRunning(project)) NuclearReload.await(project, began);
                else NuclearReload.sayTranspiled(project, began);
                NuclearDevice.reload(project);
                ApplicationManager.getApplication().invokeLater(() -> runAction(project, RELOAD_ACTION));
            });
        }
    }
}
