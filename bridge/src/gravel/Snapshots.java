package gravel;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import org.bukkit.DyeColor;
import org.bukkit.Instrument;
import org.bukkit.Material;
import org.bukkit.Note;
import org.bukkit.SkullType;
import org.bukkit.block.Banner;
import org.bukkit.block.Beacon;
import org.bukkit.block.Block;
import org.bukkit.block.BlockFace;
import org.bukkit.block.BlockState;
import org.bukkit.block.BrewingStand;
import org.bukkit.block.Chest;
import org.bukkit.block.CommandBlock;
import org.bukkit.block.CreatureSpawner;
import org.bukkit.block.Dispenser;
import org.bukkit.block.Dropper;
import org.bukkit.block.Furnace;
import org.bukkit.block.Hopper;
import org.bukkit.block.Jukebox;
import org.bukkit.block.NoteBlock;
import org.bukkit.block.Sign;
import org.bukkit.block.Skull;
import org.bukkit.block.banner.Pattern;
import org.bukkit.entity.CreatureType;
import org.bukkit.entity.EntityType;
import org.bukkit.entity.Projectile;
import org.bukkit.event.inventory.InventoryType;
import org.bukkit.inventory.BrewerInventory;
import org.bukkit.inventory.FurnaceInventory;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.InventoryHolder;
import org.bukkit.inventory.ItemStack;
import org.bukkit.projectiles.BlockProjectileSource;
import org.bukkit.util.Vector;

final class Snapshots {
    private Snapshots() {
    }

    static BlockState of(Cell cell) {
        Map<String, Object> data = Nbt.map(Host.call("block.state", (Object) cell.spot()));

        return make(cell, (Integer) data.remove("state"), data);
    }

    static int blockOf(Material material) {
        switch(material) {
            case SIGN:
                return Material.SIGN_POST.getId();
            case SKULL_ITEM:
                return Material.SKULL.getId();
            case BANNER:
                return Material.STANDING_BANNER.getId();
            case BREWING_STAND_ITEM:
                return Material.BREWING_STAND.getId();
            default:
                return material.getId();
        }
    }

    static BlockState make(Cell cell, int state, Map<String, Object> data) {
        Material material = Material.getMaterial(state >> 4);
        if(material == null) {
            return new Snapshot(cell, state, data);
        }

        switch(material) {
            case SIGN_POST:
            case WALL_SIGN:
                return new Board(cell, state, data);
            case CHEST:
            case TRAPPED_CHEST:
                return new Trunk(cell, state, data);
            case SKULL:
                return new Head(cell, state, data);
            case MOB_SPAWNER:
                return new Cage(cell, state, data);
            case FURNACE:
            case BURNING_FURNACE:
                return new Oven(cell, state, data);
            case BREWING_STAND:
                return new Brewery(cell, state, data);
            case HOPPER:
                return new Funnel(cell, state, data);
            case DISPENSER:
                return new Shooter(cell, state, data);
            case DROPPER:
                return new Dumper(cell, state, data);
            case BEACON:
                return new Light(cell, state, data);
            case JUKEBOX:
                return new Player(cell, state, data);
            case NOTE_BLOCK:
                return new Chime(cell, state, data);
            case COMMAND:
                return new Order(cell, state, data);
            case STANDING_BANNER:
            case WALL_BANNER:
                return new Flag(cell, state, data);
            default:
                return new Snapshot(cell, state, data);
        }
    }

    public static final class Board extends Snapshot implements Sign {
        private final String[] lines = new String[4];

        Board(Cell cell, int state, Map<String, Object> data) {
            super(cell, state, data);
            for(int idx = 0; idx < lines.length; idx++) {
                Object saved = data.get("Text" + (idx + 1));
                lines[idx] = saved == null ? "" : Host.call("text.old", saved);
            }
        }

        @Override
        public String[] getLines() {
            return lines;
        }

        @Override
        public String getLine(int index) {
            return lines[index];
        }

        @Override
        public void setLine(int index, String line) {
            lines[index] = line;
        }

        @Override
        public boolean update(boolean force, boolean physics) {
            for(int idx = 0; idx < lines.length; idx++) {
                put("Text" + (idx + 1), Host.call("text.json", lines[idx] == null ? "" : lines[idx]));
            }

            return super.update(force, physics);
        }
    }

    private abstract static class Store extends Snapshot implements InventoryHolder {
        Store(Cell cell, int state, Map<String, Object> data) {
            super(cell, state, data);
        }

        Inventory own() {
            return Box.fromBlock(cell.spot());
        }

        @Override
        public Inventory getInventory() {
            return own();
        }
    }

    public static final class Trunk extends Store implements Chest {
        Trunk(Cell cell, int state, Map<String, Object> data) {
            super(cell, state, data);
        }

        @Override
        public Inventory getBlockInventory() {
            return own();
        }

        @Override
        public Inventory getInventory() {
            int[] pair = Host.call("box.pair", (Object) cell.spot());

            return pair == null ? own() : Box.of(InventoryType.CHEST, pair);
        }
    }

    public static final class Funnel extends Store implements Hopper {
        Funnel(Cell cell, int state, Map<String, Object> data) {
            super(cell, state, data);
        }
    }

    public static final class Light extends Store implements Beacon {
        Light(Cell cell, int state, Map<String, Object> data) {
            super(cell, state, data);
        }
    }

    public static final class Dumper extends Store implements Dropper {
        Dumper(Cell cell, int state, Map<String, Object> data) {
            super(cell, state, data);
        }

        @Override
        public void drop() {
            Host.post("block.dispense", (Object) cell.spot());
        }
    }

    public static final class Shooter extends Store implements Dispenser, BlockProjectileSource {
        Shooter(Cell cell, int state, Map<String, Object> data) {
            super(cell, state, data);
        }

        @Override
        public BlockProjectileSource getBlockProjectileSource() {
            return this;
        }

        @Override
        public Block getBlock() {
            return super.getBlock();
        }

        @Override
        public <T extends Projectile> T launchProjectile(Class<? extends T> kind) {
            return launchProjectile(kind, null);
        }

        @Override
        public <T extends Projectile> T launchProjectile(Class<? extends T> kind, Vector speed) {
            BlockFace face = Cell.side(getRawData() & 7);
            Vector way = speed == null ? new Vector(face.getModX(), face.getModY() + 0.1, face.getModZ()) : speed;
            T ret = cell.world.spawn(cell.getLocation().add(0.5 + face.getModX() * 0.7, 0.5, 0.5 + face.getModZ() * 0.7), kind);
            ret.setVelocity(way);

            return ret;
        }

        @Override
        public boolean dispense() {
            return Host.flag("block.dispense", (Object) cell.spot());
        }
    }

    public static final class Oven extends Store implements Furnace {
        Oven(Cell cell, int state, Map<String, Object> data) {
            super(cell, state, data);
        }

        @Override
        public short getBurnTime() {
            return (short) Nbt.number(data.get("BurnTime"), 0);
        }

        @Override
        public void setBurnTime(short ticks) {
            putNow("BurnTime", ticks);
        }

        @Override
        public short getCookTime() {
            return (short) Nbt.number(data.get("CookTime"), 0);
        }

        @Override
        public void setCookTime(short ticks) {
            putNow("CookTime", ticks);
        }

        @Override
        public FurnaceInventory getInventory() {
            return (FurnaceInventory) own();
        }
    }

    public static final class Brewery extends Store implements BrewingStand {
        Brewery(Cell cell, int state, Map<String, Object> data) {
            super(cell, state, data);
        }

        @Override
        public int getBrewingTime() {
            return Nbt.number(data.get("BrewTime"), 0);
        }

        @Override
        public void setBrewingTime(int ticks) {
            putNow("BrewTime", (short) ticks);
        }

        @Override
        public BrewerInventory getInventory() {
            return (BrewerInventory) own();
        }
    }

    public static final class Head extends Snapshot implements Skull {
        private static final String OWNER = "Owner";
        private static final BlockFace[] TURNS = {BlockFace.NORTH, BlockFace.NORTH_NORTH_EAST, BlockFace.NORTH_EAST, BlockFace.EAST_NORTH_EAST,
            BlockFace.EAST, BlockFace.EAST_SOUTH_EAST, BlockFace.SOUTH_EAST, BlockFace.SOUTH_SOUTH_EAST, BlockFace.SOUTH, BlockFace.SOUTH_SOUTH_WEST,
            BlockFace.SOUTH_WEST, BlockFace.WEST_SOUTH_WEST, BlockFace.WEST, BlockFace.WEST_NORTH_WEST, BlockFace.NORTH_WEST,
            BlockFace.NORTH_NORTH_WEST};

        Head(Cell cell, int state, Map<String, Object> data) {
            super(cell, state, data);
        }

        @Override
        public boolean hasOwner() {
            return data.containsKey(OWNER);
        }

        @Override
        public String getOwner() {
            return (String) Nbt.map(data.get(OWNER)).get("Name");
        }

        @Override
        public boolean setOwner(String name) {
            if(name == null || name.length() > 16) {
                return false;
            }

            put(OWNER, Host.call("skull.profile", name));
            setSkullType(SkullType.PLAYER);

            return true;
        }

        @Override
        public BlockFace getRotation() {
            return TURNS[Nbt.number(data.get("Rot"), 0) & 15];
        }

        @Override
        public void setRotation(BlockFace face) {
            put("Rot", (byte) Math.max(Arrays.asList(TURNS).indexOf(face), 0));
        }

        @Override
        public SkullType getSkullType() {
            return SkullType.values()[Math.min(Nbt.number(data.get("SkullType"), 0), SkullType.values().length - 1)];
        }

        @Override
        public void setSkullType(SkullType wanted) {
            put("SkullType", (byte) wanted.ordinal());
        }
    }

    public static final class Cage extends Snapshot implements CreatureSpawner {
        Cage(Cell cell, int state, Map<String, Object> data) {
            super(cell, state, data);
        }

        @Override
        public CreatureType getCreatureType() {
            return CreatureType.fromName(getCreatureTypeId());
        }

        @Override
        public EntityType getSpawnedType() {
            return EntityType.fromName(getCreatureTypeId());
        }

        @Override
        public void setSpawnedType(EntityType kind) {
            if(kind == null || kind.getName() == null) {
                throw new IllegalArgumentException("Can't spawn EntityType " + kind + " from mobspawners!");
            }

            setCreatureTypeId(kind.getName());
        }

        @Override
        public void setCreatureType(CreatureType kind) {
            setCreatureTypeId(kind.getName());
        }

        @Override
        public String getCreatureTypeId() {
            return (String) data.getOrDefault("EntityId", "Pig");
        }

        @Override
        public void setCreatureTypeByName(String name) {
            setCreatureTypeId(name);
        }

        @Override
        public String getCreatureTypeName() {
            return getCreatureTypeId();
        }

        @Override
        public void setCreatureTypeId(String name) {
            data.remove("SpawnData");
            data.remove("SpawnPotentials");
            putNow("EntityId", name);
        }

        @Override
        public int getDelay() {
            return Nbt.number(data.get("Delay"), 0);
        }

        @Override
        public void setDelay(int ticks) {
            putNow("Delay", (short) ticks);
        }
    }

    public static final class Player extends Snapshot implements Jukebox {
        Player(Cell cell, int state, Map<String, Object> data) {
            super(cell, state, data);
        }

        @Override
        public Material getPlaying() {
            ItemStack record = Items.read(data.get("RecordItem"));

            return record == null ? Material.AIR : record.getType();
        }

        @Override
        public void setPlaying(Material record) {
            ItemStack disc = record == null || record == Material.AIR ? null : new ItemStack(record);
            put("RecordItem", Items.write(disc));
            Host.post("block.record", cell.spot(), Items.write(disc));
        }

        @Override
        public boolean isPlaying() {
            return getPlaying() != Material.AIR;
        }

        @Override
        public boolean eject() {
            boolean ret = isPlaying();
            data.remove("RecordItem");
            Host.post("block.eject", (Object) cell.spot());

            return ret;
        }
    }

    public static final class Chime extends Snapshot implements NoteBlock {
        Chime(Cell cell, int state, Map<String, Object> data) {
            super(cell, state, data);
        }

        @Override
        public Note getNote() {
            return new Note(getRawNote());
        }

        @Override
        public byte getRawNote() {
            return (byte) Nbt.number(data.get("note"), 0);
        }

        @Override
        public void setNote(Note note) {
            setRawNote(note.getId());
        }

        @Override
        public void setRawNote(byte note) {
            putNow("note", note);
        }

        @Override
        public boolean play() {
            return Host.flag("block.note", cell.spot(), -1, (int) getRawNote());
        }

        @Override
        public boolean play(byte instrument, byte note) {
            return Host.flag("block.note", cell.spot(), (int) instrument, (int) note);
        }

        @Override
        public boolean play(Instrument instrument, Note note) {
            return play(instrument.getType(), note.getId());
        }
    }

    public static final class Order extends Snapshot implements CommandBlock {
        Order(Cell cell, int state, Map<String, Object> data) {
            super(cell, state, data);
        }

        @Override
        public String getCommand() {
            return (String) data.getOrDefault("Command", "");
        }

        @Override
        public void setCommand(String command) {
            put("Command", command == null ? "" : command);
        }

        @Override
        public String getName() {
            return (String) data.getOrDefault("CustomName", "@");
        }

        @Override
        public void setName(String name) {
            put("CustomName", name == null ? "@" : name);
        }
    }

    public static final class Flag extends Snapshot implements Banner {
        Flag(Cell cell, int state, Map<String, Object> data) {
            super(cell, state, data);
        }

        @Override
        public DyeColor getBaseColor() {
            return DyeColor.getByDyeData((byte) Nbt.number(data.get("Base"), 0));
        }

        @Override
        public void setBaseColor(DyeColor color) {
            put("Base", (int) color.getDyeData());
        }

        @Override
        public List<Pattern> getPatterns() {
            return new ArrayList<>(Metas.readPatterns(data));
        }

        @Override
        public void setPatterns(List<Pattern> patterns) {
            put("Patterns", Metas.writePatterns(patterns));
        }

        @Override
        public void addPattern(Pattern pattern) {
            List<Pattern> all = getPatterns();
            all.add(pattern);
            setPatterns(all);
        }

        @Override
        public Pattern getPattern(int index) {
            return getPatterns().get(index);
        }

        @Override
        public Pattern removePattern(int index) {
            List<Pattern> all = getPatterns();
            Pattern ret = all.remove(index);
            setPatterns(all);

            return ret;
        }

        @Override
        public void setPattern(int index, Pattern pattern) {
            List<Pattern> all = getPatterns();
            all.set(index, pattern);
            setPatterns(all);
        }

        @Override
        public int numberOfPatterns() {
            return getPatterns().size();
        }
    }
}
