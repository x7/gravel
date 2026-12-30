package gravel;

import java.util.LinkedHashMap;
import java.util.Map;
import java.util.UUID;
import org.bukkit.Location;
import org.bukkit.OfflinePlayer;
import org.bukkit.configuration.serialization.SerializableAs;
import org.bukkit.entity.Player;

@SerializableAs("Player")
public final class Absent implements OfflinePlayer {
    private final UUID uuid;
    private String name;

    Absent(UUID uuid, String name) {
        this.uuid = uuid;
        this.name = name;
    }

    static OfflinePlayer of(UUID uuid) {
        Person person = Beings.byUuid(uuid);

        return person == null ? new Absent(uuid, null) : person;
    }

    static OfflinePlayer named(String name) {
        Person person = Beings.byName(name);
        if(person != null) {
            return person;
        }

        Map<String, Object> found = Nbt.map(Host.call("offline.find", name));

        return new Absent(UUID.fromString((String) found.get("uuid")), (String) found.get("name"));
    }

    static <T> T get(UUID uuid, String key) {
        return Host.call("offline.get", uuid.toString(), key);
    }

    static void set(UUID uuid, String name, String key, boolean value) {
        Host.call("offline.set", uuid.toString(), name, key, value);
    }

    public static OfflinePlayer deserialize(Map<String, Object> saved) {
        return of(UUID.fromString((String) saved.get("UUID")));
    }

    @Override
    public Map<String, Object> serialize() {
        Map<String, Object> ret = new LinkedHashMap<>();
        ret.put("UUID", uuid.toString());

        return ret;
    }

    @Override
    public boolean isOnline() {
        return getPlayer() != null;
    }

    @Override
    public String getName() {
        if(name == null) {
            name = get(uuid, "name");
        }

        return name;
    }

    @Override
    public UUID getUniqueId() {
        return uuid;
    }

    @Override
    public boolean isBanned() {
        return Nbt.flag(get(uuid, "banned"));
    }

    @Override
    public void setBanned(boolean banned) {
        set(uuid, getName(), "banned", banned);
    }

    @Override
    public boolean isWhitelisted() {
        return Nbt.flag(get(uuid, "listed"));
    }

    @Override
    public void setWhitelisted(boolean listed) {
        set(uuid, getName(), "listed", listed);
    }

    @Override
    public boolean isOp() {
        return Nbt.flag(get(uuid, "operator"));
    }

    @Override
    public void setOp(boolean operator) {
        set(uuid, getName(), "operator", operator);
    }

    @Override
    public Player getPlayer() {
        return Beings.byUuid(uuid);
    }

    private long moment(String key) {
        Object ret = get(uuid, key);

        return ret == null ? 0 : ((Number) ret).longValue();
    }

    @Override
    public long getFirstPlayed() {
        return moment("first");
    }

    @Override
    public long getLastPlayed() {
        return moment("last");
    }

    @Override
    public boolean hasPlayedBefore() {
        return getLastPlayed() != 0;
    }

    @Override
    public Location getBedSpawnLocation() {
        return Realm.locationFrom(get(uuid, "bed"));
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof OfflinePlayer && ((OfflinePlayer) other).getUniqueId().equals(uuid);
    }

    @Override
    public int hashCode() {
        return uuid.hashCode();
    }

    @Override
    public String toString() {
        return "CraftOfflinePlayer[UUID=" + uuid + "]";
    }
}
