import java.io.File;
import java.lang.reflect.Modifier;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.jar.JarFile;
import org.bukkit.event.Event;

final class EventNames {
    private static final List<String> OLD = Arrays.asList("PlayerChatEvent", "PlayerPreLoginEvent");

    static final List<Class<? extends Event>> ALL = find();

    private EventNames() {}

    private static List<Class<? extends Event>> find() {
        List<Class<? extends Event>> ret = new ArrayList<>();
        try(JarFile jar = new JarFile(new File(Event.class.getProtectionDomain().getCodeSource().getLocation().toURI()))) {
            jar.stream().map(entry -> entry.getName()).filter(EventNames::fits).forEach(name -> add(ret, name));
        }
        catch(Exception problem) {
            throw new IllegalStateException(problem);
        }

        return ret;
    }

    private static boolean fits(String name) {
        return name.startsWith("org/bukkit/event/") && name.endsWith("Event.class") && !name.contains("$");
    }

    private static void add(List<Class<? extends Event>> list, String name) {
        Class<? extends Event> kind = load(name.replace('/', '.').replace(".class", ""));
        boolean known = Arrays.stream(kind.getMethods()).anyMatch(method -> method.getName().equals("getHandlerList"));
        if(known && !Modifier.isAbstract(kind.getModifiers()) && !OLD.contains(kind.getSimpleName())) {
            list.add(kind);
        }
    }

    private static Class<? extends Event> load(String name) {
        try {
            return Class.forName(name).asSubclass(Event.class);
        }
        catch(ClassNotFoundException problem) {
            throw new IllegalStateException(problem);
        }
    }
}
