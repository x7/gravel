import java.util.Objects;
import org.bukkit.Bukkit;
import org.bukkit.command.CommandSender;
import org.bukkit.plugin.Plugin;

abstract class Checks {
    protected final Plugin plugin;
    private CommandSender sender;
    private int failed;

    Checks(Plugin plugin) {
        this.plugin = plugin;
    }

    interface Step {
        void run() throws Exception;
    }

    abstract void all() throws Exception;

    void run(CommandSender sender) {
        this.sender = sender;
        step("everything", this::all);
        say("probe done, " + failed + " failed");
    }

    protected void step(String name, Step step) {
        try {
            step.run();
            say("probe ok " + name);
        }
        catch(Throwable problem) {
            failed++;
            say("probe FAIL " + name + ": " + problem);
            StackTraceElement[] trace = problem.getStackTrace();
            for(int idx = 0; idx < Math.min(6, trace.length); idx++) {
                say("    at " + trace[idx]);
            }
        }
    }

    protected void say(String line) {
        Bukkit.getConsoleSender().sendMessage(line);
    }

    protected static void same(Object actual, Object wanted, String what) {
        if(!Objects.equals(actual, wanted)) {
            throw new IllegalStateException(what + ": got " + actual + ", wanted " + wanted);
        }
    }

    protected static void yes(boolean ok, String what) {
        same(ok, true, what);
    }
}
