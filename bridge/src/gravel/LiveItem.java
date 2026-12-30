package gravel;

import java.util.function.Supplier;
import org.bukkit.Material;
import org.bukkit.enchantments.Enchantment;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.meta.ItemMeta;
import org.bukkit.material.MaterialData;

public final class LiveItem extends ItemStack {
    private final Box box;
    private final int slot;
    private boolean ready;

    private LiveItem(Box box, int slot) {
        super(0);
        this.box = box;
        this.slot = slot;
    }

    static ItemStack of(Box box, int slot, Object saved) {
        LiveItem ret = new LiveItem(box, slot);
        if(Items.fill(ret, saved) == null) {
            return null;
        }

        ret.ready = true;

        return ret;
    }

    private <T> T change(Supplier<T> change) {
        if(!ready) {
            return change.get();
        }

        ready = false;
        Object before = Items.write(this);
        T ret = change.get();
        ready = true;
        if(before.equals(Items.write(box.peek(slot)))) {
            box.write(slot, this);
        }

        return ret;
    }

    @Override
    public void setTypeId(int id) {
        change(() -> {
            super.setTypeId(id);

            return null;
        });
    }

    @Override
    public void setType(Material material) {
        change(() -> {
            super.setType(material);

            return null;
        });
    }

    @Override
    public void setAmount(int amount) {
        change(() -> {
            super.setAmount(amount);

            return null;
        });
    }

    @Override
    public void setDurability(short durability) {
        change(() -> {
            super.setDurability(durability);

            return null;
        });
    }

    @Override
    public void setData(MaterialData data) {
        change(() -> {
            super.setData(data);

            return null;
        });
    }

    @Override
    public boolean setItemMeta(ItemMeta meta) {
        return change(() -> super.setItemMeta(meta));
    }

    @Override
    public void addUnsafeEnchantment(Enchantment kind, int level) {
        change(() -> {
            super.addUnsafeEnchantment(kind, level);

            return null;
        });
    }

    @Override
    public int removeEnchantment(Enchantment kind) {
        return change(() -> super.removeEnchantment(kind));
    }

    @Override
    public ItemStack clone() {
        return new ItemStack(this);
    }
}
