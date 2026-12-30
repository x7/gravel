package gravel;

import java.io.File;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import java.util.function.Function;
import java.util.logging.Level;
import org.bukkit.Bukkit;
import org.bukkit.World;
import org.bukkit.command.Command;
import org.bukkit.command.CommandSender;
import org.bukkit.configuration.serialization.ConfigurationSerialization;
import org.bukkit.craftbukkit.v1_8_R3.CraftServer;
import org.bukkit.event.HandlerList;
import org.bukkit.event.world.WorldInitEvent;
import org.bukkit.event.world.WorldLoadEvent;
import org.bukkit.plugin.Plugin;
import org.bukkit.plugin.PluginLoadOrder;
import org.bukkit.plugin.java.JavaPluginLoader;

final class Doorway {
    private static final Map<String, Function<Args, Object>> CALLS = new HashMap<>();
    private static Central server;
    private static long ticks;

    static {
        CALLS.put("start", args -> start());
        CALLS.put("stop", args -> stop());
        CALLS.put("tick", args -> tick());
        CALLS.put("rest", args -> rest(args.big(0)));
        CALLS.put("command.run", args -> server.commands.dispatch(sender(args.get(0)), args.text(1)));
        CALLS.put("command.complete", args -> server.complete(sender(args.get(0)), args.text(1)));
        CALLS.put("command.list", args -> list(sender(args.get(0))));
        CALLS.put("person.may", args -> args.person(0).hasPermission(args.text(1)));
        CALLS.put("person.message", Doorway::message);
    }

    private Doorway() {
    }

    static Central server() {
        return server;
    }

    static Object answer(String name, Args args) {
        Function<Args, Object> call = CALLS.get(name);

        return call == null ? Events.run(name, args) : call.apply(args);
    }

    private static Object start() {
        Output.start();
        server = new CraftServer();
        Bukkit.setServer(server);
        server.console = new Console.Main();
        Kinds.register();
        Meta.register();
        ConfigurationSerialization.registerClass(Absent.class);
        open();

        return Events.wanted();
    }

    private static void open() {
        server.plugins.registerInterface(JavaPluginLoader.class);
        File folder = new File("plugins");
        for(Plugin plugin : server.plugins.loadPlugins(folder)) {
            plugin.getLogger().info("Loading " + plugin.getDescription().getFullName());
            careful(plugin, "loading", plugin::onLoad);
        }

        enable(PluginLoadOrder.STARTUP);
        for(World world : server.getWorlds()) {
            Events.fire(new WorldInitEvent(world));
            Events.fire(new WorldLoadEvent(world));
        }

        enable(PluginLoadOrder.POSTWORLD);
        server.permissions();
        server.topics.fill(server.commands.getCommands());
    }

    private static void careful(Plugin plugin, String doing, Runnable job) {
        try {
            job.run();
        }
        catch(Throwable error) {
            Output.LOGGER.log(Level.SEVERE, "Problem while " + doing + " " + plugin.getDescription().getFullName(), error);
        }
    }

    private static void enable(PluginLoadOrder order) {
        for(Plugin plugin : server.plugins.getPlugins()) {
            if(!plugin.isEnabled() && plugin.getDescription().getLoad() == order) {
                plugin.getDescription().getPermissions().forEach(permission -> careful(plugin, "enabling", () -> {
                    if(server.plugins.getPermission(permission.getName()) == null) {
                        server.plugins.addPermission(permission);
                    }
                }));
                careful(plugin, "enabling", () -> server.plugins.enablePlugin(plugin));
            }
        }
    }

    private static void close() {
        Plugin[] all = server.plugins.getPlugins();
        server.plugins.disablePlugins();
        for(Plugin plugin : all) {
            Tasks.SCHEDULER.cancelTasks(plugin);
            Marks.forget(plugin);
        }
    }

    private static Object stop() {
        close();
        Tasks.SCHEDULER.close();
        Host.close();

        return null;
    }

    static void reload() {
        close();
        server.plugins.clearPlugins();
        server.commands.clearCommands();
        server.topics.clear();
        HandlerList.unregisterAll();
        Recipes.reset();
        open();
        Beings.PEOPLE.values().forEach(Person::recalculatePermissions);
    }

    private static Object tick() {
        Host.runWaiting();
        Tasks.SCHEDULER.tick();
        ticks++;
        if(ticks % 10 == 0) {
            Sheet.draw();
        }

        if(ticks % 100 == 0) {
            Trash.empty();
            Beings.forgetGone();
        }

        return Events.wanted();
    }

    private static Object rest(long nanos) {
        Host.rest(nanos);

        return null;
    }

    private static CommandSender sender(Object who) {
        if(who instanceof int[]) {
            return new Console.InBlock(Realm.blockFrom((int[]) who));
        }

        Person person = Beings.person((Integer) who);

        return person == null ? server.console : person;
    }

    private static List<Object> list(CommandSender sender) {
        Set<Object> ret = new TreeSet<>();
        for(Command command : server.commands.getCommands()) {
            if(command.testPermissionSilent(sender)) {
                ret.add(command.getName());
            }
        }

        return new ArrayList<>(ret);
    }

    private static Object message(Args args) {
        String channel = args.text(1);
        byte[] data = (byte[]) args.get(2);
        server.getMessenger().dispatchIncomingMessage(args.person(0), channel, data);

        return null;
    }
}
