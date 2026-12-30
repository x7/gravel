package gravel;

import java.util.List;
import java.util.function.Function;
import org.bukkit.metadata.MetadataStoreBase;
import org.bukkit.metadata.MetadataValue;
import org.bukkit.plugin.Plugin;

public final class Marks<T> extends MetadataStoreBase<T> {
    static final Marks<Being> ENTITIES = new Marks<>(being -> being.getUniqueId().toString());
    static final Marks<Cell> BLOCKS = new Marks<>(cell -> cell.world.dimension + ":" + cell.getX() + ":" + cell.getY() + ":" + cell.getZ());
    static final Marks<Realm> WORLDS = new Marks<>(realm -> String.valueOf(realm.dimension));

    private final Function<T, String> name;

    private Marks(Function<T, String> name) {
        this.name = name;
    }

    @Override
    protected String disambiguate(T subject, String key) {
        return name.apply(subject) + ":" + key;
    }

    static void forget(Plugin plugin) {
        ENTITIES.invalidateAll(plugin);
        BLOCKS.invalidateAll(plugin);
        WORLDS.invalidateAll(plugin);
    }

    List<MetadataValue> of(T subject, String key) {
        return getMetadata(subject, key);
    }
}
