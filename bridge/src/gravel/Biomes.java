package gravel;

import java.util.HashMap;
import java.util.Map;
import org.bukkit.block.Biome;

final class Biomes {
    private static final Map<Integer, Biome> BY_ID = new HashMap<>();
    private static final Map<Biome, Integer> IDS = new HashMap<>();

    static {
        String[] plain = ("OCEAN PLAINS DESERT EXTREME_HILLS FOREST TAIGA SWAMPLAND RIVER HELL SKY FROZEN_OCEAN FROZEN_RIVER ICE_PLAINS ICE_MOUNTAINS "
            + "MUSHROOM_ISLAND MUSHROOM_SHORE BEACH DESERT_HILLS FOREST_HILLS TAIGA_HILLS SMALL_MOUNTAINS JUNGLE JUNGLE_HILLS JUNGLE_EDGE DEEP_OCEAN "
            + "STONE_BEACH COLD_BEACH BIRCH_FOREST BIRCH_FOREST_HILLS ROOFED_FOREST COLD_TAIGA COLD_TAIGA_HILLS MEGA_TAIGA MEGA_TAIGA_HILLS "
            + "EXTREME_HILLS_PLUS SAVANNA SAVANNA_PLATEAU MESA MESA_PLATEAU_FOREST MESA_PLATEAU").split(" ");
        for(int id = 0; id < plain.length; id++) {
            add(id, plain[id]);
        }

        String[] changed = ("129=SUNFLOWER_PLAINS 130=DESERT_MOUNTAINS 131=EXTREME_HILLS_MOUNTAINS 132=FLOWER_FOREST 133=TAIGA_MOUNTAINS "
            + "134=SWAMPLAND_MOUNTAINS 140=ICE_PLAINS_SPIKES 149=JUNGLE_MOUNTAINS 151=JUNGLE_EDGE_MOUNTAINS 155=BIRCH_FOREST_MOUNTAINS "
            + "156=BIRCH_FOREST_HILLS_MOUNTAINS 157=ROOFED_FOREST_MOUNTAINS 158=COLD_TAIGA_MOUNTAINS 160=MEGA_SPRUCE_TAIGA "
            + "161=MEGA_SPRUCE_TAIGA_HILLS 162=EXTREME_HILLS_PLUS_MOUNTAINS 163=SAVANNA_MOUNTAINS 164=SAVANNA_PLATEAU_MOUNTAINS 165=MESA_BRYCE "
            + "166=MESA_PLATEAU_FOREST_MOUNTAINS 167=MESA_PLATEAU_MOUNTAINS").split(" ");
        for(String entry : changed) {
            String[] parts = entry.split("=");
            add(Integer.parseInt(parts[0]), parts[1]);
        }
    }

    private Biomes() {
    }

    private static void add(int id, String name) {
        BY_ID.put(id, Biome.valueOf(name));
        IDS.put(Biome.valueOf(name), id);
    }

    static Biome of(int id) {
        return BY_ID.getOrDefault(id & 255, Biome.OCEAN);
    }

    static int idOf(Biome biome) {
        return IDS.getOrDefault(biome, 1);
    }
}
