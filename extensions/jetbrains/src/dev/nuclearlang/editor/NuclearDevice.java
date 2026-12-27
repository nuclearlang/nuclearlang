package dev.nuclearlang.editor;

import com.intellij.execution.ExecutionException;
import com.intellij.execution.Executor;
import com.intellij.execution.RunManager;
import com.intellij.execution.RunnerAndConfigurationSettings;
import com.intellij.execution.configurations.CommandLineState;
import com.intellij.execution.configurations.ConfigurationFactory;
import com.intellij.execution.configurations.ConfigurationTypeBase;
import com.intellij.execution.configurations.ConfigurationTypeUtil;
import com.intellij.execution.configurations.PtyCommandLine;
import com.intellij.execution.configurations.RunConfiguration;
import com.intellij.execution.configurations.RunConfigurationBase;
import com.intellij.execution.configurations.RunProfileState;
import com.intellij.execution.configurations.RuntimeConfigurationError;
import com.intellij.execution.process.KillableColoredProcessHandler;
import com.intellij.execution.process.ProcessEvent;
import com.intellij.execution.process.ProcessHandler;
import com.intellij.execution.process.ProcessListener;
import com.intellij.execution.process.ProcessTerminatedListener;
import com.intellij.execution.runners.ExecutionEnvironment;
import com.intellij.execution.ExecutionManager;
import com.intellij.openapi.application.ApplicationManager;
import com.intellij.openapi.options.SettingsEditor;
import com.intellij.openapi.project.Project;
import com.intellij.openapi.util.IconLoader;
import com.intellij.openapi.util.Key;
import com.intellij.ui.components.JBCheckBox;
import com.intellij.util.ui.FormBuilder;
import org.jdom.Element;
import org.jetbrains.annotations.NotNull;

import javax.swing.JComboBox;
import javax.swing.JComponent;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Stream;

/**
 * The run configuration "Synapsis Device": `nuclear device <preset>`, the app in a window with the size and touch of a
 * phone or a tablet, with no emulator, no phone and no Flutter plugin.
 */
public final class NuclearDevice {
    private static final String DEFAULT = "pixel7";
    /** A line of `nuclear device list`: `  pixel7           Pixel 7 (412×915)`. */
    private static final Pattern PRESET = Pattern.compile("(?m)^  (\\w+) {2,}\\S.*\\(\\d+×\\d+\\)\\s*$");
    private static final Key<Boolean> DEVICE = Key.create("synapsis.device");

    private NuclearDevice() {}

    static List<String> presets(String list) {
        List<String> ids = new ArrayList<>();
        Matcher m = PRESET.matcher(list);
        while (m.find()) ids.add(m.group(1));
        return ids;
    }

    /** A mobile project always has something to run: a device is added when it has none. */
    static void ensureConfiguration(@NotNull Project project, @NotNull NuclearSynapsis.Info d) {
        ApplicationManager.getApplication().invokeLater(() -> {
            if (project.isDisposed()) return;
            RunManager runs = RunManager.getInstance(project);
            Type type = ConfigurationTypeUtil.findConfigurationType(Type.class);
            if (!runs.getConfigurationsList(type).isEmpty()) return;
            RunnerAndConfigurationSettings s =
                    runs.createConfiguration(d.root().getFileName() + " (Synapsis device)", type.getConfigurationFactories()[0]);
            runs.addConfiguration(s);
            if (runs.getSelectedConfiguration() == null) runs.setSelectedConfiguration(s);
        });
    }

    private static List<ProcessHandler> running(@NotNull Project project) {
        return Stream.of(ExecutionManager.getInstance(project).getRunningProcesses())
                .filter(h -> h.getUserData(DEVICE) != null && !h.isProcessTerminated() && h.getProcessInput() != null).toList();
    }

    static boolean isRunning(@NotNull Project project) {
        return !running(project).isEmpty();
    }

    /** Hot reload of every running device: `r`, the key `flutter run` reads in its terminal. */
    static void reload(@NotNull Project project) {
        for (ProcessHandler h : running(project)) {
            OutputStream in = h.getProcessInput();
            try {
                in.write("r".getBytes(StandardCharsets.UTF_8));
                in.flush();
            } catch (IOException e) {
                // it ended meanwhile
            }
        }
    }

    public static final class Type extends ConfigurationTypeBase {
        public Type() {
            super("NuclearSynapsisDevice", "Synapsis Device", "Runs a mobile app in a Synapsis device, without an emulator",
                    IconLoader.getIcon("/icons/nuc.svg", NuclearDevice.class));
            addFactory(new ConfigurationFactory(this) {
                @Override
                public @NotNull String getId() {
                    return "NuclearSynapsisDevice";
                }

                @Override
                public @NotNull RunConfiguration createTemplateConfiguration(@NotNull Project project) {
                    return new Config(project, this);
                }
            });
        }
    }

    public static final class Config extends RunConfigurationBase<Element> {
        private String device = DEFAULT;
        private boolean landscape;

        Config(Project project, ConfigurationFactory factory) {
            super(project, factory, "Synapsis Device");
        }

        @Override
        public void readExternal(@NotNull Element e) {
            super.readExternal(e);
            device = e.getAttributeValue("device", DEFAULT);
            landscape = Boolean.parseBoolean(e.getAttributeValue("landscape"));
        }

        @Override
        public void writeExternal(@NotNull Element e) {
            super.writeExternal(e);
            e.setAttribute("device", device);
            e.setAttribute("landscape", String.valueOf(landscape));
        }

        @Override
        public void checkConfiguration() throws RuntimeConfigurationError {
            if (NuclearSynapsis.find(getProject()) == null) {
                throw new RuntimeConfigurationError("No Synapsis mobile project here (config.nuc with platform = \"mobile\")");
            }
            if (!device.matches("\\w+")) throw new RuntimeConfigurationError("Choose a device");
        }

        @Override
        public @NotNull SettingsEditor<? extends RunConfiguration> getConfigurationEditor() {
            return new Editor(getProject());
        }

        @Override
        public @NotNull RunProfileState getState(@NotNull Executor executor, @NotNull ExecutionEnvironment env) {
            return new CommandLineState(env) {
                @Override
                protected @NotNull ProcessHandler startProcess() throws ExecutionException {
                    NuclearSynapsis.Info d = NuclearSynapsis.find(getProject());
                    if (d == null) throw new ExecutionException("No Synapsis mobile project in " + getProject().getName());
                    // a terminal: `flutter run` reads its keys (r, R, q) only in one
                    PtyCommandLine cmd = new PtyCommandLine();
                    cmd.withExePath(d.synapsis()).withParameters("device", device).withWorkDirectory(d.root().toFile())
                            .withEnvironment(d.env()).withCharset(StandardCharsets.UTF_8);
                    if (landscape) cmd.addParameter("--landscape");
                    KillableColoredProcessHandler h = new KillableColoredProcessHandler(cmd);
                    h.putUserData(DEVICE, true);
                    h.addProcessListener(new ProcessListener() {
                        @Override
                        public void onTextAvailable(@NotNull ProcessEvent event, @NotNull Key outputType) {
                            NuclearReload.heard(getProject(), event.getText());
                        }
                    });
                    ProcessTerminatedListener.attach(h);
                    return h;
                }
            };
        }
    }

    private static final class Editor extends SettingsEditor<Config> {
        private final JComboBox<String> device = new JComboBox<>();
        private final JBCheckBox landscape = new JBCheckBox("Landscape");

        Editor(Project project) {
            device.setEditable(true);
            ApplicationManager.getApplication().executeOnPooledThread(() -> {
                NuclearSynapsis.Info d = NuclearSynapsis.find(project);
                if (d == null) return;
                List<String> ids = presets(NuclearSynapsis.run(d, "device", "list").out());
                ApplicationManager.getApplication().invokeLater(() -> {
                    Object chosen = device.getEditor().getItem();
                    ids.forEach(device::addItem);
                    device.setSelectedItem(chosen);
                }, com.intellij.openapi.application.ModalityState.any());
            });
        }

        @Override
        protected void resetEditorFrom(@NotNull Config c) {
            device.setSelectedItem(c.device);
            landscape.setSelected(c.landscape);
        }

        @Override
        protected void applyEditorTo(@NotNull Config c) {
            c.device = String.valueOf(device.getEditor().getItem()).strip();
            c.landscape = landscape.isSelected();
        }

        @Override
        protected @NotNull JComponent createEditor() {
            return FormBuilder.createFormBuilder().addLabeledComponent("Device:", device).addComponent(landscape).getPanel();
        }
    }
}
