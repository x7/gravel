import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import org.bukkit.Bukkit;
import org.bukkit.command.Command;
import org.bukkit.command.CommandSender;
import org.bukkit.entity.Player;
import org.bukkit.event.Cancellable;
import org.bukkit.event.Event;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;
import org.bukkit.plugin.java.JavaPlugin;

public class Probe extends JavaPlugin implements Listener {
    private final Map<String, Integer> seen = new TreeMap<>();
    private final Set<String> refused = new HashSet<>();

    @Override
    public void onLoad() {
        getLogger().info("probe loaded");
    }

    @Override
    public void onEnable() {
        saveDefaultConfig();
        EventNames.ALL.forEach(this::watch);
        Bukkit.getPluginManager().registerEvents(new Rules(), this);
        getLogger().info("probe says " + getConfig().getString("greeting"));
    }

    @Override
    public void onDisable() {
        getLogger().info("probe stopped");
    }

    private void watch(Class<? extends Event> kind) {
        Bukkit.getPluginManager().registerEvent(kind, this, EventPriority.HIGH, (listener, event) -> note(kind, event), this);
    }

    private void note(Class<? extends Event> kind, Event event) {
        if(event.getClass() != kind) {
            return;
        }

        String name = event.getEventName();
        synchronized(seen) {
            seen.merge(name, 1, Integer::sum);
        }

        if(event instanceof Cancellable && refused.contains(name)) {
            ((Cancellable) event).setCancelled(true);
        }
    }

    @Override
    public boolean onCommand(CommandSender sender, Command command, String label, String[] args) {
        if(command.getName().equals("secret")) {
            sender.sendMessage("the secret");
            return true;
        }

        if(args.length == 0) {
            return false;
        }

        run(sender, args);

        return true;
    }

    private void run(CommandSender sender, String[] args) {
        switch(args[0]) {
            case "seen":
                sender.sendMessage("seen " + seen);
                break;
            case "forget":
                seen.clear();
                break;
            case "refuse":
                refused.add(args[1]);
                break;
            case "allow":
                refused.clear();
                break;
            case "check":
                new WorldChecks(this).run(sender);
                break;
            case "me":
                new PlayerChecks(this, (Player) sender).run(sender);
                break;
            case "menu":
                Rules.open((Player) sender);
                break;
            default:
                sender.sendMessage("unknown " + args[0]);
        }
    }

    @Override
    public List<String> onTabComplete(CommandSender sender, Command command, String alias, String[] args) {
        return java.util.Arrays.asList("check", "seen");
    }
}
