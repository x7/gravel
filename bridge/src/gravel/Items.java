package gravel;

import java.util.Arrays;
import java.util.Collection;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;
import org.bukkit.Color;
import org.bukkit.Material;
import org.bukkit.inventory.ItemFactory;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.meta.ItemMeta;

public final class Items implements ItemFactory {
    static final Items FACTORY = new Items();
    private static final Color LEATHER = Color.fromRGB(0xa06540);

    static boolean isEmpty(ItemStack stack) {
        return stack == null || stack.getTypeId() <= 0 || stack.getAmount() <= 0;
    }

    static Map<String, Object> write(ItemStack stack) {
        Map<String, Object> ret = new LinkedHashMap<>();
        if(isEmpty(stack)) {
            return ret;
        }

        ret.put("id", (short) stack.getTypeId());
        ret.put("Count", (byte) Math.min(stack.getAmount(), 127));
        ret.put("Damage", stack.getDurability());
        if(stack.hasItemMeta()) {
            ret.put("tag", ((Meta) stack.getItemMeta()).tag);
        }

        return ret;
    }

    static List<Object> writeAll(ItemStack[] stacks) {
        return Arrays.stream(stacks).map(Items::write).collect(Collectors.toList());
    }

    static ItemStack read(Object value) {
        return fill(new ItemStack(0), value);
    }

    static ItemStack fill(ItemStack ret, Object value) {
        Map<String, Object> saved = Nbt.map(value);
        if(saved.isEmpty()) {
            return null;
        }

        ret.setTypeId(Nbt.number(saved.get("id"), 0));
        ret.setAmount(Nbt.number(saved.get("Count"), 1));
        ret.setDurability((short) Nbt.number(saved.get("Damage"), 0));
        if(saved.containsKey("tag")) {
            ret.setItemMeta(Meta.of(ret.getType(), Nbt.map(saved.get("tag"))));
        }

        return ret;
    }

    static ItemStack[] readAll(Object value) {
        return Nbt.list(value).stream().map(Items::read).toArray(ItemStack[]::new);
    }

    static List<ItemStack> readList(Object value) {
        return Arrays.stream(readAll(value)).filter(stack -> stack != null).collect(Collectors.toList());
    }

    static List<Object> writeList(Collection<ItemStack> stacks) {
        return stacks.stream().filter(stack -> !isEmpty(stack)).map(Items::write).collect(Collectors.toList());
    }

    @Override
    public ItemMeta getItemMeta(Material material) {
        return material == null || material == Material.AIR ? null : Meta.of(material, new LinkedHashMap<>());
    }

    @Override
    public boolean isApplicable(ItemMeta meta, ItemStack stack) {
        return stack != null && isApplicable(meta, stack.getType());
    }

    @Override
    public boolean isApplicable(ItemMeta meta, Material material) {
        return material != null && material != Material.AIR && meta instanceof Meta;
    }

    @Override
    public boolean equals(ItemMeta first, ItemMeta second) {
        return tagOf(first).equals(tagOf(second));
    }

    private static Map<String, Object> tagOf(ItemMeta meta) {
        return meta == null ? new LinkedHashMap<>() : ((Meta) meta).tag;
    }

    @Override
    public ItemMeta asMetaFor(ItemMeta meta, ItemStack stack) {
        return asMetaFor(meta, stack.getType());
    }

    @Override
    public ItemMeta asMetaFor(ItemMeta meta, Material material) {
        return meta == null || material == Material.AIR ? null : Meta.of(material, Nbt.map(Nbt.copy(tagOf(meta))));
    }

    @Override
    public Color getDefaultLeatherColor() {
        return LEATHER;
    }
}
