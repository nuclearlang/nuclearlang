package dev.nuclearlang.editor;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;

/** What the plugin reads from the command line and from a project; `build.sh` runs it. */
public final class Check {
    public static void main(String[] args) throws Exception {
        assert mobile("// a comment\nsynapsis(platform = \"mobile\", dialect = \"flutter\")\napp(name = \"a\")");
        assert mobile("synapsis(\n  dialect = \"flutter\",\n  platform = \"mobile\",\n)");
        assert !mobile("synapsis(platform = \"backend\", dialect = \"fastapi\")");
        assert !mobile("// synapsis(platform = \"mobile\")\nsynapsis(platform = \"web\", dialect = \"react\")");
        assert !NuclearSynapsis.isMobile(Path.of("no-such-folder"));
        assert NuclearDevice.presets("no Synapsis device is running\n\ndevices:\n  pixel7           Pixel 7 (412×915)\n"
                + "  galaxya51        Samsung Galaxy A51/71 (412×914)\n").equals(List.of("pixel7", "galaxya51"));
        // the last one names no place; the warning is not counted
        assert NuclearReload.errors("warning[N0229]: w\n  --> a.nuc:1:1\n\nerror[N0008]: unclosed '(': missing ')'\n --> components/home/home_screen.nuc:4:13\n  |\n"
                + "4 |     Scaffold(\n\nerror[N0013]: expected ')'\n  --> b.nuc:12:1\n\nerror[N0226]: changed\n")
                .equals(new NuclearReload.Errors(3, "components/home/home_screen.nuc", 4, 13));
        assert NuclearReload.errors("error[N0226]: changed\n").equals(new NuclearReload.Errors(1, null, 0, 0));
        assert "Reloaded".equals(NuclearReload.done("Reloaded 1 of 2186 libraries in 89ms (compile: 16 ms)."));
        assert "Reloaded".equals(NuclearReload.done("Reloaded application in 1,148ms."));
        assert "Restarted".equals(NuclearReload.done("Restarted application in 1.2s."));
        assert NuclearReload.done("Performing hot reload...") == null;
    }

    private static boolean mobile(String config) throws Exception {
        Path dir = Files.createTempDirectory("nuclear-check");
        Path file = dir.resolve("config.nuc");
        try {
            Files.writeString(file, config);
            return NuclearSynapsis.isMobile(dir);
        } finally {
            Files.deleteIfExists(file);
            Files.delete(dir);
        }
    }
}
