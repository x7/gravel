package gravel;

import java.util.List;
import java.util.Map;
import org.bukkit.Location;
import org.bukkit.block.Block;
import org.bukkit.entity.Entity;
import org.bukkit.entity.LivingEntity;
import org.bukkit.inventory.ItemStack;

final class Args {
    private final Object[] values;

    Args(Object[] values) {
        this.values = values;
    }

    Object get(int index) {
        return index + 1 < values.length ? values[index + 1] : null;
    }

    int number(int index) {
        return Nbt.number(get(index), 0);
    }

    long big(int index) {
        return ((Number) get(index)).longValue();
    }

    double decimal(int index) {
        return ((Number) get(index)).doubleValue();
    }

    boolean flag(int index) {
        return Nbt.flag(get(index));
    }

    String text(int index) {
        return (String) get(index);
    }

    Person person(int index) {
        return Beings.person(number(index));
    }

    Entity entity(int index) {
        return get(index) == null ? null : Beings.of(number(index));
    }

    LivingEntity living(int index) {
        Entity ret = entity(index);

        return ret instanceof LivingEntity ? (LivingEntity) ret : null;
    }

    Block block(int index) {
        return get(index) == null ? null : Realm.blockFrom((int[]) get(index));
    }

    Location location(int index) {
        return Realm.locationFrom(Nbt.list(get(index)));
    }

    ItemStack item(int index) {
        return Items.read(get(index));
    }

    Map<String, Object> map(int index) {
        return Nbt.map(get(index));
    }

    <T> List<T> list(int index) {
        return Nbt.list(get(index));
    }
}
