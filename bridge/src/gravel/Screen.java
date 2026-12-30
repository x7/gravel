package gravel;

import java.util.Map;
import org.bukkit.GameMode;
import org.bukkit.entity.HumanEntity;
import org.bukkit.event.inventory.InventoryType;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.InventoryView;

public final class Screen extends InventoryView {
    private final Person person;
    private final Box top;

    Screen(Person person, Box top) {
        this.person = person;
        this.top = top;
    }

    static Screen of(Person person) {
        Map<String, Object> window = Host.call("window.info", person.getEntityId());
        InventoryType type = InventoryType.valueOf((String) window.get("type"));

        return new Screen(person, Box.of(type, (int[]) window.get("ref")).titled((String) window.get("title")));
    }

    @Override
    public Inventory getTopInventory() {
        return top;
    }

    @Override
    public Inventory getBottomInventory() {
        return person.getInventory();
    }

    @Override
    public HumanEntity getPlayer() {
        return person;
    }

    @Override
    public InventoryType getType() {
        boolean creative = top.getType() == InventoryType.CRAFTING && person.getGameMode() == GameMode.CREATIVE;

        return creative ? InventoryType.CREATIVE : top.getType();
    }
}
