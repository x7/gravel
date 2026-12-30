package gravel;

import java.lang.ref.WeakReference;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentSkipListMap;
import java.util.stream.Collectors;
import org.bukkit.Location;
import org.bukkit.entity.Entity;
import org.bukkit.entity.EntityType;
import org.bukkit.inventory.InventoryHolder;

final class Beings {
    static final Map<Integer, Person> PEOPLE = new ConcurrentSkipListMap<>();
    private static final Map<Integer, WeakReference<Entity>> KNOWN = new ConcurrentHashMap<>();
    private static final Map<Method, Optional<Method>> METHODS = new ConcurrentHashMap<>();

    private Beings() {
    }

    static Person person(int id) {
        return PEOPLE.get(id);
    }

    static Entity of(int id) {
        Person person = PEOPLE.get(id);
        if(person != null) {
            return person;
        }

        WeakReference<Entity> known = KNOWN.get(id);
        Entity ret = known == null ? null : known.get();
        if(ret != null) {
            return ret;
        }

        String kind = Host.call("entity.get", id, "kind");
        if(kind == null) {
            return null;
        }

        ret = wrap(new Being(id, typeOf(kind)));
        KNOWN.put(id, new WeakReference<>(ret));

        return ret;
    }

    static void forgetGone() {
        KNOWN.values().removeIf(known -> known.get() == null);
    }

    static List<Entity> all(List<Integer> ids) {
        return ids.stream().map(Beings::of).filter(being -> being != null).collect(Collectors.toCollection(ArrayList::new));
    }

    static Entity bolt(Location spot) {
        return wrap(new Being(spot));
    }

    private static EntityType typeOf(String kind) {
        switch(kind) {
            case "ThrownEgg":
                return EntityType.EGG;
            case "ThrownPotion":
                return EntityType.SPLASH_POTION;
            case "Hook":
                return EntityType.FISHING_HOOK;
            default:
                EntityType ret = EntityType.fromName(kind);
                return ret == null ? EntityType.UNKNOWN : ret;
        }
    }

    static String nameOf(EntityType type) {
        String ret = type.getName();

        return ret == null ? type.name() : ret;
    }

    static String nameOf(Class<?> kind) {
        return Arrays.stream(EntityType.values()).filter(type -> type.getEntityClass() == kind).findFirst().map(Beings::nameOf)
            .orElse(kind.getSimpleName());
    }

    private static Entity wrap(Being being) {
        List<Class<?>> faces = new ArrayList<>();
        Class<?> face = being.type.getEntityClass();
        faces.add(face == null ? Entity.class : face);
        String name = being.type.name();
        if(name.equals("HORSE") || name.equals("MINECART_CHEST") || name.equals("MINECART_HOPPER")) {
            faces.add(InventoryHolder.class);
        }

        Entity ret = (Entity) Proxy.newProxyInstance(Beings.class.getClassLoader(), faces.toArray(new Class<?>[0]), new Handler(being));
        being.self = ret;

        return ret;
    }

    static Being behind(Entity entity) {
        return entity instanceof Being ? (Being) entity : ((Handler) Proxy.getInvocationHandler(entity)).being;
    }

    static int idOf(Object entity) {
        return entity instanceof Entity ? ((Entity) entity).getEntityId() : -1;
    }

    static List<Entity> near(Location spot, double x, double y, double z) {
        return all(Host.call("world.near", ((Realm) spot.getWorld()).dimension, spot.getX(), spot.getY(), spot.getZ(), x, y, z));
    }

    static <T extends Entity> List<T> only(Collection<Entity> from, Class<T> kind) {
        return from.stream().filter(kind::isInstance).map(kind::cast).collect(Collectors.toCollection(ArrayList::new));
    }

    static Person byUuid(UUID uuid) {
        return PEOPLE.values().stream().filter(person -> person.getUniqueId().equals(uuid)).findFirst().orElse(null);
    }

    static Person byName(String name) {
        return PEOPLE.values().stream().filter(person -> person.getName().equalsIgnoreCase(name)).findFirst().orElse(null);
    }

    public static final class Handler implements InvocationHandler {
        private final Being being;

        Handler(Being being) {
            this.being = being;
        }

        @Override
        public Object invoke(Object proxy, Method method, Object[] args) throws Throwable {
            Optional<Method> own = METHODS.computeIfAbsent(method, Handler::find);
            if(!own.isPresent()) {
                return Traits.answer(being, method, args);
            }

            try {
                return own.get().invoke(being, args);
            }
            catch(InvocationTargetException error) {
                throw error.getCause();
            }
        }

        private static Optional<Method> find(Method method) {
            try {
                Method ret = Being.class.getMethod(method.getName(), method.getParameterTypes());
                ret.setAccessible(true);

                return Optional.of(ret);
            }
            catch(NoSuchMethodException missing) {
                return Optional.empty();
            }
        }
    }
}
