package gravel;

import java.lang.ref.WeakReference;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.ListIterator;
import java.util.Map;
import java.util.Objects;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Predicate;
import java.util.stream.Collectors;
import java.util.stream.IntStream;
import org.bukkit.Bukkit;
import org.bukkit.Material;
import org.bukkit.entity.EntityType;
import org.bukkit.entity.HumanEntity;
import org.bukkit.event.inventory.InventoryType;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.InventoryHolder;
import org.bukkit.inventory.ItemStack;

public class Box implements Inventory {
    static final int PLAYER = 0;
    static final int ENDER = 1;
    static final int BLOCK = 2;
    static final int ENTITY = 3;
    static final int CUSTOM = 4;
    static final int WINDOW = 5;
    static final int DOUBLE = 6;

    private static final Map<Integer, WeakReference<Box>> OPEN = new ConcurrentHashMap<>();

    final int[] ref;
    final InventoryType type;
    private String title;
    private InventoryHolder holder;
    private int stackLimit = 64;

    Box(InventoryType type, int... ref) {
        this.type = type;
        this.ref = ref;
        title = type.getDefaultTitle();
    }

    static Box create(InventoryHolder holder, InventoryType type, int size, String title) {
        int id = Host.number("box.create", size);
        Box ret = of(type, CUSTOM, id);
        ret.holder = holder;
        ret.title = title;
        OPEN.values().removeIf(known -> known.get() == null);
        OPEN.put(id, new WeakReference<>(ret));
        Trash.watch(ret, "box.drop", id);

        return ret;
    }

    static Box of(InventoryType type, int... ref) {
        WeakReference<Box> known = ref[0] == CUSTOM ? OPEN.get(ref[1]) : null;
        Box custom = known == null ? null : known.get();
        if(custom != null) {
            return custom;
        }

        if(ref[0] == PLAYER) {
            return new Boxes.Pockets(ref[1]);
        }

        if(ref[0] == DOUBLE) {
            return new Boxes.Pair(ref);
        }

        switch(type) {
            case FURNACE:
                return new Boxes.Oven(ref);
            case WORKBENCH:
            case CRAFTING:
                return new Boxes.Grid(type, ref);
            case ANVIL:
                return new Boxes.Smithy(ref);
            case ENCHANTING:
                return new Boxes.Table(ref);
            case BREWING:
                return new Boxes.Still(ref);
            case BEACON:
                return new Boxes.Light(ref);
            default:
                return ref[0] == ENTITY && isHorse(ref[1]) ? new Boxes.Stable(ref) : new Box(type, ref);
        }
    }

    private static boolean isHorse(int id) {
        return Beings.nameOf(EntityType.HORSE).equals(Host.call("entity.get", id, "kind"));
    }

    static Box fromBlock(int... spot) {
        String type = Host.call("box.type", spot);

        return type == null ? null : of(InventoryType.valueOf(type), BLOCK, spot[0], spot[1], spot[2], spot[3]);
    }

    Box titled(String text) {
        title = text;

        return this;
    }

    int actual(int slot) {
        return slot;
    }

    ItemStack peek(int slot) {
        return Items.read(Host.call("box.get", ref, actual(slot)));
    }

    void write(int slot, ItemStack stack) {
        Host.post("box.set", ref, actual(slot), Items.write(stack));
    }

    @Override
    public int getSize() {
        return Host.number("box.size", (Object) ref);
    }

    @Override
    public int getMaxStackSize() {
        return stackLimit;
    }

    @Override
    public void setMaxStackSize(int size) {
        stackLimit = size;
    }

    @Override
    public String getName() {
        return title;
    }

    @Override
    public String getTitle() {
        return title;
    }

    @Override
    public ItemStack getItem(int slot) {
        return LiveItem.of(this, slot, Host.call("box.get", ref, actual(slot)));
    }

    @Override
    public void setItem(int slot, ItemStack stack) {
        write(slot, stack);
    }

    private int limit(ItemStack stack) {
        return Math.max(1, Math.min(stackLimit, stack.getMaxStackSize()));
    }

    @Override
    public HashMap<Integer, ItemStack> addItem(ItemStack... stacks) {
        HashMap<Integer, ItemStack> ret = new HashMap<>();
        ItemStack[] contents = getContents();
        for(int idx = 0; idx < stacks.length; idx++) {
            int left = add(contents, Objects.requireNonNull(stacks[idx], "Item cannot be null"));
            if(left > 0) {
                ret.put(idx, sized(stacks[idx], left));
            }
        }

        return ret;
    }

    private static ItemStack sized(ItemStack stack, int amount) {
        ItemStack ret = stack.clone();
        ret.setAmount(amount);

        return ret;
    }

    private int add(ItemStack[] contents, ItemStack stack) {
        int left = stack.getAmount();
        for(boolean empty : new boolean[] {false, true}) {
            for(int slot = 0; slot < contents.length && left > 0; slot++) {
                left -= put(contents, slot, stack, left, empty);
            }
        }

        return left;
    }

    private int put(ItemStack[] contents, int slot, ItemStack stack, int left, boolean empty) {
        ItemStack there = contents[slot];
        boolean fits = empty ? there == null : there != null && there.isSimilar(stack);
        if(!fits) {
            return 0;
        }

        int before = there == null ? 0 : there.getAmount();
        int moved = Math.min(left, limit(stack) - before);
        if(moved <= 0) {
            return 0;
        }

        contents[slot] = sized(stack, before + moved);
        write(slot, contents[slot]);

        return moved;
    }

    @Override
    public HashMap<Integer, ItemStack> removeItem(ItemStack... stacks) {
        HashMap<Integer, ItemStack> ret = new HashMap<>();
        ItemStack[] contents = getContents();
        for(int idx = 0; idx < stacks.length; idx++) {
            int left = take(contents, stacks[idx]);
            if(left > 0) {
                ret.put(idx, sized(stacks[idx], left));
            }
        }

        return ret;
    }

    private int take(ItemStack[] contents, ItemStack stack) {
        int left = stack.getAmount();
        for(int slot = 0; slot < contents.length && left > 0; slot++) {
            if(contents[slot] == null || !contents[slot].isSimilar(stack)) {
                continue;
            }

            int taken = Math.min(left, contents[slot].getAmount());
            left -= taken;
            int rest = contents[slot].getAmount() - taken;
            contents[slot] = rest == 0 ? null : sized(stack, rest);
            write(slot, contents[slot]);
        }

        return left;
    }

    @Override
    public ItemStack[] getContents() {
        List<Object> saved = Host.call("box.all", (Object) ref);
        ItemStack[] ret = new ItemStack[getSize()];
        for(int slot = 0; slot < ret.length; slot++) {
            ret[slot] = LiveItem.of(this, slot, saved.get(actual(slot)));
        }

        return ret;
    }

    @Override
    public void setContents(ItemStack[] stacks) {
        if(stacks.length > Math.max(getSize(), 40)) {
            throw new IllegalArgumentException("Too many items");
        }

        for(int slot = 0; slot < getSize(); slot++) {
            write(slot, slot < stacks.length ? stacks[slot] : null);
        }
    }

    private IntStream slots(Predicate<ItemStack> wanted) {
        ItemStack[] contents = getContents();

        return IntStream.range(0, contents.length).filter(slot -> contents[slot] != null && wanted.test(contents[slot]));
    }

    private static Predicate<ItemStack> isKind(int id) {
        return stack -> stack.getTypeId() == id;
    }

    private static Predicate<ItemStack> isKind(Material material) {
        return isKind(material.getId());
    }

    private int amount(Predicate<ItemStack> wanted) {
        return Arrays.stream(getContents()).filter(stack -> stack != null && wanted.test(stack)).mapToInt(ItemStack::getAmount).sum();
    }

    @Override
    public boolean contains(int id) {
        return slots(isKind(id)).findAny().isPresent();
    }

    @Override
    public boolean contains(Material material) {
        return slots(isKind(material)).findAny().isPresent();
    }

    @Override
    public boolean contains(ItemStack stack) {
        return stack != null && slots(stack::equals).findAny().isPresent();
    }

    @Override
    public boolean contains(int id, int amount) {
        return amount <= 0 || amount(isKind(id)) >= amount;
    }

    @Override
    public boolean contains(Material material, int amount) {
        return amount <= 0 || amount(isKind(material)) >= amount;
    }

    @Override
    public boolean contains(ItemStack stack, int amount) {
        return amount <= 0 || stack != null && slots(stack::equals).count() >= amount;
    }

    @Override
    public boolean containsAtLeast(ItemStack stack, int amount) {
        return amount <= 0 || stack != null && amount(stack::isSimilar) >= amount;
    }

    private HashMap<Integer, ItemStack> found(Predicate<ItemStack> wanted) {
        HashMap<Integer, ItemStack> ret = new HashMap<>();
        slots(wanted).forEach(slot -> ret.put(slot, getItem(slot)));

        return ret;
    }

    @Override
    public HashMap<Integer, ItemStack> all(int id) {
        return found(isKind(id));
    }

    @Override
    public HashMap<Integer, ItemStack> all(Material material) {
        return found(isKind(material));
    }

    @Override
    public HashMap<Integer, ItemStack> all(ItemStack stack) {
        return found(other -> other.equals(stack));
    }

    @Override
    public int first(int id) {
        return slots(isKind(id)).findFirst().orElse(-1);
    }

    @Override
    public int first(Material material) {
        return slots(isKind(material)).findFirst().orElse(-1);
    }

    @Override
    public int first(ItemStack stack) {
        return stack == null ? -1 : slots(stack::equals).findFirst().orElse(-1);
    }

    @Override
    public int firstEmpty() {
        return Arrays.asList(getContents()).indexOf(null);
    }

    @Override
    public void remove(int id) {
        slots(isKind(id)).forEach(this::clear);
    }

    @Override
    public void remove(Material material) {
        slots(isKind(material)).forEach(this::clear);
    }

    @Override
    public void remove(ItemStack stack) {
        slots(other -> other.equals(stack)).forEach(this::clear);
    }

    @Override
    public void clear(int slot) {
        write(slot, null);
    }

    @Override
    public void clear() {
        IntStream.range(0, getSize()).forEach(this::clear);
    }

    @Override
    public List<HumanEntity> getViewers() {
        List<Integer> ids = Host.call("box.viewers", (Object) ref);

        return ids.stream().map(Beings::person).filter(Objects::nonNull).collect(Collectors.toCollection(ArrayList::new));
    }

    @Override
    public InventoryType getType() {
        return type;
    }

    @Override
    public InventoryHolder getHolder() {
        if(ref[0] == CUSTOM) {
            return holder;
        }

        if(ref[0] == ENTITY) {
            Object ret = Beings.of(ref[1]);
            return ret instanceof InventoryHolder ? (InventoryHolder) ret : null;
        }

        if(ref[0] == BLOCK) {
            Object ret = Realm.of(ref[1]).getBlockAt(ref[2], ref[3], ref[4]).getState();
            return ret instanceof InventoryHolder ? (InventoryHolder) ret : null;
        }

        return Bukkit.getServer() == null ? null : Beings.person(ref[1]);
    }

    @Override
    public ListIterator<ItemStack> iterator() {
        return iterator(0);
    }

    @Override
    public ListIterator<ItemStack> iterator(int index) {
        ListIterator<ItemStack> inner = Arrays.asList(getContents()).listIterator(index < 0 ? index + getSize() + 1 : index);

        return new ListIterator<ItemStack>() {
            private int last;

            @Override
            public boolean hasNext() {
                return inner.hasNext();
            }

            @Override
            public ItemStack next() {
                last = inner.nextIndex();

                return inner.next();
            }

            @Override
            public boolean hasPrevious() {
                return inner.hasPrevious();
            }

            @Override
            public ItemStack previous() {
                last = inner.previousIndex();

                return inner.previous();
            }

            @Override
            public int nextIndex() {
                return inner.nextIndex();
            }

            @Override
            public int previousIndex() {
                return inner.previousIndex();
            }

            @Override
            public void set(ItemStack stack) {
                inner.set(stack);
                setItem(last, stack);
            }

            @Override
            public void add(ItemStack stack) {
                throw new UnsupportedOperationException("Can't change the size of an inventory!");
            }

            @Override
            public void remove() {
                throw new UnsupportedOperationException("Can't change the size of an inventory!");
            }
        };
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Box && Arrays.equals(((Box) other).ref, ref);
    }

    @Override
    public int hashCode() {
        return Arrays.hashCode(ref);
    }
}
