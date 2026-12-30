package gravel;

import java.util.List;
import java.util.Map;
import java.util.Objects;
import org.bukkit.Chunk;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.World;
import org.bukkit.block.Block;
import org.bukkit.block.BlockState;
import org.bukkit.material.MaterialData;
import org.bukkit.metadata.MetadataValue;
import org.bukkit.plugin.Plugin;

public class Snapshot implements BlockState {
    final Cell cell;
    Map<String, Object> data;
    private Map<String, Object> before;
    private int id;
    private MaterialData kind;

    Snapshot(Cell cell, int state, Map<String, Object> data) {
        this.cell = cell;
        this.data = data;
        before = Nbt.map(Nbt.copy(data));
        id = state >> 4;
        setRawData((byte) (state & 15));
    }

    static BlockState loose(Material material, Map<String, Object> saved) {
        return Snapshots.make(null, Snapshots.blockOf(material) << 4, saved);
    }

    int state() {
        return id << 4 | getRawData() & 15;
    }

    void put(String name, Object value) {
        data.put(name, value);
    }

    void putNow(String name, Object value) {
        put(name, value);
        if(isPlaced()) {
            send();
        }
    }

    private void send() {
        Map<String, Object> changed = Nbt.map(Nbt.copy(data));
        changed.entrySet().removeIf(entry -> Objects.deepEquals(entry.getValue(), before.get(entry.getKey())));
        if(changed.isEmpty()) {
            return;
        }

        Host.post("block.merge", cell.spot(), changed);
        before = Nbt.map(Nbt.copy(data));
    }

    private Cell placed() {
        if(cell == null) {
            throw new IllegalStateException("The blockState must be placed to call this method");
        }

        return cell;
    }

    @Override
    public Block getBlock() {
        return placed();
    }

    @Override
    public MaterialData getData() {
        return kind;
    }

    @Override
    public Material getType() {
        return Material.getMaterial(id);
    }

    @Override
    public int getTypeId() {
        return id;
    }

    @Override
    public byte getLightLevel() {
        return placed().getLightLevel();
    }

    @Override
    public World getWorld() {
        return placed().world;
    }

    @Override
    public int getX() {
        return cell == null ? 0 : cell.getX();
    }

    @Override
    public int getY() {
        return cell == null ? 0 : cell.getY();
    }

    @Override
    public int getZ() {
        return cell == null ? 0 : cell.getZ();
    }

    @Override
    public Location getLocation() {
        return cell == null ? new Location(null, 0, 0, 0) : cell.getLocation();
    }

    @Override
    public Location getLocation(Location into) {
        return Realm.fill(into, getLocation());
    }

    @Override
    public Chunk getChunk() {
        return placed().getChunk();
    }

    @Override
    public void setData(MaterialData wanted) {
        kind = wanted;
    }

    @Override
    public void setType(Material material) {
        setTypeId(material.getId());
    }

    @Override
    public boolean setTypeId(int wanted) {
        boolean ret = id != wanted;
        id = wanted;
        if(ret) {
            setRawData((byte) 0);
        }

        return ret;
    }

    @Override
    public boolean update() {
        return update(false);
    }

    @Override
    public boolean update(boolean force) {
        return update(force, true);
    }

    @Override
    public boolean update(boolean force, boolean physics) {
        if(!isPlaced()) {
            return true;
        }

        int now = cell.state();
        if(now >> 4 != id && !force) {
            return false;
        }

        if(now != state()) {
            cell.place(state(), physics);
        }

        send();

        return true;
    }

    @Override
    public byte getRawData() {
        return kind == null ? 0 : kind.getData();
    }

    @Override
    public final void setRawData(byte raw) {
        Material material = Material.getMaterial(id);
        kind = material == null ? new MaterialData(id, raw) : material.getNewData(raw);
    }

    @Override
    public boolean isPlaced() {
        return cell != null;
    }

    @Override
    public void setMetadata(String key, MetadataValue value) {
        placed().setMetadata(key, value);
    }

    @Override
    public List<MetadataValue> getMetadata(String key) {
        return placed().getMetadata(key);
    }

    @Override
    public boolean hasMetadata(String key) {
        return placed().hasMetadata(key);
    }

    @Override
    public void removeMetadata(String key, Plugin plugin) {
        placed().removeMetadata(key, plugin);
    }

    @Override
    public boolean equals(Object other) {
        if(!(other instanceof Snapshot)) {
            return false;
        }

        Snapshot snapshot = (Snapshot) other;

        return Objects.equals(cell, snapshot.cell) && state() == snapshot.state() && data.equals(snapshot.data);
    }

    @Override
    public int hashCode() {
        return Objects.hash(cell, state());
    }
}
