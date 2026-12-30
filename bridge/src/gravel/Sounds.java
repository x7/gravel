package gravel;

import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.util.EnumMap;
import java.util.HashMap;
import java.util.Locale;
import java.util.Map;
import org.bukkit.Achievement;
import org.bukkit.Effect;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.Sound;
import org.bukkit.Statistic;
import org.bukkit.block.BlockFace;
import org.bukkit.entity.EntityType;
import org.bukkit.potion.Potion;

final class Sounds {
    private static final Map<Sound, String> NAMES = new EnumMap<>(Sound.class);
    private static final Map<Achievement, String> GOALS = new EnumMap<>(Achievement.class);
    private static final Map<BlockFace, Integer> SMOKE = new EnumMap<>(BlockFace.class);
    private static final Map<Integer, String> ITEMS = new HashMap<>();

    static {
        BufferedReader lines = new BufferedReader(new InputStreamReader(Sounds.class.getResourceAsStream("/sounds.txt")));
        lines.lines().map(line -> line.split(" ")).forEach(parts -> NAMES.put(Sound.valueOf(parts[0]), parts[1]));

        GOALS.put(Achievement.BUILD_WORKBENCH, "buildWorkBench");
        GOALS.put(Achievement.GET_DIAMONDS, "diamonds");
        GOALS.put(Achievement.NETHER_PORTAL, "portal");
        GOALS.put(Achievement.GHAST_RETURN, "ghast");
        GOALS.put(Achievement.GET_BLAZE_ROD, "blazeRod");
        GOALS.put(Achievement.BREW_POTION, "potion");
        GOALS.put(Achievement.END_PORTAL, "theEnd");
        GOALS.put(Achievement.THE_END, "theEnd2");

        BlockFace[] faces = {BlockFace.SOUTH_EAST, BlockFace.SOUTH, BlockFace.SOUTH_WEST, BlockFace.EAST, BlockFace.UP, BlockFace.WEST,
            BlockFace.NORTH_EAST, BlockFace.NORTH, BlockFace.NORTH_WEST};
        for(int idx = 0; idx < faces.length; idx++) {
            SMOKE.put(faces[idx], idx);
        }
    }

    private Sounds() {
    }

    static String nameOf(Sound sound) {
        return NAMES.get(sound);
    }

    private static String camel(Enum<?> value) {
        StringBuilder ret = new StringBuilder();
        for(String part : value.name().toLowerCase(Locale.ROOT).split("_")) {
            ret.append(ret.length() == 0 ? part : Character.toUpperCase(part.charAt(0)) + part.substring(1));
        }

        return ret.toString();
    }

    static String goalName(Achievement achievement) {
        return GOALS.computeIfAbsent(achievement, Sounds::camel);
    }

    static Achievement goalOf(String name) {
        for(Achievement ret : Achievement.values()) {
            if(goalName(ret).equals(name)) {
                return ret;
            }
        }

        return null;
    }

    static String statName(Statistic stat) {
        if(stat.getType() != Statistic.Type.UNTYPED) {
            throw new IllegalArgumentException("Must supply additional parameter for this statistic");
        }

        return "stat." + (stat == Statistic.PLAY_ONE_TICK ? "playOneMinute" : camel(stat));
    }

    static String itemName(int id) {
        return ITEMS.computeIfAbsent(id, key -> Host.call("kinds.item_name", key));
    }

    static String statName(Statistic stat, Material material) {
        return "stat." + camel(stat) + ".minecraft." + itemName(material.getId());
    }

    static String statName(Statistic stat, EntityType kind) {
        return "stat." + camel(stat) + "." + kind.getName();
    }

    static Statistic statOf(String name) {
        String wanted = name.replaceFirst("^stat\\.", "").split("\\.")[0];
        for(Statistic ret : Statistic.values()) {
            if(camel(ret).equals(wanted) || ret == Statistic.PLAY_ONE_TICK && wanted.equals("playOneMinute")) {
                return ret;
            }
        }

        return null;
    }

    static int dataOf(Effect effect, Object data) {
        if(data == null) {
            return 0;
        }

        if(effect.getData() != null && !effect.getData().isAssignableFrom(data.getClass())) {
            throw new IllegalArgumentException("Wrong kind of data for this effect!");
        }

        if(data instanceof Potion) {
            return ((Potion) data).toDamageValue() & 0x3f;
        }

        if(data instanceof BlockFace) {
            return SMOKE.getOrDefault(data, 4);
        }

        return data instanceof Material ? ((Material) data).getId() : 0;
    }

    static void playEffect(int target, Location spot, Effect effect, int kind, int data, float[] spread, int count, int radius) {
        if(effect.getType() != Effect.Type.PARTICLE) {
            Host.post("world.effect", target, Realm.write(spot), effect.getId(), kind, radius);
            return;
        }

        int[] extra = {};
        if(effect == Effect.ITEM_BREAK) {
            extra = new int[] {kind, data};
        }

        if(effect == Effect.TILE_BREAK || effect == Effect.TILE_DUST) {
            extra = new int[] {data << 12 | kind & 0xfff};
        }

        Host.post("world.particle", target, Realm.write(spot), effect.getName().replaceAll("_$", ""), (double) spread[0], (double) spread[1],
            (double) spread[2], spread[3], count, extra, radius);
    }
}
