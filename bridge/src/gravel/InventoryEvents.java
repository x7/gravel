package gravel;

import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.IntStream;
import org.bukkit.enchantments.Enchantment;
import org.bukkit.entity.Item;
import org.bukkit.event.Event;
import org.bukkit.event.enchantment.EnchantItemEvent;
import org.bukkit.event.enchantment.PrepareItemEnchantEvent;
import org.bukkit.event.inventory.BrewEvent;
import org.bukkit.event.inventory.ClickType;
import org.bukkit.event.inventory.CraftItemEvent;
import org.bukkit.event.inventory.FurnaceBurnEvent;
import org.bukkit.event.inventory.FurnaceExtractEvent;
import org.bukkit.event.inventory.FurnaceSmeltEvent;
import org.bukkit.event.inventory.InventoryAction;
import org.bukkit.event.inventory.InventoryClickEvent;
import org.bukkit.event.inventory.InventoryCloseEvent;
import org.bukkit.event.inventory.InventoryCreativeEvent;
import org.bukkit.event.inventory.InventoryDragEvent;
import org.bukkit.event.inventory.InventoryMoveItemEvent;
import org.bukkit.event.inventory.InventoryOpenEvent;
import org.bukkit.event.inventory.InventoryPickupItemEvent;
import org.bukkit.event.inventory.InventoryType;
import org.bukkit.event.inventory.PrepareItemCraftEvent;
import org.bukkit.inventory.BrewerInventory;
import org.bukkit.inventory.CraftingInventory;
import org.bukkit.inventory.InventoryView;
import org.bukkit.inventory.ItemStack;

final class InventoryEvents {
    private InventoryEvents() {
    }

    static void register() {
        Events.raw("click", InventoryEvents::click, InventoryClickEvent.class, CraftItemEvent.class);
        Events.raw("drag", InventoryEvents::drag, InventoryDragEvent.class);
        Events.add("creative", InventoryCreativeEvent.class, args -> new InventoryCreativeEvent(view(args),
            slotKind(args.text(1)), args.number(2), args.item(3)), event -> Events.unless(event, Items.write(event.getCursor())));
        Events.add("open", InventoryOpenEvent.class, args -> new InventoryOpenEvent(view(args)));
        Events.raw("close", InventoryEvents::close);
        Events.raw("prepare_craft", InventoryEvents::prepare, PrepareItemCraftEvent.class);
        Events.raw("enchant", InventoryEvents::enchant, EnchantItemEvent.class);
        Events.raw("prepare_enchant", InventoryEvents::offer, PrepareItemEnchantEvent.class);

        Events.add("furnace_burn", FurnaceBurnEvent.class, args -> new FurnaceBurnEvent(args.block(0), args.item(1), args.number(2)),
            event -> event.isCancelled() ? -1 : event.isBurning() ? event.getBurnTime() : 0);
        Events.add("smelt", FurnaceSmeltEvent.class, args -> new FurnaceSmeltEvent(args.block(0), args.item(1), args.item(2)),
            event -> Events.unless(event, Items.write(event.getResult())));
        Events.add("extract", FurnaceExtractEvent.class, args -> new FurnaceExtractEvent(args.person(0), args.block(1),
            Events.material(args.number(2)), args.number(3), args.number(4)), FurnaceExtractEvent::getExpToDrop);
        Events.add("brew", BrewEvent.class, args -> new BrewEvent(args.block(0), (BrewerInventory) Box.fromBlock((int[]) args.get(0))));
        Events.add("hopper_move", InventoryMoveItemEvent.class, args -> new InventoryMoveItemEvent(box(args, 0), args.item(2), box(args, 3),
            args.flag(5)), event -> Events.unless(event, Items.write(event.getItem())));
        Events.add("hopper_pickup", InventoryPickupItemEvent.class,
            args -> new InventoryPickupItemEvent(box(args, 0), (Item) args.entity(2)));
    }

    private static Box box(Args args, int index) {
        return Box.of(InventoryType.valueOf(args.text(index)), (int[]) args.get(index + 1));
    }

    private static InventoryView view(Args args) {
        return args.person(0).getOpenInventory();
    }

    private static InventoryType.SlotType slotKind(String name) {
        return InventoryType.SlotType.valueOf(name);
    }

    private static Object close(Args args) {
        Person person = args.person(0);
        if(person == null) {
            return null;
        }

        if(args.flag(1)) {
            Events.fire(new InventoryCloseEvent(person.getOpenInventory()));
        }

        person.forgetView();

        return null;
    }

    private static Object click(Args args) {
        InventoryView view = view(args);
        ClickType click = ClickType.valueOf(args.text(3));
        InventoryAction action = InventoryAction.valueOf(args.text(4));
        InventoryType.SlotType kind = slotKind(args.text(2));
        boolean crafts = kind == InventoryType.SlotType.RESULT && view.getTopInventory() instanceof CraftingInventory;
        InventoryClickEvent event = crafts
            ? new CraftItemEvent(((CraftingInventory) view.getTopInventory()).getRecipe(), view, kind, args.number(1), click, action, args.number(5))
            : new InventoryClickEvent(view, kind, args.number(1), click, action, args.number(5));
        Events.fire(event);

        return event.getResult() == Event.Result.DENY ? true : null;
    }

    private static Object drag(Args args) {
        Map<Integer, ItemStack> added = new LinkedHashMap<>();
        List<Integer> slots = args.list(1);
        List<ItemStack> stacks = Items.readList(args.get(2));
        for(int idx = 0; idx < slots.size(); idx++) {
            added.put(slots.get(idx), stacks.get(idx));
        }

        InventoryDragEvent event = new InventoryDragEvent(view(args), args.item(3), args.item(4), args.flag(5), added);
        Events.fire(event);

        return Events.unless(event, Events.reply("cursor", Items.write(event.getCursor())));
    }

    private static Object prepare(Args args) {
        CraftingInventory grid = (CraftingInventory) view(args).getTopInventory();
        Events.fire(new PrepareItemCraftEvent(grid, view(args), args.flag(1)));

        return null;
    }

    private static Object enchant(Args args) {
        Map<Enchantment, Integer> wanted = new HashMap<>();
        List<Integer> kinds = args.list(4);
        for(int idx = 0; idx < kinds.size(); idx += 2) {
            wanted.put(Enchantment.getById(kinds.get(idx)), kinds.get(idx + 1));
        }

        EnchantItemEvent event = new EnchantItemEvent(args.person(0), view(args), args.block(1), args.item(2), args.number(3), wanted, args.number(5));
        Events.fire(event);
        int[] chosen = event.getEnchantsToAdd().entrySet().stream()
            .flatMapToInt(entry -> IntStream.of(entry.getKey().getId(), entry.getValue())).toArray();

        return Events.unless(event, Events.reply("kinds", chosen, "cost", event.getExpLevelCost()));
    }

    private static Object offer(Args args) {
        int[] costs = (int[]) args.get(3);
        PrepareItemEnchantEvent event = new PrepareItemEnchantEvent(args.person(0), view(args), args.block(1), args.item(2), costs, args.number(4));
        Events.fire(event);

        return Events.unless(event, costs);
    }
}
