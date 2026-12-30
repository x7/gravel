package gravel;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import org.bukkit.Achievement;
import org.bukkit.Material;
import org.bukkit.Statistic;
import org.bukkit.UnsafeValues;
import org.bukkit.inventory.ItemStack;
import org.bukkit.util.StringUtil;

public final class Unsafe implements UnsafeValues {
    static final Unsafe VALUES = new Unsafe();

    private Unsafe() {
    }

    @Override
    public Material getMaterialFromInternalName(String name) {
        return Material.getMaterial(Host.number("kinds.item_id", name));
    }

    private static List<String> matches(String token, Stream<String> names, List<String> into) {
        return StringUtil.copyPartialMatches(token, names.collect(Collectors.toList()), into == null ? new ArrayList<>() : into);
    }

    @Override
    public List<String> tabCompleteInternalMaterialName(String token, List<String> into) {
        return matches(token, Arrays.stream(Material.values()).map(material -> "minecraft:" + Sounds.itemName(material.getId())), into);
    }

    @Override
    public ItemStack modifyItemStack(ItemStack stack, String tag) {
        Object read = Host.call("text.tag", tag);
        if(read != null) {
            stack.setItemMeta(Meta.of(stack.getType(), Nbt.map(read)));
        }

        return stack;
    }

    @Override
    public Statistic getStatisticFromInternalName(String name) {
        return Sounds.statOf(name);
    }

    @Override
    public Achievement getAchievementFromInternalName(String name) {
        return Sounds.goalOf(name.replaceFirst("^achievement\\.", ""));
    }

    @Override
    public List<String> tabCompleteInternalStatisticOrAchievementName(String token, List<String> into) {
        return matches(token, Arrays.stream(Achievement.values()).map(goal -> "achievement." + Sounds.goalName(goal)), into);
    }
}
