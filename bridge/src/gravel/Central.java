package gravel;

import com.avaje.ebean.config.DataSourceConfig;
import com.avaje.ebean.config.ServerConfig;
import com.avaje.ebean.config.dbplatform.SQLitePlatform;
import com.avaje.ebeaninternal.server.lib.sql.TransactionIsolation;
import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.IOException;
import java.util.ArrayList;
import java.util.Base64;
import java.util.Collection;
import java.util.Collections;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.logging.Logger;
import java.util.stream.Collectors;
import javax.imageio.ImageIO;
import net.md_5.bungee.api.chat.BaseComponent;
import org.bukkit.BanList;
import org.bukkit.GameMode;
import org.bukkit.OfflinePlayer;
import org.bukkit.Server;
import org.bukkit.UnsafeValues;
import org.bukkit.Warning.WarningState;
import org.bukkit.World;
import org.bukkit.WorldCreator;
import org.bukkit.command.Command;
import org.bukkit.command.CommandSender;
import org.bukkit.command.ConsoleCommandSender;
import org.bukkit.command.PluginCommand;
import org.bukkit.command.SimpleCommandMap;
import org.bukkit.configuration.file.YamlConfiguration;
import org.bukkit.entity.Player;
import org.bukkit.event.inventory.InventoryType;
import org.bukkit.generator.ChunkGenerator;
import org.bukkit.help.HelpMap;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.InventoryHolder;
import org.bukkit.inventory.ItemFactory;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.Recipe;
import org.bukkit.map.MapView;
import org.bukkit.permissions.Permissible;
import org.bukkit.plugin.Plugin;
import org.bukkit.plugin.PluginManager;
import org.bukkit.plugin.ServicesManager;
import org.bukkit.plugin.SimplePluginManager;
import org.bukkit.plugin.SimpleServicesManager;
import org.bukkit.plugin.messaging.Messenger;
import org.bukkit.plugin.messaging.StandardMessenger;
import org.bukkit.scheduler.BukkitScheduler;
import org.bukkit.scoreboard.ScoreboardManager;
import org.bukkit.util.CachedServerIcon;
import org.bukkit.util.permissions.DefaultPermissions;

public abstract class Central implements Server {
    Console.Main console;
    final Topics topics = new Topics();
    protected final SimpleCommandMap commands = new SimpleCommandMap(this);
    protected final SimplePluginManager plugins = new SimplePluginManager(this, commands);
    private final ServicesManager services = new SimpleServicesManager();
    private final Messenger messenger = new StandardMessenger();
    private final YamlConfiguration settings = new YamlConfiguration();

    public static final class Picture implements CachedServerIcon {
        final String data;

        Picture(String data) {
            this.data = data;
        }
    }

    private static <T> T get(String key) {
        return Host.call("server.get", key);
    }

    private static int number(String key) {
        return Nbt.number(get(key), 0);
    }

    private static boolean flag(String key) {
        return Nbt.flag(get(key));
    }

    void permissions() {
        DefaultPermissions.registerCorePermissions();
    }

    @Override
    public String getName() {
        return "Gravel";
    }

    @Override
    public String getVersion() {
        return "git-Gravel-" + get("version") + " (MC: " + get("minecraft") + ")";
    }

    @Override
    public String getBukkitVersion() {
        return get("minecraft") + "-R0.1-SNAPSHOT";
    }

    @Override
    public Player[] _INVALID_getOnlinePlayers() {
        return getOnlinePlayers().toArray(new Player[0]);
    }

    @Override
    public Collection<? extends Player> getOnlinePlayers() {
        return Collections.unmodifiableCollection(Beings.PEOPLE.values());
    }

    @Override
    public int getMaxPlayers() {
        return number("max_players");
    }

    @Override
    public int getPort() {
        return number("port");
    }

    @Override
    public int getViewDistance() {
        return number("view_distance");
    }

    @Override
    public String getIp() {
        return get("address");
    }

    @Override
    public String getServerName() {
        return "Gravel";
    }

    @Override
    public String getServerId() {
        return "gravel";
    }

    @Override
    public String getWorldType() {
        return getWorlds().get(0).getWorldType().getName();
    }

    @Override
    public boolean getGenerateStructures() {
        return true;
    }

    @Override
    public boolean getAllowEnd() {
        return true;
    }

    @Override
    public boolean getAllowNether() {
        return true;
    }

    @Override
    public boolean hasWhitelist() {
        return flag("whitelist");
    }

    @Override
    public void setWhitelist(boolean on) {
        Host.call("server.set", "whitelist", on);
    }

    private static Set<OfflinePlayer> people(String list) {
        List<String> found = get(list);

        return found.stream().map(uuid -> Absent.of(UUID.fromString(uuid))).collect(Collectors.toSet());
    }

    @Override
    public Set<OfflinePlayer> getWhitelistedPlayers() {
        return people("listed");
    }

    @Override
    public void reloadWhitelist() {
        dispatchCommand(console, "whitelist reload");
    }

    @Override
    public int broadcastMessage(String message) {
        return broadcast(message, BROADCAST_CHANNEL_USERS);
    }

    @Override
    public String getUpdateFolder() {
        return "update";
    }

    @Override
    public File getUpdateFolderFile() {
        return new File("plugins", getUpdateFolder());
    }

    @Override
    public long getConnectionThrottle() {
        return -1;
    }

    @Override
    public int getTicksPerAnimalSpawns() {
        return (int) getWorlds().get(0).getTicksPerAnimalSpawns();
    }

    @Override
    public int getTicksPerMonsterSpawns() {
        return (int) getWorlds().get(0).getTicksPerMonsterSpawns();
    }

    @Override
    public Player getPlayer(String name) {
        Player exact = getPlayerExact(name);
        if(exact != null) {
            return exact;
        }

        String wanted = name.toLowerCase(Locale.ROOT);

        return Beings.PEOPLE.values().stream().filter(person -> person.getName().toLowerCase(Locale.ROOT).startsWith(wanted))
            .min((first, second) -> first.getName().length() - second.getName().length()).orElse(null);
    }

    @Override
    public Player getPlayerExact(String name) {
        return Beings.byName(name);
    }

    @Override
    public List<Player> matchPlayer(String name) {
        Player exact = getPlayerExact(name);
        if(exact != null) {
            return new ArrayList<>(Collections.singletonList(exact));
        }

        String wanted = name.toLowerCase(Locale.ROOT);

        return Beings.PEOPLE.values().stream().filter(person -> person.getName().toLowerCase(Locale.ROOT).contains(wanted))
            .collect(Collectors.toList());
    }

    @Override
    public Player getPlayer(UUID uuid) {
        return Beings.byUuid(uuid);
    }

    @Override
    public PluginManager getPluginManager() {
        return plugins;
    }

    @Override
    public BukkitScheduler getScheduler() {
        return Tasks.SCHEDULER;
    }

    @Override
    public ServicesManager getServicesManager() {
        return services;
    }

    @Override
    public List<World> getWorlds() {
        return Realm.all();
    }

    @Override
    public World createWorld(WorldCreator creator) {
        World ret = getWorld(creator.name());
        if(ret == null) {
            throw new UnsupportedOperationException("Gravel can not make extra worlds yet");
        }

        return ret;
    }

    @Override
    public boolean unloadWorld(String name, boolean save) {
        return false;
    }

    @Override
    public boolean unloadWorld(World world, boolean save) {
        return false;
    }

    @Override
    public World getWorld(String name) {
        return Realm.named(name);
    }

    @Override
    public World getWorld(UUID uuid) {
        return Realm.all().stream().filter(world -> world.getUID().equals(uuid)).findFirst().orElse(null);
    }

    @Override
    public MapView getMap(short id) {
        return Sheet.of(id);
    }

    @Override
    public MapView createMap(World world) {
        return Sheet.of(Host.number("map.create", ((Realm) world).dimension));
    }

    @Override
    public void reload() {
        Doorway.reload();
    }

    @Override
    public Logger getLogger() {
        return Output.LOGGER;
    }

    @Override
    public PluginCommand getPluginCommand(String name) {
        Command ret = commands.getCommand(name);

        return ret instanceof PluginCommand ? (PluginCommand) ret : null;
    }

    @Override
    public void savePlayers() {
        getOnlinePlayers().forEach(Player::saveData);
    }

    static int idOf(CommandSender sender) {
        return sender instanceof Person ? ((Person) sender).getEntityId() : -1;
    }

    @Override
    public boolean dispatchCommand(CommandSender sender, String line) {
        return commands.dispatch(sender, line) || Host.flag("command.own", idOf(sender), line);
    }

    @Override
    public void configureDbConfig(ServerConfig config) {
        DataSourceConfig source = new DataSourceConfig();
        source.setDriver("org.sqlite.JDBC");
        source.setUrl("jdbc:sqlite:{DIR}{NAME}.db");
        source.setUsername("bukkit");
        source.setPassword("walrus");
        source.setIsolationLevel(TransactionIsolation.getLevel("SERIALIZABLE"));
        config.setDatabasePlatform(new SQLitePlatform());
        config.getDatabasePlatform().getDbDdlSyntax().setIdentity("");
        config.setDataSourceConfig(source);
    }

    @Override
    public boolean addRecipe(Recipe recipe) {
        return Recipes.add(recipe);
    }

    @Override
    public List<Recipe> getRecipesFor(ItemStack result) {
        return Recipes.forItem(result);
    }

    @Override
    public Iterator<Recipe> recipeIterator() {
        return Recipes.walk();
    }

    @Override
    public void clearRecipes() {
        Recipes.clear();
    }

    @Override
    public void resetRecipes() {
        Recipes.reset();
    }

    @Override
    public Map<String, String[]> getCommandAliases() {
        return new HashMap<>();
    }

    @Override
    public int getSpawnRadius() {
        return number("spawn_protection");
    }

    @Override
    public void setSpawnRadius(int radius) {
        Host.call("server.set", "spawn_protection", radius);
    }

    @Override
    public boolean getOnlineMode() {
        return flag("online_mode");
    }

    @Override
    public boolean getAllowFlight() {
        return flag("allow_flight");
    }

    @Override
    public boolean isHardcore() {
        return false;
    }

    @Override
    public boolean useExactLoginLocation() {
        return true;
    }

    @Override
    public void shutdown() {
        Host.post("server.stop");
    }

    @Override
    public int broadcast(String message, String permission) {
        int ret = 0;
        for(Permissible listener : plugins.getPermissionSubscriptions(permission)) {
            if(listener instanceof CommandSender && listener.hasPermission(permission)) {
                ((CommandSender) listener).sendMessage(message);
                ret++;
            }
        }

        return ret;
    }

    @Override
    public OfflinePlayer getOfflinePlayer(String name) {
        return Absent.named(name);
    }

    @Override
    public OfflinePlayer getOfflinePlayer(UUID uuid) {
        return Absent.of(uuid);
    }

    @Override
    public Set<String> getIPBans() {
        return getBanList(BanList.Type.IP).getBanEntries().stream().map(entry -> entry.getTarget()).collect(Collectors.toSet());
    }

    @Override
    public void banIP(String address) {
        getBanList(BanList.Type.IP).addBan(address, null, null, null);
    }

    @Override
    public void unbanIP(String address) {
        getBanList(BanList.Type.IP).pardon(address);
    }

    @Override
    public Set<OfflinePlayer> getBannedPlayers() {
        return people("banned");
    }

    @Override
    public BanList getBanList(BanList.Type type) {
        return new Bans(type);
    }

    @Override
    public Set<OfflinePlayer> getOperators() {
        return people("operators");
    }

    @Override
    public GameMode getDefaultGameMode() {
        return GameMode.getByValue(number("mode"));
    }

    @Override
    public void setDefaultGameMode(GameMode mode) {
        Host.call("server.set", "mode", mode.getValue());
    }

    @Override
    public ConsoleCommandSender getConsoleSender() {
        return console;
    }

    @Override
    public File getWorldContainer() {
        return new File(".");
    }

    @Override
    public OfflinePlayer[] getOfflinePlayers() {
        return people("known").toArray(new OfflinePlayer[0]);
    }

    @Override
    public Messenger getMessenger() {
        return messenger;
    }

    @Override
    public HelpMap getHelpMap() {
        return topics;
    }

    @Override
    public Inventory createInventory(InventoryHolder holder, InventoryType type) {
        return createInventory(holder, type, type.getDefaultTitle());
    }

    @Override
    public Inventory createInventory(InventoryHolder holder, InventoryType type, String title) {
        return Box.create(holder, type, type.getDefaultSize(), title);
    }

    @Override
    public Inventory createInventory(InventoryHolder holder, int size) {
        return createInventory(holder, size, InventoryType.CHEST.getDefaultTitle());
    }

    @Override
    public Inventory createInventory(InventoryHolder holder, int size, String title) {
        if(size % 9 != 0 || size < 9 || size > 54) {
            throw new IllegalArgumentException("Size for custom inventory must be a multiple of 9 between 9 and 54 slots (got " + size + ")");
        }

        return Box.create(holder, InventoryType.CHEST, size, title);
    }

    @Override
    public int getMonsterSpawnLimit() {
        return getWorlds().get(0).getMonsterSpawnLimit();
    }

    @Override
    public int getAnimalSpawnLimit() {
        return getWorlds().get(0).getAnimalSpawnLimit();
    }

    @Override
    public int getWaterAnimalSpawnLimit() {
        return getWorlds().get(0).getWaterAnimalSpawnLimit();
    }

    @Override
    public int getAmbientSpawnLimit() {
        return getWorlds().get(0).getAmbientSpawnLimit();
    }

    @Override
    public boolean isPrimaryThread() {
        return Host.isGameThread();
    }

    @Override
    public String getMotd() {
        return get("motd");
    }

    @Override
    public String getShutdownMessage() {
        return "Server closed";
    }

    @Override
    public WarningState getWarningState() {
        return WarningState.OFF;
    }

    @Override
    public ItemFactory getItemFactory() {
        return Items.FACTORY;
    }

    @Override
    public ScoreboardManager getScoreboardManager() {
        return Boards.MANAGER;
    }

    @Override
    public CachedServerIcon getServerIcon() {
        String icon = get("icon");

        return icon == null ? null : new Picture(icon);
    }

    @Override
    public CachedServerIcon loadServerIcon(File file) throws IOException {
        return loadServerIcon(ImageIO.read(file));
    }

    @Override
    public CachedServerIcon loadServerIcon(BufferedImage image) throws IOException {
        if(image.getWidth() != 64 || image.getHeight() != 64) {
            throw new IllegalArgumentException("Must be 64 pixels wide and 64 pixels high");
        }

        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        ImageIO.write(image, "PNG", bytes);

        return new Picture("data:image/png;base64," + Base64.getEncoder().encodeToString(bytes.toByteArray()));
    }

    @Override
    public void setIdleTimeout(int minutes) {
        Host.call("server.set", "idle_timeout", minutes);
    }

    @Override
    public int getIdleTimeout() {
        return number("idle_timeout");
    }

    @Override
    public ChunkGenerator.ChunkData createChunkData(World world) {
        throw new UnsupportedOperationException("Gravel does not have custom world generators yet");
    }

    @Override
    public UnsafeValues getUnsafe() {
        return Unsafe.VALUES;
    }

    @Override
    public void sendPluginMessage(Plugin plugin, String channel, byte[] data) {
        getOnlinePlayers().forEach(player -> player.sendPluginMessage(plugin, channel, data));
    }

    @Override
    public Set<String> getListeningPluginChannels() {
        return getOnlinePlayers().stream().flatMap(player -> player.getListeningPluginChannels().stream()).collect(Collectors.toSet());
    }

    List<String> complete(CommandSender sender, String line) {
        return commands.tabComplete(sender, line);
    }

    @Override
    public Server.Spigot spigot() {
        return new Server.Spigot() {
            @Override
            public YamlConfiguration getConfig() {
                return settings;
            }

            @Override
            public void broadcast(BaseComponent part) {
                getOnlinePlayers().forEach(player -> player.spigot().sendMessage(part));
            }

            @Override
            public void broadcast(BaseComponent... parts) {
                getOnlinePlayers().forEach(player -> player.spigot().sendMessage(parts));
            }

            @Override
            public void restart() {
                shutdown();
            }
        };
    }

    @Override
    public String toString() {
        return "CraftServer{serverName=Gravel,serverVersion=" + getVersion() + ",minecraftVersion=" + get("minecraft") + "}";
    }
}
