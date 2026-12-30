package gravel;

import java.util.Collection;
import java.util.List;
import org.bukkit.Chunk;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.World;
import org.bukkit.block.Biome;
import org.bukkit.block.Block;
import org.bukkit.block.BlockFace;
import org.bukkit.block.BlockState;
import org.bukkit.block.PistonMoveReaction;
import org.bukkit.inventory.ItemStack;
import org.bukkit.metadata.MetadataValue;
import org.bukkit.plugin.Plugin;

public final class Cell implements Block {
    private static final BlockFace[] SIDES = {BlockFace.DOWN, BlockFace.UP, BlockFace.NORTH, BlockFace.SOUTH, BlockFace.WEST, BlockFace.EAST};
    final Realm world;
    private final int x;
    private final int y;
    private final int z;

    Cell(Realm world, int x, int y, int z) {
        this.world = world;
        this.x = x;
        this.y = y;
        this.z = z;
    }

    static BlockFace side(int index) {
        return index >= 0 && index < SIDES.length ? SIDES[index] : BlockFace.SELF;
    }

    private static int indexOf(BlockFace face) {
        for(int idx = 0; idx < SIDES.length; idx++) {
            if(SIDES[idx] == face) {
                return idx;
            }
        }

        return -1;
    }

    int[] spot() {
        return new int[] {world.dimension, x, y, z};
    }

    int state() {
        return Host.number("block.get", world.dimension, x, y, z);
    }

    boolean place(int state, boolean physics) {
        return Host.flag("block.set", world.dimension, x, y, z, state, physics);
    }

    @Override
    public byte getData() {
        return (byte) (state() & 15);
    }

    @Override
    public Block getRelative(int dx, int dy, int dz) {
        return new Cell(world, x + dx, y + dy, z + dz);
    }

    @Override
    public Block getRelative(BlockFace face) {
        return getRelative(face, 1);
    }

    @Override
    public Block getRelative(BlockFace face, int distance) {
        return getRelative(face.getModX() * distance, face.getModY() * distance, face.getModZ() * distance);
    }

    @Override
    public Material getType() {
        return Material.getMaterial(getTypeId());
    }

    @Override
    public int getTypeId() {
        return state() >> 4;
    }

    private int light(String kind) {
        return Host.number("block.light", spot(), kind);
    }

    @Override
    public byte getLightLevel() {
        return (byte) light("both");
    }

    @Override
    public byte getLightFromSky() {
        return (byte) light("sky");
    }

    @Override
    public byte getLightFromBlocks() {
        return (byte) light("block");
    }

    @Override
    public World getWorld() {
        return world;
    }

    @Override
    public int getX() {
        return x;
    }

    @Override
    public int getY() {
        return y;
    }

    @Override
    public int getZ() {
        return z;
    }

    @Override
    public Location getLocation() {
        return new Location(world, x, y, z);
    }

    @Override
    public Location getLocation(Location into) {
        return Realm.fill(into, getLocation());
    }

    @Override
    public Chunk getChunk() {
        return world.getChunkAt(x >> 4, z >> 4);
    }

    @Override
    public void setData(byte data) {
        setData(data, true);
    }

    @Override
    public void setData(byte data, boolean physics) {
        place(getTypeId() << 4 | data & 15, physics);
    }

    @Override
    public void setType(Material material) {
        setType(material, true);
    }

    @Override
    public void setType(Material material, boolean physics) {
        setTypeId(material.getId(), physics);
    }

    @Override
    public boolean setTypeId(int id) {
        return setTypeId(id, true);
    }

    @Override
    public boolean setTypeId(int id, boolean physics) {
        return setTypeIdAndData(id, (byte) 0, physics);
    }

    @Override
    public boolean setTypeIdAndData(int id, byte data, boolean physics) {
        return place(id << 4 | data & 15, physics);
    }

    @Override
    public BlockFace getFace(Block other) {
        for(BlockFace face : BlockFace.values()) {
            if(getRelative(face).equals(other)) {
                return face;
            }
        }

        return null;
    }

    @Override
    public BlockState getState() {
        return Snapshots.of(this);
    }

    @Override
    public Biome getBiome() {
        return world.getBiome(x, z);
    }

    @Override
    public void setBiome(Biome biome) {
        world.setBiome(x, z, biome);
    }

    private int power(BlockFace face, boolean direct) {
        return Host.number("block.power", spot(), face == null ? -1 : indexOf(face), direct);
    }

    @Override
    public boolean isBlockPowered() {
        return power(null, true) > 0;
    }

    @Override
    public boolean isBlockIndirectlyPowered() {
        return power(null, false) > 0;
    }

    @Override
    public boolean isBlockFacePowered(BlockFace face) {
        return power(face, true) > 0;
    }

    @Override
    public boolean isBlockFaceIndirectlyPowered(BlockFace face) {
        return power(face, false) > 0;
    }

    @Override
    public int getBlockPower(BlockFace face) {
        return power(face == BlockFace.SELF ? null : face, false);
    }

    @Override
    public int getBlockPower() {
        return getBlockPower(BlockFace.SELF);
    }

    @Override
    public boolean isEmpty() {
        return getType() == Material.AIR;
    }

    @Override
    public boolean isLiquid() {
        int id = getTypeId();

        return id >= 8 && id <= 11;
    }

    @Override
    public double getTemperature() {
        return world.getTemperature(x, z);
    }

    @Override
    public double getHumidity() {
        return world.getHumidity(x, z);
    }

    @Override
    public PistonMoveReaction getPistonMoveReaction() {
        return PistonMoveReaction.getById(Host.number("block.piston", (Object) spot()));
    }

    @Override
    public boolean breakNaturally() {
        return breakNaturally(null);
    }

    @Override
    public boolean breakNaturally(ItemStack tool) {
        return Host.flag("block.break", spot(), Items.write(tool));
    }

    @Override
    public Collection<ItemStack> getDrops() {
        return getDrops(new ItemStack(Material.DIAMOND_PICKAXE));
    }

    @Override
    public Collection<ItemStack> getDrops(ItemStack tool) {
        return Items.readList(Host.call("block.drops", spot(), Items.write(tool)));
    }

    @Override
    public void setMetadata(String key, MetadataValue value) {
        Marks.BLOCKS.setMetadata(this, key, value);
    }

    @Override
    public List<MetadataValue> getMetadata(String key) {
        return Marks.BLOCKS.of(this, key);
    }

    @Override
    public boolean hasMetadata(String key) {
        return Marks.BLOCKS.hasMetadata(this, key);
    }

    @Override
    public void removeMetadata(String key, Plugin plugin) {
        Marks.BLOCKS.removeMetadata(this, key, plugin);
    }

    @Override
    public boolean equals(Object other) {
        if(!(other instanceof Cell)) {
            return false;
        }

        Cell cell = (Cell) other;

        return cell.x == x && cell.y == y && cell.z == z && cell.world == world;
    }

    @Override
    public int hashCode() {
        return y << 24 ^ x ^ z ^ world.hashCode();
    }

    @Override
    public String toString() {
        return "CraftBlock{x=" + x + ",y=" + y + ",z=" + z + ",type=" + getType() + ",data=" + getData() + '}';
    }
}
