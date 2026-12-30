package gravel;

import java.io.File;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.stream.Collectors;
import org.bukkit.BlockChangeDelegate;
import org.bukkit.Chunk;
import org.bukkit.ChunkSnapshot;
import org.bukkit.Difficulty;
import org.bukkit.Effect;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.Sound;
import org.bukkit.TreeType;
import org.bukkit.World;
import org.bukkit.WorldBorder;
import org.bukkit.WorldType;
import org.bukkit.block.Biome;
import org.bukkit.block.Block;
import org.bukkit.entity.Arrow;
import org.bukkit.entity.CreatureType;
import org.bukkit.entity.Entity;
import org.bukkit.entity.EntityType;
import org.bukkit.entity.FallingBlock;
import org.bukkit.entity.Item;
import org.bukkit.entity.LightningStrike;
import org.bukkit.entity.LivingEntity;
import org.bukkit.entity.Player;
import org.bukkit.generator.BlockPopulator;
import org.bukkit.generator.ChunkGenerator;
import org.bukkit.inventory.ItemStack;
import org.bukkit.metadata.MetadataValue;
import org.bukkit.plugin.Plugin;
import org.bukkit.util.Vector;

public final class Realm implements World {
    private static final Map<Integer, Realm> ALL = new ConcurrentHashMap<>();
    private static final int[] ORDER = {0, -1, 1};
    final int dimension;
    private final String name;
    private final UUID uuid;
    private final Random random = new Random();
    private final Edge border = new Edge(this);
    private final List<BlockPopulator> populators = new ArrayList<>();

    private Realm(int dimension) {
        this.dimension = dimension;
        name = get("name");
        uuid = UUID.fromString(get("uuid"));
    }

    static Realm of(int dimension) {
        return ALL.computeIfAbsent(dimension, Realm::new);
    }

    static List<World> all() {
        return Arrays.stream(ORDER).mapToObj(Realm::of).collect(Collectors.toCollection(ArrayList::new));
    }

    static Realm named(String name) {
        return (Realm) all().stream().filter(world -> world.getName().equalsIgnoreCase(name)).findFirst().orElse(null);
    }

    static Block blockFrom(int[] spot) {
        return new Cell(of(spot[0]), spot[1], spot[2], spot[3]);
    }

    static Location locationFrom(List<? extends Number> spot) {
        if(spot == null || spot.isEmpty()) {
            return null;
        }

        float yaw = spot.size() > 4 ? spot.get(4).floatValue() : 0;
        float pitch = spot.size() > 5 ? spot.get(5).floatValue() : 0;

        return new Location(of(spot.get(0).intValue()), spot.get(1).doubleValue(), spot.get(2).doubleValue(), spot.get(3).doubleValue(), yaw, pitch);
    }

    static List<Double> write(Location spot) {
        double world = spot.getWorld() == null ? 0 : ((Realm) spot.getWorld()).dimension;

        return Arrays.asList(world, spot.getX(), spot.getY(), spot.getZ(), (double) spot.getYaw(), (double) spot.getPitch());
    }

    static int[] cell(Location spot) {
        int world = spot.getWorld() == null ? 0 : ((Realm) spot.getWorld()).dimension;

        return new int[] {world, spot.getBlockX(), spot.getBlockY(), spot.getBlockZ()};
    }

    static Location fill(Location into, Location from) {
        if(into == null) {
            return null;
        }

        into.setWorld(from.getWorld());
        into.setX(from.getX());
        into.setY(from.getY());
        into.setZ(from.getZ());
        into.setYaw(from.getYaw());
        into.setPitch(from.getPitch());

        return into;
    }

    private Location here(Location spot) {
        return new Location(this, spot.getX(), spot.getY(), spot.getZ(), spot.getYaw(), spot.getPitch());
    }

    private <T> T get(String key) {
        return Host.call("world.get", dimension, key);
    }

    private int number(String key) {
        return Nbt.number(get(key), 0);
    }

    private boolean flag(String key) {
        return Nbt.flag(get(key));
    }

    private void set(String key, Object value) {
        Host.post("world.set", dimension, key, value);
    }

    @Override
    public Block getBlockAt(int x, int y, int z) {
        return new Cell(this, x, y, z);
    }

    @Override
    public Block getBlockAt(Location spot) {
        return getBlockAt(spot.getBlockX(), spot.getBlockY(), spot.getBlockZ());
    }

    @Override
    public int getBlockTypeIdAt(int x, int y, int z) {
        return getBlockAt(x, y, z).getTypeId();
    }

    @Override
    public int getBlockTypeIdAt(Location spot) {
        return getBlockAt(spot).getTypeId();
    }

    @Override
    public int getHighestBlockYAt(int x, int z) {
        return Host.number("world.height", dimension, x, z);
    }

    @Override
    public int getHighestBlockYAt(Location spot) {
        return getHighestBlockYAt(spot.getBlockX(), spot.getBlockZ());
    }

    @Override
    public Block getHighestBlockAt(int x, int z) {
        return getBlockAt(x, getHighestBlockYAt(x, z), z);
    }

    @Override
    public Block getHighestBlockAt(Location spot) {
        return getHighestBlockAt(spot.getBlockX(), spot.getBlockZ());
    }

    @Override
    public Chunk getChunkAt(int x, int z) {
        return new Piece(this, x, z);
    }

    @Override
    public Chunk getChunkAt(Location spot) {
        return getChunkAt(spot.getBlockX() >> 4, spot.getBlockZ() >> 4);
    }

    @Override
    public Chunk getChunkAt(Block block) {
        return getChunkAt(block.getX() >> 4, block.getZ() >> 4);
    }

    @Override
    public boolean isChunkLoaded(Chunk chunk) {
        return isChunkLoaded(chunk.getX(), chunk.getZ());
    }

    @Override
    public Chunk[] getLoadedChunks() {
        int[] spots = get("chunks");
        Chunk[] ret = new Chunk[spots.length / 2];
        Arrays.setAll(ret, idx -> getChunkAt(spots[idx * 2], spots[idx * 2 + 1]));

        return ret;
    }

    @Override
    public void loadChunk(Chunk chunk) {
        loadChunk(chunk.getX(), chunk.getZ());
    }

    @Override
    public boolean isChunkLoaded(int x, int z) {
        return Host.flag("chunk.loaded", dimension, x, z);
    }

    @Override
    public boolean isChunkInUse(int x, int z) {
        return Host.flag("chunk.used", dimension, x, z);
    }

    @Override
    public void loadChunk(int x, int z) {
        loadChunk(x, z, true);
    }

    @Override
    public boolean loadChunk(int x, int z, boolean generate) {
        return Host.flag("chunk.load", dimension, x, z, generate);
    }

    @Override
    public boolean unloadChunk(Chunk chunk) {
        return unloadChunk(chunk.getX(), chunk.getZ());
    }

    @Override
    public boolean unloadChunk(int x, int z) {
        return unloadChunk(x, z, true);
    }

    @Override
    public boolean unloadChunk(int x, int z, boolean save) {
        return unloadChunk(x, z, save, false);
    }

    @Override
    public boolean unloadChunk(int x, int z, boolean save, boolean safe) {
        return Host.flag("chunk.unload", dimension, x, z);
    }

    @Override
    public boolean unloadChunkRequest(int x, int z) {
        return unloadChunkRequest(x, z, true);
    }

    @Override
    public boolean unloadChunkRequest(int x, int z, boolean safe) {
        return unloadChunk(x, z);
    }

    @Override
    public boolean regenerateChunk(int x, int z) {
        return Host.flag("chunk.regenerate", dimension, x, z);
    }

    @Override
    public boolean refreshChunk(int x, int z) {
        return Host.flag("chunk.refresh", dimension, x, z);
    }

    @Override
    public Item dropItem(Location spot, ItemStack stack) {
        int made = Host.number("world.drop", write(here(spot)), Items.write(stack));

        return (Item) Beings.of(made);
    }

    @Override
    public Item dropItemNaturally(Location spot, ItemStack stack) {
        double[] off = random.doubles(3, 0.15, 0.85).toArray();

        return dropItem(spot.clone().add(off[0], off[1], off[2]), stack);
    }

    @Override
    public Arrow spawnArrow(Location spot, Vector way, float speed, float spread) {
        Vector blur = new Vector(random.nextGaussian(), random.nextGaussian(), random.nextGaussian()).multiply(0.0075 * spread);
        Arrow ret = spawn(spot, Arrow.class);
        ret.setVelocity(way.clone().normalize().add(blur).multiply(speed));

        return ret;
    }

    @Override
    public boolean generateTree(Location spot, TreeType kind) {
        return Host.flag("world.tree", cell(here(spot)), kind.name());
    }

    @Override
    public boolean generateTree(Location spot, TreeType kind, BlockChangeDelegate changes) {
        throw new UnsupportedOperationException("Gravel can not hand tree blocks to a plugin yet");
    }

    private Entity spawn(Location spot, EntityType kind, Object extra) {
        int made = Host.number("world.spawn", write(here(spot)), Beings.nameOf(kind), extra);
        if(made < 0) {
            throw new IllegalArgumentException("Cannot spawn an entity for " + kind);
        }

        return Beings.of(made);
    }

    @Override
    public Entity spawnEntity(Location spot, EntityType kind) {
        return kind == EntityType.LIGHTNING ? strikeLightning(spot) : spawn(spot, kind, null);
    }

    @Override
    public LivingEntity spawnCreature(Location spot, EntityType kind) {
        Entity ret = spawnEntity(spot, kind);

        return ret instanceof LivingEntity ? (LivingEntity) ret : null;
    }

    @Override
    public LivingEntity spawnCreature(Location spot, CreatureType kind) {
        return spawnCreature(spot, kind.toEntityType());
    }

    private LightningStrike strike(Location spot, boolean harmless) {
        Host.post("world.lightning", write(here(spot)), harmless);

        return (LightningStrike) Beings.bolt(here(spot));
    }

    @Override
    public LightningStrike strikeLightning(Location spot) {
        return strike(spot, false);
    }

    @Override
    public LightningStrike strikeLightningEffect(Location spot) {
        return strike(spot, true);
    }

    @Override
    public List<Entity> getEntities() {
        return Beings.all(get("entities"));
    }

    @Override
    public List<LivingEntity> getLivingEntities() {
        return Beings.only(getEntities(), LivingEntity.class);
    }

    @Override
    @SafeVarargs
    @SuppressWarnings("unchecked")
    public final <T extends Entity> Collection<T> getEntitiesByClass(Class<T>... kinds) {
        return (Collection<T>) getEntitiesByClasses(kinds);
    }

    @Override
    public <T extends Entity> Collection<T> getEntitiesByClass(Class<T> kind) {
        return Beings.only(getEntities(), kind);
    }

    @Override
    public Collection<Entity> getEntitiesByClasses(Class<?>... kinds) {
        List<Entity> ret = getEntities();
        ret.removeIf(entity -> Arrays.stream(kinds).noneMatch(kind -> kind.isInstance(entity)));

        return ret;
    }

    @Override
    public List<Player> getPlayers() {
        return Beings.PEOPLE.values().stream().filter(person -> person.getWorld() == this).collect(Collectors.toCollection(ArrayList::new));
    }

    @Override
    public Collection<Entity> getNearbyEntities(Location spot, double x, double y, double z) {
        return Beings.near(here(spot), x, y, z);
    }

    @Override
    public String getName() {
        return name;
    }

    @Override
    public UUID getUID() {
        return uuid;
    }

    @Override
    public Location getSpawnLocation() {
        return locationFrom(get("spawn"));
    }

    @Override
    public boolean setSpawnLocation(int x, int y, int z) {
        set("spawn", new int[] {x, y, z});

        return true;
    }

    @Override
    public long getTime() {
        return Math.floorMod(getFullTime(), 24000L);
    }

    @Override
    public void setTime(long time) {
        long left = Math.floorMod(time - getFullTime(), 24000L);
        setFullTime(getFullTime() + left);
    }

    @Override
    public long getFullTime() {
        return ((Number) get("time")).longValue();
    }

    @Override
    public void setFullTime(long time) {
        set("time", time);
    }

    @Override
    public boolean hasStorm() {
        return flag("rain");
    }

    @Override
    public void setStorm(boolean storm) {
        set("rain", storm);
    }

    @Override
    public int getWeatherDuration() {
        return number("weather_left");
    }

    @Override
    public void setWeatherDuration(int ticks) {
        set("weather_left", ticks);
    }

    @Override
    public boolean isThundering() {
        return flag("thunder");
    }

    @Override
    public void setThundering(boolean thunder) {
        set("thunder", thunder);
    }

    @Override
    public int getThunderDuration() {
        return getWeatherDuration();
    }

    @Override
    public void setThunderDuration(int ticks) {
        setWeatherDuration(ticks);
    }

    @Override
    public boolean createExplosion(double x, double y, double z, float power) {
        return createExplosion(x, y, z, power, false);
    }

    @Override
    public boolean createExplosion(double x, double y, double z, float power, boolean fire) {
        return createExplosion(x, y, z, power, fire, true);
    }

    @Override
    public boolean createExplosion(double x, double y, double z, float power, boolean fire, boolean breaks) {
        return Host.flag("world.explode", write(new Location(this, x, y, z)), power, fire, breaks);
    }

    @Override
    public boolean createExplosion(Location spot, float power) {
        return createExplosion(spot, power, false);
    }

    @Override
    public boolean createExplosion(Location spot, float power, boolean fire) {
        return createExplosion(spot.getX(), spot.getY(), spot.getZ(), power, fire);
    }

    @Override
    public Environment getEnvironment() {
        return Environment.getEnvironment(dimension);
    }

    @Override
    public long getSeed() {
        return ((Number) get("seed")).longValue();
    }

    @Override
    public boolean getPVP() {
        return flag("pvp");
    }

    @Override
    public void setPVP(boolean pvp) {
        set("pvp", pvp);
    }

    @Override
    public ChunkGenerator getGenerator() {
        return null;
    }

    @Override
    public void save() {
        set("save", true);
    }

    @Override
    public List<BlockPopulator> getPopulators() {
        return populators;
    }

    @Override
    public <T extends Entity> T spawn(Location spot, Class<T> kind) {
        for(EntityType type : EntityType.values()) {
            if(type.getEntityClass() == kind) {
                return kind.cast(spawnEntity(spot, type));
            }
        }

        if(kind.isAssignableFrom(Arrow.class)) {
            return kind.cast(spawnEntity(spot, EntityType.ARROW));
        }

        throw new IllegalArgumentException("Cannot spawn an entity for " + kind.getName());
    }

    @Override
    public FallingBlock spawnFallingBlock(Location spot, Material material, byte data) {
        return spawnFallingBlock(spot, material.getId(), data);
    }

    @Override
    public FallingBlock spawnFallingBlock(Location spot, int id, byte data) {
        return (FallingBlock) spawn(spot, EntityType.FALLING_BLOCK, id << 4 | data & 15);
    }

    @Override
    public void playEffect(Location spot, Effect effect, int data) {
        playEffect(spot, effect, data, 64);
    }

    @Override
    public void playEffect(Location spot, Effect effect, int data, int radius) {
        spigot().playEffect(spot, effect, data, 0, 0, 0, 0, 1, 1, radius);
    }

    @Override
    public <T> void playEffect(Location spot, Effect effect, T data) {
        playEffect(spot, effect, data, 64);
    }

    @Override
    public <T> void playEffect(Location spot, Effect effect, T data, int radius) {
        playEffect(spot, effect, Sounds.dataOf(effect, data), radius);
    }

    @Override
    public ChunkSnapshot getEmptyChunkSnapshot(int x, int z, boolean biomes, boolean climate) {
        return getChunkAt(x, z).getChunkSnapshot(false, biomes, climate);
    }

    @Override
    public void setSpawnFlags(boolean monsters, boolean animals) {
        set("monsters", monsters);
        set("animals", animals);
    }

    @Override
    public boolean getAllowAnimals() {
        return flag("animals");
    }

    @Override
    public boolean getAllowMonsters() {
        return flag("monsters");
    }

    private int biomeId(int x, int z) {
        return Host.number("world.biome", dimension, x, z);
    }

    @Override
    public Biome getBiome(int x, int z) {
        return Biomes.of(biomeId(x, z));
    }

    @Override
    public void setBiome(int x, int z, Biome biome) {
        Host.post("world.set_biome", dimension, x, z, Biomes.idOf(biome));
    }

    @Override
    public double getTemperature(int x, int z) {
        return Host.decimal("kinds.biome", biomeId(x, z), "temperature");
    }

    @Override
    public double getHumidity(int x, int z) {
        return Host.decimal("kinds.biome", biomeId(x, z), "rainfall");
    }

    @Override
    public int getMaxHeight() {
        return 256;
    }

    @Override
    public int getSeaLevel() {
        return 63;
    }

    @Override
    public boolean getKeepSpawnInMemory() {
        return true;
    }

    @Override
    public void setKeepSpawnInMemory(boolean keep) {
    }

    @Override
    public boolean isAutoSave() {
        return flag("saves");
    }

    @Override
    public void setAutoSave(boolean save) {
        set("saves", save);
    }

    @Override
    public void setDifficulty(Difficulty difficulty) {
        set("difficulty", difficulty.getValue());
    }

    @Override
    public Difficulty getDifficulty() {
        return Difficulty.getByValue(number("difficulty"));
    }

    @Override
    public File getWorldFolder() {
        return new File(this.<String>get("folder"));
    }

    @Override
    public WorldType getWorldType() {
        return "flat".equals(get("type")) ? WorldType.FLAT : WorldType.NORMAL;
    }

    @Override
    public boolean canGenerateStructures() {
        return true;
    }

    private int limit(String key) {
        return Nbt.number(Host.call("server.limit", key), 0);
    }

    private void limit(String key, int value) {
        Host.post("server.set_limit", key, value);
    }

    @Override
    public long getTicksPerAnimalSpawns() {
        return 400;
    }

    @Override
    public void setTicksPerAnimalSpawns(int ticks) {
    }

    @Override
    public long getTicksPerMonsterSpawns() {
        return 1;
    }

    @Override
    public void setTicksPerMonsterSpawns(int ticks) {
    }

    @Override
    public int getMonsterSpawnLimit() {
        return limit("monsters");
    }

    @Override
    public void setMonsterSpawnLimit(int limit) {
        limit("monsters", limit);
    }

    @Override
    public int getAnimalSpawnLimit() {
        return limit("animals");
    }

    @Override
    public void setAnimalSpawnLimit(int limit) {
        limit("animals", limit);
    }

    @Override
    public int getWaterAnimalSpawnLimit() {
        return limit("water");
    }

    @Override
    public void setWaterAnimalSpawnLimit(int limit) {
        limit("water", limit);
    }

    @Override
    public int getAmbientSpawnLimit() {
        return limit("ambient");
    }

    @Override
    public void setAmbientSpawnLimit(int limit) {
        limit("ambient", limit);
    }

    @Override
    public void playSound(Location spot, Sound sound, float volume, float pitch) {
        Host.post("world.sound", write(here(spot)), Sounds.nameOf(sound), volume, pitch);
    }

    @Override
    public String[] getGameRules() {
        return Nbt.map(get("rules")).keySet().toArray(new String[0]);
    }

    @Override
    public String getGameRuleValue(String rule) {
        Object ret = Nbt.map(get("rules")).get(rule);

        return ret == null ? "" : (String) ret;
    }

    @Override
    public boolean setGameRuleValue(String rule, String value) {
        if(!isGameRule(rule) || value == null) {
            return false;
        }

        Host.post("world.rule", rule, value);

        return true;
    }

    @Override
    public boolean isGameRule(String rule) {
        return Nbt.map(get("rules")).containsKey(rule);
    }

    @Override
    public WorldBorder getWorldBorder() {
        return border;
    }

    @Override
    public World.Spigot spigot() {
        return new World.Spigot() {
            @Override
            public void playEffect(Location spot, Effect effect) {
                Realm.this.playEffect(spot, effect, 0);
            }

            @Override
            public void playEffect(Location spot, Effect effect, int kind, int data, float x, float y, float z, float speed, int count, int radius) {
                Sounds.playEffect(-1, here(spot), effect, kind, data, new float[] {x, y, z, speed}, count, radius);
            }

            @Override
            public LightningStrike strikeLightning(Location spot, boolean silent) {
                return Realm.this.strikeLightning(spot);
            }

            @Override
            public LightningStrike strikeLightningEffect(Location spot, boolean silent) {
                return Realm.this.strikeLightningEffect(spot);
            }
        };
    }

    @Override
    public void sendPluginMessage(Plugin plugin, String channel, byte[] data) {
        getPlayers().forEach(player -> player.sendPluginMessage(plugin, channel, data));
    }

    @Override
    public Set<String> getListeningPluginChannels() {
        return getPlayers().stream().flatMap(player -> player.getListeningPluginChannels().stream()).collect(Collectors.toSet());
    }

    @Override
    public void setMetadata(String key, MetadataValue value) {
        Marks.WORLDS.setMetadata(this, key, value);
    }

    @Override
    public List<MetadataValue> getMetadata(String key) {
        return Marks.WORLDS.of(this, key);
    }

    @Override
    public boolean hasMetadata(String key) {
        return Marks.WORLDS.hasMetadata(this, key);
    }

    @Override
    public void removeMetadata(String key, Plugin plugin) {
        Marks.WORLDS.removeMetadata(this, key, plugin);
    }

    @Override
    public String toString() {
        return "CraftWorld{name=" + name + '}';
    }
}
