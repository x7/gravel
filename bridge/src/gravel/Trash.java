package gravel;

import java.lang.ref.PhantomReference;
import java.lang.ref.ReferenceQueue;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;

public final class Trash extends PhantomReference<Object> {
    private static final ReferenceQueue<Object> GONE = new ReferenceQueue<>();
    private static final Set<Trash> WATCHED = ConcurrentHashMap.newKeySet();
    private final String call;
    private final int id;

    private Trash(Object thing, String call, int id) {
        super(thing, GONE);
        this.call = call;
        this.id = id;
    }

    static void watch(Object thing, String call, int id) {
        WATCHED.add(new Trash(thing, call, id));
    }

    static void empty() {
        for(Object gone = GONE.poll(); gone != null; gone = GONE.poll()) {
            Trash trash = (Trash) gone;
            WATCHED.remove(trash);
            Host.post(trash.call, trash.id);
        }
    }
}
