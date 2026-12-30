package gravel;

import java.util.ArrayList;
import java.util.Base64;
import java.util.EnumSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.bukkit.Material;
import org.bukkit.configuration.serialization.ConfigurationSerializable;
import org.bukkit.configuration.serialization.ConfigurationSerialization;
import org.bukkit.enchantments.Enchantment;
import org.bukkit.inventory.ItemFlag;
import org.bukkit.inventory.meta.ItemMeta;
import org.bukkit.inventory.meta.Repairable;

public class Meta implements ItemMeta, Repairable {
    static final String STORED = "StoredEnchantments";
    private static final String WORN = "ench";
    private static final String HIDDEN = "HideFlags";
    private static final String COST = "RepairCost";

    Map<String, Object> tag;
    final Material material;

    Meta(Material material, Map<String, Object> tag) {
        this.material = material;
        this.tag = tag;
    }

    static Meta of(Material material, Map<String, Object> tag) {
        switch(material) {
            case SKULL_ITEM:
                return new Metas.Skull(material, tag);
            case WRITTEN_BOOK:
            case BOOK_AND_QUILL:
                return new Metas.Book(material, tag);
            case LEATHER_HELMET:
            case LEATHER_CHESTPLATE:
            case LEATHER_LEGGINGS:
            case LEATHER_BOOTS:
                return new Metas.Leather(material, tag);
            case POTION:
                return new Metas.Potion(material, tag);
            case ENCHANTED_BOOK:
                return new Metas.EnchantedBook(material, tag);
            case FIREWORK:
                return new Metas.Rocket(material, tag);
            case FIREWORK_CHARGE:
                return new Metas.Charge(material, tag);
            case MAP:
                return new Metas.Map(material, tag);
            case BANNER:
                return new Metas.Banner(material, tag);
            case CHEST:
            case TRAPPED_CHEST:
            case FURNACE:
            case DISPENSER:
            case DROPPER:
            case HOPPER:
            case SIGN:
            case MOB_SPAWNER:
            case BREWING_STAND_ITEM:
            case COMMAND:
                return new Metas.Block(material, tag);
            default:
                return new Meta(material, tag);
        }
    }

    Map<String, Object> part(String name) {
        return Nbt.map(tag.get(name));
    }

    void put(String name, Object value) {
        boolean empty = value == null || value instanceof Map && ((Map<?, ?>) value).isEmpty() || value instanceof List && ((List<?>) value).isEmpty();
        if(empty) {
            tag.remove(name);
            return;
        }

        tag.put(name, value);
    }

    void putInside(String group, String name, Object value) {
        Map<String, Object> inner = part(group);
        inner.put(name, value);
        if(value == null) {
            inner.remove(name);
        }

        put(group, inner);
    }

    @Override
    public boolean hasDisplayName() {
        return part("display").get("Name") instanceof String;
    }

    @Override
    public String getDisplayName() {
        return (String) part("display").get("Name");
    }

    @Override
    public void setDisplayName(String name) {
        putInside("display", "Name", name == null || name.isEmpty() ? null : name);
    }

    @Override
    public boolean hasLore() {
        return part("display").containsKey("Lore");
    }

    @Override
    public List<String> getLore() {
        return hasLore() ? new ArrayList<>(Nbt.<String>list(part("display").get("Lore"))) : null;
    }

    @Override
    public void setLore(List<String> lore) {
        List<String> lines = new ArrayList<>();
        if(lore != null) {
            lore.forEach(line -> lines.add(line == null ? "" : line));
        }

        putInside("display", "Lore", lines.isEmpty() ? null : lines);
    }

    Map<Enchantment, Integer> readEnchants(String group) {
        Map<Enchantment, Integer> ret = new LinkedHashMap<>();
        for(Object entry : Nbt.list(tag.get(group))) {
            Enchantment kind = Enchantment.getById(Nbt.number(Nbt.map(entry).get("id"), -1));
            if(kind != null) {
                ret.put(kind, Nbt.number(Nbt.map(entry).get("lvl"), 1));
            }
        }

        return ret;
    }

    void writeEnchants(String group, Map<Enchantment, Integer> enchants) {
        List<Object> list = new ArrayList<>();
        enchants.forEach((kind, level) -> {
            Map<String, Object> entry = new LinkedHashMap<>();
            entry.put("id", (short) kind.getId());
            entry.put("lvl", level.shortValue());
            list.add(entry);
        });
        put(group, list);
    }

    boolean enchant(String group, Enchantment kind, int level, boolean unsafe) {
        if(!unsafe && (level < kind.getStartLevel() || level > kind.getMaxLevel())) {
            return false;
        }

        Map<Enchantment, Integer> enchants = readEnchants(group);
        Integer before = enchants.put(kind, level);
        writeEnchants(group, enchants);

        return before == null || before != level;
    }

    boolean disenchant(String group, Enchantment kind) {
        Map<Enchantment, Integer> enchants = readEnchants(group);
        boolean ret = enchants.remove(kind) != null;
        writeEnchants(group, enchants);

        return ret;
    }

    @Override
    public boolean hasEnchants() {
        return !getEnchants().isEmpty();
    }

    @Override
    public boolean hasEnchant(Enchantment kind) {
        return getEnchants().containsKey(kind);
    }

    @Override
    public int getEnchantLevel(Enchantment kind) {
        return getEnchants().getOrDefault(kind, 0);
    }

    @Override
    public Map<Enchantment, Integer> getEnchants() {
        return readEnchants(WORN);
    }

    @Override
    public boolean addEnchant(Enchantment kind, int level, boolean unsafe) {
        return enchant(WORN, kind, level, unsafe);
    }

    @Override
    public boolean removeEnchant(Enchantment kind) {
        return disenchant(WORN, kind);
    }

    @Override
    public boolean hasConflictingEnchant(Enchantment kind) {
        return getEnchants().keySet().stream().anyMatch(kind::conflictsWith);
    }

    private void changeFlags(int mask, boolean on) {
        int before = Nbt.number(tag.get(HIDDEN), 0);
        int after = on ? before | mask : before & ~mask;
        put(HIDDEN, after == 0 ? null : (Object) after);
    }

    private static int mask(ItemFlag... flags) {
        int ret = 0;
        for(ItemFlag flag : flags) {
            ret |= 1 << flag.ordinal();
        }

        return ret;
    }

    @Override
    public void addItemFlags(ItemFlag... flags) {
        changeFlags(mask(flags), true);
    }

    @Override
    public void removeItemFlags(ItemFlag... flags) {
        changeFlags(mask(flags), false);
    }

    @Override
    public Set<ItemFlag> getItemFlags() {
        Set<ItemFlag> ret = EnumSet.allOf(ItemFlag.class);
        ret.removeIf(flag -> !hasItemFlag(flag));

        return ret;
    }

    @Override
    public boolean hasItemFlag(ItemFlag flag) {
        return (Nbt.number(tag.get(HIDDEN), 0) & mask(flag)) != 0;
    }

    @Override
    public boolean hasRepairCost() {
        return tag.containsKey(COST);
    }

    @Override
    public int getRepairCost() {
        return Nbt.number(tag.get(COST), 0);
    }

    @Override
    public void setRepairCost(int cost) {
        put(COST, cost == 0 ? null : (Object) cost);
    }

    @Override
    public ItemMeta.Spigot spigot() {
        return new ItemMeta.Spigot() {
            @Override
            public void setUnbreakable(boolean unbreakable) {
                put("Unbreakable", unbreakable ? (Object) (byte) 1 : null);
            }

            @Override
            public boolean isUnbreakable() {
                return Nbt.flag(tag.get("Unbreakable"));
            }
        };
    }

    Meta copy() {
        return of(material, Nbt.map(Nbt.copy(tag)));
    }

    @Override
    public Meta clone() {
        return copy();
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Meta && ((Meta) other).tag.equals(tag);
    }

    @Override
    public int hashCode() {
        return tag.hashCode();
    }

    @Override
    public String toString() {
        return "ItemMeta" + tag;
    }

    static void register() {
        ConfigurationSerialization.registerClass(Saved.class, "ItemMeta");
    }

    @Override
    public Map<String, Object> serialize() {
        Map<String, Object> ret = new LinkedHashMap<>();
        ret.put(ConfigurationSerialization.SERIALIZED_TYPE_KEY, "ItemMeta");
        ret.put("meta-type", "UNSPECIFIC");
        Map<String, Object> rest = Nbt.map(Nbt.copy(tag));
        Map<String, Object> display = Nbt.map(rest.get("display"));
        copyInto(ret, "display-name", display.remove("Name"));
        copyInto(ret, "lore", display.remove("Lore"));
        if(display.isEmpty()) {
            rest.remove("display");
        }

        if(hasEnchants()) {
            Map<String, Object> levels = new LinkedHashMap<>();
            getEnchants().forEach((kind, level) -> levels.put(kind.getName(), level));
            ret.put("enchants", levels);
        }

        rest.remove(WORN);
        copyInto(ret, "repair-cost", rest.remove(COST));
        List<String> flags = new ArrayList<>();
        getItemFlags().forEach(flag -> flags.add(flag.name()));
        copyInto(ret, "ItemFlags", flags.isEmpty() ? null : flags);
        rest.remove(HIDDEN);
        ret.put("material", material.name());
        if(!rest.isEmpty()) {
            ret.put("gravel", Base64.getEncoder().encodeToString(Nbt.pack(rest)));
        }

        return ret;
    }

    private static void copyInto(Map<String, Object> target, String name, Object value) {
        if(value != null) {
            target.put(name, value);
        }
    }

    public abstract static class Saved implements ConfigurationSerializable {
        public static ConfigurationSerializable deserialize(Map<String, Object> saved) {
            Map<String, Object> rest = new LinkedHashMap<>();
            if(saved.get("gravel") instanceof String) {
                rest = Nbt.map(Nbt.unpack(Base64.getDecoder().decode((String) saved.get("gravel")))[0]);
            }

            Meta ret = of(materialOf(saved), rest);
            ret.setDisplayName((String) saved.get("display-name"));
            ret.setLore(Nbt.list(saved.get("lore")));
            enchants(saved.get("enchants")).forEach((kind, level) -> ret.addEnchant(kind, level, true));
            ret.setRepairCost(Nbt.number(saved.get("repair-cost"), ret.getRepairCost()));
            for(Object flag : asCollection(saved.get("ItemFlags"))) {
                ret.addItemFlags(ItemFlag.valueOf(flag.toString()));
            }

            ret.spigot().setUnbreakable(ret.spigot().isUnbreakable() || Boolean.TRUE.equals(saved.get("Unbreakable")));
            ret.load(saved);

            return ret;
        }

        private static Material materialOf(Map<String, Object> saved) {
            Material known = Material.getMaterial(String.valueOf(saved.get("material")));
            if(known != null) {
                return known;
            }

            switch(String.valueOf(saved.get("meta-type"))) {
                case "SKULL":
                    return Material.SKULL_ITEM;
                case "BOOK":
                    return Material.BOOK_AND_QUILL;
                case "BOOK_SIGNED":
                    return Material.WRITTEN_BOOK;
                case "LEATHER_ARMOR":
                    return Material.LEATHER_CHESTPLATE;
                case "POTION":
                    return Material.POTION;
                case "ENCHANTED":
                    return Material.ENCHANTED_BOOK;
                case "FIREWORK":
                    return Material.FIREWORK;
                case "FIREWORK_EFFECT":
                    return Material.FIREWORK_CHARGE;
                case "MAP":
                    return Material.MAP;
                case "BANNER":
                    return Material.BANNER;
                default:
                    return Material.STONE;
            }
        }

        static Iterable<?> asCollection(Object value) {
            return value instanceof Iterable ? (Iterable<?>) value : new ArrayList<>();
        }

        static Map<Enchantment, Integer> enchants(Object value) {
            Map<Enchantment, Integer> ret = new LinkedHashMap<>();
            Nbt.map(value).forEach((name, level) -> {
                Enchantment kind = Enchantment.getByName(name);
                if(kind != null) {
                    ret.put(kind, Nbt.number(level, 1));
                }
            });

            return ret;
        }
    }

    void load(Map<String, Object> saved) {
    }
}
