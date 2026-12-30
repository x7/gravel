package gravel;

import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Function;
import org.bukkit.Bukkit;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.block.Block;
import org.bukkit.block.BlockState;
import org.bukkit.event.Cancellable;
import org.bukkit.event.Event;
import org.bukkit.event.HandlerList;
import org.bukkit.util.Vector;

final class Events {
    private static final Map<String, Function<Args, Object>> CALLS = new HashMap<>();
    private static final Map<String, List<HandlerList>> LISTENERS = new LinkedHashMap<>();
    private static List<Object> told = new ArrayList<>();

    static {
        PlayerEvents.register();
        BlockEvents.register();
        EntityEvents.register();
        InventoryEvents.register();
        WorldEvents.register();
    }

    private Events() {
    }

    static <E extends Event> E fire(E event) {
        Bukkit.getPluginManager().callEvent(event);

        return event;
    }

    static Object cancelled(Event event) {
        return event instanceof Cancellable && ((Cancellable) event).isCancelled() ? true : null;
    }

    static Object unless(Event event, Object value) {
        return cancelled(event) == null ? value : true;
    }

    static Map<String, Object> reply(Object... parts) {
        Map<String, Object> ret = new LinkedHashMap<>();
        for(int idx = 0; idx < parts.length; idx += 2) {
            ret.put((String) parts[idx], parts[idx + 1]);
        }

        return ret;
    }

    static <E extends Event> void add(String name, Class<E> kind, Function<Args, E> make, Function<E, Object> answer) {
        watch(name, kind);
        CALLS.put(name, args -> answer.apply(fire(make.apply(args))));
    }

    static <E extends Event> void add(String name, Class<E> kind, Function<Args, E> make) {
        add(name, kind, make, Events::cancelled);
    }

    static void raw(String name, Function<Args, Object> call, Class<?>... kinds) {
        Arrays.stream(kinds).forEach(kind -> watch(name, kind));
        CALLS.put(name, call);
    }

    private static void watch(String name, Class<?> kind) {
        LISTENERS.computeIfAbsent(name, key -> new ArrayList<>()).add(listOf(kind));
    }

    private static HandlerList listOf(Class<?> kind) {
        try {
            Method method = kind.getMethod("getHandlerList");

            return (HandlerList) method.invoke(null);
        }
        catch(ReflectiveOperationException error) {
            throw new IllegalStateException(error);
        }
    }

    static boolean isHeard(Class<?> kind) {
        return isHeard(listOf(kind));
    }

    private static boolean isHeard(HandlerList list) {
        return list.getRegisteredListeners().length > 0;
    }

    static List<Object> wanted() {
        List<Object> now = new ArrayList<>();
        LISTENERS.forEach((name, lists) -> {
            if(lists.stream().anyMatch(Events::isHeard)) {
                now.add(name);
            }
        });
        if(now.equals(told)) {
            return null;
        }

        told = now;

        return now;
    }

    static Object run(String name, Args args) {
        return CALLS.get(name).apply(args);
    }

    static BlockState future(Block block, int state) {
        return Snapshots.make((Cell) block, state, new LinkedHashMap<>());
    }

    static Material material(int id) {
        return Material.getMaterial(id);
    }

    static Object moved(Location before, Location after) {
        return before.equals(after) || after == null ? null : Realm.write(after);
    }

    static List<Double> write(Vector way) {
        return Arrays.asList(way.getX(), way.getY(), way.getZ());
    }

    static Vector vector(List<Double> way) {
        return new Vector(way.get(0), way.get(1), way.get(2));
    }

    static List<Block> blocks(int[] spots) {
        List<Block> ret = new ArrayList<>();
        for(int idx = 1; idx < spots.length; idx += 3) {
            ret.add(new Cell(Realm.of(spots[0]), spots[idx], spots[idx + 1], spots[idx + 2]));
        }

        return ret;
    }

    static int[] write(List<Block> blocks) {
        int[] ret = new int[blocks.size() * 3];
        for(int idx = 0; idx < blocks.size(); idx++) {
            ret[idx * 3] = blocks.get(idx).getX();
            ret[idx * 3 + 1] = blocks.get(idx).getY();
            ret[idx * 3 + 2] = blocks.get(idx).getZ();
        }

        return ret;
    }
}
