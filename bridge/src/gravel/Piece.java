package gravel;

import java.util.Arrays;
import java.util.List;
import java.util.Map;
import org.bukkit.Chunk;
import org.bukkit.ChunkSnapshot;
import org.bukkit.World;
import org.bukkit.block.Biome;
import org.bukkit.block.Block;
import org.bukkit.block.BlockState;
import org.bukkit.entity.Entity;

public final class Piece implements Chunk {
    private final Realm world;
    private final int x;
    private final int z;

    Piece(Realm world, int x, int z) {
        this.world = world;
        this.x = x;
        this.z = z;
    }

    @Override
    public int getX() {
        return x;
    }

    @Override
    public int getZ() {
        return z;
    }

    @Override
    public World getWorld() {
        return world;
    }

    @Override
    public Block getBlock(int blockX, int y, int blockZ) {
        return new Cell(world, x << 4 | blockX & 15, y, z << 4 | blockZ & 15);
    }

    @Override
    public ChunkSnapshot getChunkSnapshot() {
        return getChunkSnapshot(true, false, false);
    }

    @Override
    public ChunkSnapshot getChunkSnapshot(boolean heights, boolean biomes, boolean climate) {
        return new Still(this, Nbt.map(Host.call("chunk.data", world.dimension, x, z)));
    }

    @Override
    public Entity[] getEntities() {
        return Beings.all(Host.call("chunk.entities", world.dimension, x, z)).toArray(new Entity[0]);
    }

    @Override
    public BlockState[] getTileEntities() {
        List<Integer> spots = Host.call("chunk.tagged", world.dimension, x, z);
        BlockState[] ret = new BlockState[spots.size() / 3];
        Arrays.setAll(ret, idx -> new Cell(world, spots.get(idx * 3), spots.get(idx * 3 + 1), spots.get(idx * 3 + 2)).getState());

        return ret;
    }

    @Override
    public boolean isLoaded() {
        return world.isChunkLoaded(x, z);
    }

    @Override
    public boolean load(boolean generate) {
        return world.loadChunk(x, z, generate);
    }

    @Override
    public boolean load() {
        return load(true);
    }

    @Override
    public boolean unload(boolean save, boolean safe) {
        return world.unloadChunk(x, z, save, safe);
    }

    @Override
    public boolean unload(boolean save) {
        return unload(save, true);
    }

    @Override
    public boolean unload() {
        return unload(true);
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Piece && ((Piece) other).world == world && ((Piece) other).x == x && ((Piece) other).z == z;
    }

    @Override
    public int hashCode() {
        return (31 * x + z) * 31 + world.hashCode();
    }

    @Override
    public String toString() {
        return "CraftChunk{x=" + x + "z=" + z + '}';
    }

    public static final class Still implements ChunkSnapshot {
        private final String world;
        private final int x;
        private final int z;
        private final byte[] ids;
        private final byte[] data;
        private final byte[] light;
        private final byte[] biomes;
        private final byte[] heights;
        private final long time;

        private Still(Piece piece, Map<String, Object> saved) {
            world = piece.world.getName();
            x = piece.x;
            z = piece.z;
            time = piece.world.getFullTime();
            ids = (byte[]) saved.get("ids");
            data = (byte[]) saved.get("data");
            light = (byte[]) saved.get("light");
            biomes = (byte[]) saved.get("biomes");
            heights = (byte[]) saved.get("heights");
        }

        private static int at(int x, int y, int z) {
            return y << 8 | z << 4 | x;
        }

        @Override
        public int getX() {
            return x;
        }

        @Override
        public int getZ() {
            return z;
        }

        @Override
        public String getWorldName() {
            return world;
        }

        @Override
        public int getBlockTypeId(int blockX, int y, int blockZ) {
            return ids[at(blockX, y, blockZ)] & 255;
        }

        @Override
        public int getBlockData(int blockX, int y, int blockZ) {
            return data[at(blockX, y, blockZ)];
        }

        @Override
        public int getBlockSkyLight(int blockX, int y, int blockZ) {
            return light[at(blockX, y, blockZ)] >> 4 & 15;
        }

        @Override
        public int getBlockEmittedLight(int blockX, int y, int blockZ) {
            return light[at(blockX, y, blockZ)] & 15;
        }

        @Override
        public int getHighestBlockYAt(int blockX, int blockZ) {
            return heights[blockZ << 4 | blockX] & 255;
        }

        @Override
        public Biome getBiome(int blockX, int blockZ) {
            return Biomes.of(biomes[blockZ << 4 | blockX]);
        }

        @Override
        public double getRawBiomeTemperature(int blockX, int blockZ) {
            return Host.decimal("kinds.biome", biomes[blockZ << 4 | blockX] & 255, "temperature");
        }

        @Override
        public double getRawBiomeRainfall(int blockX, int blockZ) {
            return Host.decimal("kinds.biome", biomes[blockZ << 4 | blockX] & 255, "rainfall");
        }

        @Override
        public long getCaptureFullTime() {
            return time;
        }

        @Override
        public boolean isSectionEmpty(int section) {
            for(int idx = section << 12; idx < section + 1 << 12; idx++) {
                if(ids[idx] != 0) {
                    return false;
                }
            }

            return true;
        }
    }
}
