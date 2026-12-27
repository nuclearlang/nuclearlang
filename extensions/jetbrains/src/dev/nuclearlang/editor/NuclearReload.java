package dev.nuclearlang.editor;

import com.intellij.openapi.actionSystem.ActionManager;
import com.intellij.openapi.actionSystem.AnAction;
import com.intellij.openapi.actionSystem.AnActionEvent;
import com.intellij.openapi.actionSystem.ex.AnActionListener;
import com.intellij.openapi.application.ApplicationManager;
import com.intellij.openapi.fileEditor.FileDocumentManager;
import com.intellij.openapi.fileEditor.OpenFileDescriptor;
import com.intellij.openapi.project.Project;
import com.intellij.openapi.util.Key;
import com.intellij.openapi.vfs.LocalFileSystem;
import com.intellij.openapi.vfs.VirtualFile;
import com.intellij.openapi.wm.StatusBar;
import com.intellij.openapi.wm.StatusBarWidget;
import com.intellij.openapi.wm.StatusBarWidgetFactory;
import com.intellij.openapi.wm.WindowManager;
import com.intellij.util.Consumer;
import com.intellij.util.concurrency.AppExecutorUtil;
import org.jetbrains.annotations.NotNull;
import org.jetbrains.annotations.Nullable;

import java.awt.Component;
import java.awt.event.MouseEvent;
import java.nio.file.Path;
import java.util.Locale;
import java.util.concurrent.TimeUnit;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** What the last save of a `.nuc` did, always said in the status bar: transpiling, reloaded, or not reloaded and why. */
public final class NuclearReload {
    private static final String ID = "NuclearReload";
    private static final Pattern ERROR = Pattern.compile("(?m)^error\\[\\w+]: .*(?:\\R *--> (.+):(\\d+):(\\d+) *$)?");
    /** Flutter's answer, in the console of `flutter run` and of the Flutter plugin. */
    private static final Pattern DONE = Pattern.compile("(Reloaded|Restarted) .*\\bin [\\d.,]+ ?m?s");
    private static final long ANSWER_SECONDS = 30;

    private static final Key<State> STATE = Key.create("synapsis.reloadState");
    /** When the save that waits for Flutter's answer began (nanoTime). */
    private static final Key<Long> WAITING = Key.create("synapsis.reloadWaiting");
    private static volatile long savedByUser;

    /** The errors a build printed: how many, and where the first one is (null: it names no place). */
    record Errors(int count, @Nullable String file, int line, int column) {}

    private record State(String text, @Nullable String tooltip, @Nullable Path root, @Nullable Errors errors) {}

    private NuclearReload() {}

    static Errors errors(String out) {
        Matcher m = ERROR.matcher(out);
        Errors first = null;
        int count = 0;
        while (m.find()) {
            count++;
            if (first == null && m.group(1) != null) {
                first = new Errors(0, m.group(1), Integer.parseInt(m.group(2)), Integer.parseInt(m.group(3)));
            }
        }
        return first == null ? new Errors(count, null, 0, 0) : new Errors(count, first.file(), first.line(), first.column());
    }

    static @Nullable String done(String console) {
        Matcher m = DONE.matcher(console);
        return m.find() ? m.group(1) : null;
    }

    /** The user asked for this save (Ctrl+S); an autosave (the focus lost, an idle IDE) must not move the caret. */
    static boolean isSavedByUser() {
        return System.currentTimeMillis() - savedByUser < 1000;
    }

    static void say(@NotNull Project project, String text, @Nullable String tooltip) {
        show(project, new State("Nuclear: " + text, tooltip, null, null));
    }

    static void sayErrors(@NotNull Project project, Path root, String out, boolean savedByUser) {
        project.putUserData(WAITING, null);
        Errors e = errors(out);
        State s = new State("Nuclear: not reloaded, " + (e.count() == 1 ? "1 error" : e.count() + " errors"),
                "Click to go to the first error", root, e);
        show(project, s);
        // the user who types again already left this save behind
        if (savedByUser) ApplicationManager.getApplication().invokeLater(() -> {
            if (!project.isDisposed() && FileDocumentManager.getInstance().getUnsavedDocuments().length == 0) go(project, s);
        });
    }

    static void sayTranspiled(@NotNull Project project, long began) {
        project.putUserData(WAITING, null);
        say(project, "transpiled in " + seconds(began), "No app is running");
    }

    /** The reload was asked for: Flutter's answer is said by {@link #heard}. */
    static void await(@NotNull Project project, long began) {
        project.putUserData(WAITING, began);
        say(project, "reloading…", null);
        AppExecutorUtil.getAppScheduledExecutorService().schedule(() -> {
            if (!project.isDisposed() && Long.valueOf(began).equals(project.getUserData(WAITING))) failed(project, "the app did not answer");
        }, ANSWER_SECONDS, TimeUnit.SECONDS);
    }

    static void failed(@NotNull Project project, String why) {
        project.putUserData(WAITING, null);
        say(project, "not reloaded, " + why, "See the Run console");
    }

    /** A text of the running app's console. */
    static void heard(@NotNull Project project, String console) {
        Long began = project.getUserData(WAITING);
        String done = began == null ? null : done(console);
        if (done == null) return;
        project.putUserData(WAITING, null);
        say(project, done.toLowerCase(Locale.ROOT) + " in " + seconds(began), "From the save to the app");
    }

    private static String seconds(long began) {
        return String.format(Locale.ROOT, "%.1f s", (System.nanoTime() - began) / 1e9);
    }

    private static void show(Project project, State state) {
        project.putUserData(STATE, state);
        ApplicationManager.getApplication().invokeLater(() -> {
            StatusBar bar = project.isDisposed() ? null : WindowManager.getInstance().getStatusBar(project);
            if (bar != null) bar.updateWidget(ID);
        });
    }

    private static void go(Project project, State s) {
        if (s.errors() == null || s.errors().file() == null) return;
        VirtualFile file = LocalFileSystem.getInstance().findFileByNioFile(s.root().resolve(s.errors().file()));
        if (file != null) new OpenFileDescriptor(project, file, s.errors().line() - 1, s.errors().column() - 1).navigate(true);
    }

    public static final class SaveListener implements AnActionListener {
        @Override
        public void beforeActionPerformed(@NotNull AnAction action, @NotNull AnActionEvent event) {
            String id = ActionManager.getInstance().getId(action);
            if ("SaveAll".equals(id) || "SaveDocument".equals(id)) savedByUser = System.currentTimeMillis();
        }
    }

    public static final class WidgetFactory implements StatusBarWidgetFactory {
        @Override
        public @NotNull String getId() {
            return ID;
        }

        @Override
        public @NotNull String getDisplayName() {
            return "Nuclear Hot Reload";
        }

        @Override
        public @NotNull StatusBarWidget createWidget(@NotNull Project project) {
            return new Widget(project);
        }
    }

    private record Widget(Project project) implements StatusBarWidget, StatusBarWidget.TextPresentation {
        @Override
        public @NotNull String ID() {
            return ID;
        }

        @Override
        public @NotNull WidgetPresentation getPresentation() {
            return this;
        }

        @Override
        public @NotNull String getText() {
            State s = project.getUserData(STATE);
            return s == null ? "" : s.text();
        }

        @Override
        public @Nullable String getTooltipText() {
            State s = project.getUserData(STATE);
            return s == null ? null : s.tooltip();
        }

        @Override
        public float getAlignment() {
            return Component.CENTER_ALIGNMENT;
        }

        @Override
        public @NotNull Consumer<MouseEvent> getClickConsumer() {
            return e -> {
                State s = project.getUserData(STATE);
                if (s != null) go(project, s);
            };
        }
    }
}
