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
