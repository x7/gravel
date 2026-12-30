package gravel;

import java.util.Arrays;
import java.util.stream.IntStream;
import org.bukkit.block.BrewingStand;
import org.bukkit.block.DoubleChest;
import org.bukkit.block.Furnace;
import org.bukkit.entity.HumanEntity;
import org.bukkit.event.inventory.InventoryType;
import org.bukkit.inventory.AnvilInventory;
import org.bukkit.inventory.BeaconInventory;
import org.bukkit.inventory.BrewerInventory;
import org.bukkit.inventory.CraftingInventory;
import org.bukkit.inventory.DoubleChestInventory;
import org.bukkit.inventory.EnchantingInventory;
import org.bukkit.inventory.FurnaceInventory;
import org.bukkit.inventory.HorseInventory;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.PlayerInventory;
import org.bukkit.inventory.Recipe;

final class Boxes {
    private static final int BOOTS = 36;

    private Boxes() {
    }

    public static final class Pockets extends Box implements PlayerInventory {
        private final int owner;

        Pockets(int owner) {
            super(InventoryType.PLAYER, PLAYER, owner);
            this.owner = owner;
        }

        @Override
        public int getSize() {
            return BOOTS;
        }

        @Override
        int actual(int slot) {
            return slot >= BOOTS && slot < BOOTS + 4 ? BOOTS * 2 + 3 - slot : slot;
        }

        @Override
        public ItemStack[] getArmorContents() {
            return IntStream.range(0, 4).mapToObj(slot -> getItem(BOOTS + slot)).toArray(ItemStack[]::new);
        }

        @Override
        public void setArmorContents(ItemStack[] stacks) {
            for(int slot = 0; slot < 4; slot++) {
                setItem(BOOTS + slot, stacks != null && slot < stacks.length ? stacks[slot] : null);
            }
        }

        @Override
        public ItemStack getHelmet() {
            return getItem(BOOTS + 3);
        }

        @Override
        public ItemStack getChestplate() {
            return getItem(BOOTS + 2);
        }

        @Override
        public ItemStack getLeggings() {
            return getItem(BOOTS + 1);
        }

        @Override
        public ItemStack getBoots() {
            return getItem(BOOTS);
        }

        @Override
        public void setHelmet(ItemStack stack) {
            setItem(BOOTS + 3, stack);
        }

        @Override
        public void setChestplate(ItemStack stack) {
            setItem(BOOTS + 2, stack);
        }

        @Override
        public void setLeggings(ItemStack stack) {
            setItem(BOOTS + 1, stack);
        }

        @Override
        public void setBoots(ItemStack stack) {
            setItem(BOOTS, stack);
        }

        @Override
        public ItemStack getItemInHand() {
            return getItem(getHeldItemSlot());
        }

        @Override
        public void setItemInHand(ItemStack stack) {
            setItem(getHeldItemSlot(), stack);
        }

        @Override
        public int getHeldItemSlot() {
            return Host.number("player.get", owner, "held");
        }

        @Override
        public void setHeldItemSlot(int slot) {
            Host.post("player.set", owner, "held", slot);
        }

        @Override
        public int clear(int id, int data) {
            int ret = 0;
            for(int slot = 0; slot < BOOTS + 4; slot++) {
                ItemStack stack = peek(slot);
                boolean fits = stack != null && (id < 0 || stack.getTypeId() == id) && (data < 0 || stack.getDurability() == data);
                if(fits) {
                    ret += stack.getAmount();
                    clear(slot);
                }
            }

            return ret;
        }

        @Override
        public HumanEntity getHolder() {
            return Beings.person(owner);
        }
    }

    public static final class Pair extends Box implements DoubleChestInventory {
        Pair(int... ref) {
            super(InventoryType.CHEST, ref);
        }

        private Inventory half(int side) {
            int[] spot = Host.call("box.half", ref, side);

            return Box.fromBlock(spot);
        }

        @Override
        public Inventory getLeftSide() {
            return half(0);
        }

        @Override
        public Inventory getRightSide() {
            return half(1);
        }

        @Override
        public DoubleChest getHolder() {
            return new DoubleChest(this);
        }
    }

    public static final class Oven extends Box implements FurnaceInventory {
        Oven(int... ref) {
            super(InventoryType.FURNACE, ref);
        }

        @Override
        public ItemStack getSmelting() {
            return getItem(0);
        }

        @Override
        public ItemStack getFuel() {
            return getItem(1);
        }

        @Override
        public ItemStack getResult() {
            return getItem(2);
        }

        @Override
        public void setSmelting(ItemStack stack) {
            setItem(0, stack);
        }

        @Override
        public void setFuel(ItemStack stack) {
            setItem(1, stack);
        }

        @Override
        public void setResult(ItemStack stack) {
            setItem(2, stack);
        }

        @Override
        public Furnace getHolder() {
            return (Furnace) super.getHolder();
        }
    }

    public static final class Grid extends Box implements CraftingInventory {
        Grid(InventoryType type, int... ref) {
            super(type, ref);
        }

        @Override
        public ItemStack getResult() {
            return getItem(0);
        }

        @Override
        public void setResult(ItemStack stack) {
            setItem(0, stack);
        }

        @Override
        public ItemStack[] getMatrix() {
            return Arrays.copyOfRange(getContents(), 1, getSize());
        }

        @Override
        public void setMatrix(ItemStack[] stacks) {
            for(int slot = 1; slot < getSize(); slot++) {
                setItem(slot, slot <= stacks.length ? stacks[slot - 1] : null);
            }
        }

        @Override
        public Recipe getRecipe() {
            return Recipes.making(getResult(), getMatrix());
        }
    }

    public static final class Smithy extends Box implements AnvilInventory {
        Smithy(int... ref) {
            super(InventoryType.ANVIL, ref);
        }
    }

    public static final class Light extends Box implements BeaconInventory {
        Light(int... ref) {
            super(InventoryType.BEACON, ref);
        }

        @Override
        public void setItem(ItemStack stack) {
            setItem(0, stack);
        }

        @Override
        public ItemStack getItem() {
            return getItem(0);
        }
    }

    public static final class Table extends Box implements EnchantingInventory {
        Table(int... ref) {
            super(InventoryType.ENCHANTING, ref);
        }

        @Override
        public void setItem(ItemStack stack) {
            setItem(0, stack);
        }

        @Override
        public ItemStack getItem() {
            return getItem(0);
        }

        @Override
        public void setSecondary(ItemStack stack) {
            setItem(1, stack);
        }

        @Override
        public ItemStack getSecondary() {
            return getItem(1);
        }
    }

    public static final class Still extends Box implements BrewerInventory {
        Still(int... ref) {
            super(InventoryType.BREWING, ref);
        }

        @Override
        public ItemStack getIngredient() {
            return getItem(3);
        }

        @Override
        public void setIngredient(ItemStack stack) {
            setItem(3, stack);
        }

        @Override
        public BrewingStand getHolder() {
            return (BrewingStand) super.getHolder();
        }
    }

    public static final class Stable extends Box implements HorseInventory {
        Stable(int... ref) {
            super(InventoryType.CHEST, ref);
        }

        @Override
        public ItemStack getSaddle() {
            return getItem(0);
        }

        @Override
        public ItemStack getArmor() {
            return getItem(1);
        }

        @Override
        public void setSaddle(ItemStack stack) {
            setItem(0, stack);
        }

        @Override
        public void setArmor(ItemStack stack) {
            setItem(1, stack);
        }
    }
}
