package gravel;

import java.util.stream.IntStream;
import org.bukkit.entity.Entity;
import org.bukkit.inventory.EntityEquipment;
import org.bukkit.inventory.ItemStack;

public final class Outfit implements EntityEquipment {
    private static final int HAND = 0;
    private static final int BOOTS = 1;
    private static final int LEGGINGS = 2;
    private static final int CHESTPLATE = 3;
    private static final int HELMET = 4;
    private final Being being;

    Outfit(Being being) {
        this.being = being;
    }

    private ItemStack get(int slot) {
        return Items.read(Host.call("entity.worn", being.id, slot));
    }

    private void set(int slot, ItemStack stack) {
        Host.post("entity.wear", being.id, slot, Items.write(stack));
    }

    private float chance(int slot) {
        return (float) Host.decimal("entity.chance", being.id, slot);
    }

    private void setChance(int slot, float chance) {
        Host.post("entity.set_chance", being.id, slot, chance);
    }

    @Override
    public ItemStack getItemInHand() {
        return get(HAND);
    }

    @Override
    public void setItemInHand(ItemStack stack) {
        set(HAND, stack);
    }

    @Override
    public ItemStack getHelmet() {
        return get(HELMET);
    }

    @Override
    public void setHelmet(ItemStack stack) {
        set(HELMET, stack);
    }

    @Override
    public ItemStack getChestplate() {
        return get(CHESTPLATE);
    }

    @Override
    public void setChestplate(ItemStack stack) {
        set(CHESTPLATE, stack);
    }

    @Override
    public ItemStack getLeggings() {
        return get(LEGGINGS);
    }

    @Override
    public void setLeggings(ItemStack stack) {
        set(LEGGINGS, stack);
    }

    @Override
    public ItemStack getBoots() {
        return get(BOOTS);
    }

    @Override
    public void setBoots(ItemStack stack) {
        set(BOOTS, stack);
    }

    @Override
    public ItemStack[] getArmorContents() {
        return IntStream.rangeClosed(BOOTS, HELMET).mapToObj(this::get).toArray(ItemStack[]::new);
    }

    @Override
    public void setArmorContents(ItemStack[] stacks) {
        for(int slot = BOOTS; slot <= HELMET; slot++) {
            set(slot, slot <= stacks.length ? stacks[slot - 1] : null);
        }
    }

    @Override
    public void clear() {
        IntStream.rangeClosed(HAND, HELMET).forEach(slot -> set(slot, null));
    }

    @Override
    public float getItemInHandDropChance() {
        return chance(HAND);
    }

    @Override
    public void setItemInHandDropChance(float chance) {
        setChance(HAND, chance);
    }

    @Override
    public float getHelmetDropChance() {
        return chance(HELMET);
    }

    @Override
    public void setHelmetDropChance(float chance) {
        setChance(HELMET, chance);
    }

    @Override
    public float getChestplateDropChance() {
        return chance(CHESTPLATE);
    }

    @Override
    public void setChestplateDropChance(float chance) {
        setChance(CHESTPLATE, chance);
    }

    @Override
    public float getLeggingsDropChance() {
        return chance(LEGGINGS);
    }

    @Override
    public void setLeggingsDropChance(float chance) {
        setChance(LEGGINGS, chance);
    }

    @Override
    public float getBootsDropChance() {
        return chance(BOOTS);
    }

    @Override
    public void setBootsDropChance(float chance) {
        setChance(BOOTS, chance);
    }

    @Override
    public Entity getHolder() {
        return being.self;
    }
}
