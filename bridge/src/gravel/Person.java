package gravel;

import java.net.InetSocketAddress;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.stream.Collectors;
import net.md_5.bungee.api.chat.BaseComponent;
import net.md_5.bungee.chat.ComponentSerializer;
import org.bukkit.Achievement;
import org.bukkit.Bukkit;
import org.bukkit.Effect;
import org.bukkit.GameMode;
import org.bukkit.Instrument;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.Note;
import org.bukkit.Sound;
import org.bukkit.Statistic;
import org.bukkit.WeatherType;
import org.bukkit.conversations.Conversation;
import org.bukkit.conversations.ConversationAbandonedEvent;
import org.bukkit.conversations.ManuallyAbandonedConversationCanceller;
import org.bukkit.entity.Entity;
import org.bukkit.entity.EntityType;
import org.bukkit.entity.Player;
import org.bukkit.event.inventory.InventoryType;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.InventoryView;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.PlayerInventory;
import org.bukkit.map.MapView;
import org.bukkit.plugin.Plugin;
import org.bukkit.plugin.messaging.StandardMessenger;
import org.bukkit.scoreboard.Scoreboard;

public final class Person extends Being implements Player {
    private final String name;
    private final InetSocketAddress address;
    private final Talks talks = new Talks();
    private final Map<UUID, Boolean> hidden = new ConcurrentHashMap<>();
    private Location compass;
    private InventoryView view;
    private boolean sleepless;
    private double shownHealth = 20;
    private boolean scaled;

    Person(int id, String name, String host, int port) {
        super(id, EntityType.PLAYER);
        self = this;
        this.name = name;
        address = new InetSocketAddress(host, port);
    }

    private <T> T ask(String key) {
        return Host.call("player.get", id, key);
    }

    private int askNumber(String key) {
        return Nbt.number(ask(key), 0);
    }

    private boolean askFlag(String key) {
        return Nbt.flag(ask(key));
    }

    private float askDecimal(String key) {
        return ((Number) ask(key)).floatValue();
    }

    private void tell(String key, Object value) {
        Host.post("player.set", id, key, value);
    }

    @Override
    public String getName() {
        return name;
    }

    @Override
    public String getDisplayName() {
        String ret = ask("display");

        return ret == null ? name : ret;
    }

    @Override
    public void setDisplayName(String display) {
        tell("display", display);
    }

    @Override
    public String getPlayerListName() {
        String ret = ask("listed_as");

        return ret == null ? name : ret;
    }

    @Override
    public void setPlayerListName(String listed) {
        tell("listed_as", name.equals(listed) ? null : listed);
    }

    @Override
    public void setCompassTarget(Location target) {
        compass = target.clone();
        tell("compass", Realm.cell(target));
    }

    @Override
    public Location getCompassTarget() {
        return compass == null ? getWorld().getSpawnLocation() : compass.clone();
    }

    @Override
    public InetSocketAddress getAddress() {
        return address;
    }

    @Override
    public void sendRawMessage(String message) {
        Host.post("player.message", id, message);
    }

    @Override
    public void sendMessage(String message) {
        if(message != null && !talks.isQuiet()) {
            sendRawMessage(message);
        }
    }

    @Override
    public void kickPlayer(String reason) {
        Host.post("player.kick", id, reason == null ? "" : reason);
    }

    @Override
    public void chat(String message) {
        Host.post("player.chat", id, message);
    }

    @Override
    public boolean performCommand(String command) {
        return Bukkit.dispatchCommand(this, command);
    }

    @Override
    public boolean isSneaking() {
        return askFlag("sneaking");
    }

    @Override
    public void setSneaking(boolean sneaking) {
        tell("sneaking", sneaking);
    }

    @Override
    public boolean isSprinting() {
        return askFlag("sprinting");
    }

    @Override
    public void setSprinting(boolean sprinting) {
        tell("sprinting", sprinting);
    }

    @Override
    public void saveData() {
        Host.post("player.save", id);
    }

    @Override
    public void loadData() {
    }

    @Override
    public void setSleepingIgnored(boolean ignored) {
        sleepless = ignored;
        tell("sleepless", ignored);
    }

    @Override
    public boolean isSleepingIgnored() {
        return sleepless;
    }

    @Override
    public void playNote(Location spot, byte instrument, byte note) {
        Host.post("player.note", id, Realm.cell(spot), (int) instrument, (int) note);
    }

    @Override
    public void playNote(Location spot, Instrument instrument, Note note) {
        playNote(spot, instrument.getType(), note.getId());
    }

    @Override
    public void playSound(Location spot, Sound sound, float volume, float pitch) {
        playSound(spot, Sounds.nameOf(sound), volume, pitch);
    }

    @Override
    public void playSound(Location spot, String sound, float volume, float pitch) {
        Host.post("player.sound", id, Realm.write(spot), sound, volume, pitch);
    }

    @Override
    public void playEffect(Location spot, Effect effect, int data) {
        spigot().playEffect(spot, effect, data, 0, 0, 0, 0, 1, 1, 64);
    }

    @Override
    public <T> void playEffect(Location spot, Effect effect, T data) {
        playEffect(spot, effect, Sounds.dataOf(effect, data));
    }

    @Override
    public void sendBlockChange(Location spot, Material material, byte data) {
        sendBlockChange(spot, material.getId(), data);
    }

    @Override
    public void sendBlockChange(Location spot, int id, byte data) {
        Host.post("player.block", this.id, Realm.cell(spot), id << 4 | data & 15);
    }

    @Override
    public boolean sendChunkChange(Location spot, int width, int height, int depth, byte[] data) {
        return false;
    }

    @Override
    public void sendSignChange(Location spot, String[] lines) {
        String[] shown = Arrays.copyOf(lines == null ? new String[4] : lines, 4);
        Host.post("player.sign", id, Realm.cell(spot), Arrays.stream(shown).map(line -> line == null ? "" : line).collect(Collectors.toList()));
    }

    @Override
    public void sendMap(MapView map) {
        Host.post("player.map", id, (int) map.getId());
    }

    @Override
    public void updateInventory() {
        Host.post("player.refresh", id);
    }

    private static String goal(Achievement achievement) {
        return "achievement." + Sounds.goalName(achievement);
    }

    @Override
    public void awardAchievement(Achievement achievement) {
        if(achievement.hasParent()) {
            awardAchievement(achievement.getParent());
        }

        Host.post("player.set_stat", id, goal(achievement), 1);
    }

    @Override
    public void removeAchievement(Achievement achievement) {
        Host.post("player.set_stat", id, goal(achievement), 0);
        Arrays.stream(Achievement.values()).filter(other -> other.getParent() == achievement).forEach(this::removeAchievement);
    }

    @Override
    public boolean hasAchievement(Achievement achievement) {
        return Host.number("player.stat", id, goal(achievement)) > 0;
    }

    private int count(String stat) {
        return Host.number("player.stat", id, stat);
    }

    private void count(String stat, int value) {
        if(value < 0) {
            throw new IllegalArgumentException("Value must be greater than or equal to 0");
        }

        Host.post("player.set_stat", id, stat, value);
    }

    private void more(String stat, int amount) {
        count(stat, count(stat) + amount);
    }

    @Override
    public void incrementStatistic(Statistic stat) {
        incrementStatistic(stat, 1);
    }

    @Override
    public void decrementStatistic(Statistic stat) {
        decrementStatistic(stat, 1);
    }

    @Override
    public void incrementStatistic(Statistic stat, int amount) {
        more(Sounds.statName(stat), amount);
    }

    @Override
    public void decrementStatistic(Statistic stat, int amount) {
        more(Sounds.statName(stat), -amount);
    }

    @Override
    public void setStatistic(Statistic stat, int value) {
        count(Sounds.statName(stat), value);
    }

    @Override
    public int getStatistic(Statistic stat) {
        return count(Sounds.statName(stat));
    }

    @Override
    public void incrementStatistic(Statistic stat, Material material) {
        incrementStatistic(stat, material, 1);
    }

    @Override
    public void decrementStatistic(Statistic stat, Material material) {
        decrementStatistic(stat, material, 1);
    }

    @Override
    public int getStatistic(Statistic stat, Material material) {
        return count(Sounds.statName(stat, material));
    }

    @Override
    public void incrementStatistic(Statistic stat, Material material, int amount) {
        more(Sounds.statName(stat, material), amount);
    }

    @Override
    public void decrementStatistic(Statistic stat, Material material, int amount) {
        more(Sounds.statName(stat, material), -amount);
    }

    @Override
    public void setStatistic(Statistic stat, Material material, int value) {
        count(Sounds.statName(stat, material), value);
    }

    @Override
    public void incrementStatistic(Statistic stat, EntityType kind) {
        incrementStatistic(stat, kind, 1);
    }

    @Override
    public void decrementStatistic(Statistic stat, EntityType kind) {
        decrementStatistic(stat, kind, 1);
    }

    @Override
    public int getStatistic(Statistic stat, EntityType kind) {
        return count(Sounds.statName(stat, kind));
    }

    @Override
    public void incrementStatistic(Statistic stat, EntityType kind, int amount) {
        more(Sounds.statName(stat, kind), amount);
    }

    @Override
    public void decrementStatistic(Statistic stat, EntityType kind, int amount) {
        more(Sounds.statName(stat, kind), -amount);
    }

    @Override
    public void setStatistic(Statistic stat, EntityType kind, int value) {
        count(Sounds.statName(stat, kind), value);
    }

    @Override
    public void setPlayerTime(long time, boolean relative) {
        tell("time_offset", time);
        tell("time_relative", relative);
    }

    @Override
    public long getPlayerTime() {
        long offset = getPlayerTimeOffset();

        return isPlayerTimeRelative() ? getWorld().getFullTime() + offset : offset;
    }

    @Override
    public long getPlayerTimeOffset() {
        return ((Number) ask("time_offset")).longValue();
    }

    @Override
    public boolean isPlayerTimeRelative() {
        return askFlag("time_relative");
    }

    @Override
    public void resetPlayerTime() {
        setPlayerTime(0, true);
    }

    @Override
    public void setPlayerWeather(WeatherType weather) {
        tell("weather", weather.ordinal());
    }

    @Override
    public WeatherType getPlayerWeather() {
        Object ret = ask("weather");

        return ret == null ? null : WeatherType.values()[(Integer) ret];
    }

    @Override
    public void resetPlayerWeather() {
        tell("weather", null);
    }

    @Override
    public void giveExp(int amount) {
        Host.post("player.experience", id, amount);
    }

    @Override
    public void giveExpLevels(int levels) {
        setLevel(Math.max(getLevel() + levels, 0));
    }

    @Override
    public float getExp() {
        return askDecimal("progress");
    }

    @Override
    public void setExp(float progress) {
        tell("progress", progress);
    }

    @Override
    public int getLevel() {
        return askNumber("level");
    }

    @Override
    public void setLevel(int level) {
        tell("level", level);
    }

    @Override
    public int getTotalExperience() {
        return askNumber("experience");
    }

    @Override
    public void setTotalExperience(int experience) {
        tell("experience", experience);
    }

    @Override
    public float getExhaustion() {
        return askDecimal("exhaustion");
    }

    @Override
    public void setExhaustion(float exhaustion) {
        tell("exhaustion", exhaustion);
    }

    @Override
    public float getSaturation() {
        return askDecimal("saturation");
    }

    @Override
    public void setSaturation(float saturation) {
        tell("saturation", saturation);
    }

    @Override
    public int getFoodLevel() {
        return askNumber("food");
    }

    @Override
    public void setFoodLevel(int food) {
        tell("food", food);
    }

    @Override
    public Location getBedSpawnLocation() {
        return Realm.locationFrom(ask("bed"));
    }

    @Override
    public void setBedSpawnLocation(Location spot) {
        setBedSpawnLocation(spot, false);
    }

    @Override
    public void setBedSpawnLocation(Location spot, boolean force) {
        tell(force ? "forced_bed" : "bed", spot == null ? null : Realm.cell(spot));
    }

    @Override
    public boolean getAllowFlight() {
        return askFlag("can_fly");
    }

    @Override
    public void setAllowFlight(boolean allowed) {
        tell("can_fly", allowed);
    }

    @Override
    public boolean isFlying() {
        return askFlag("flying");
    }

    @Override
    public void setFlying(boolean flying) {
        if(flying && !getAllowFlight()) {
            throw new IllegalArgumentException("Cannot make player fly if getAllowFlight() is false");
        }

        tell("flying", flying);
    }

    private static float checked(float speed) {
        if(speed < -1 || speed > 1) {
            throw new IllegalArgumentException(speed + " is out of range");
        }

        return speed;
    }

    @Override
    public void setFlySpeed(float speed) {
        tell("fly_speed", checked(speed) / 2);
    }

    @Override
    public void setWalkSpeed(float speed) {
        tell("walk_speed", checked(speed) / 2);
    }

    @Override
    public float getFlySpeed() {
        return askDecimal("fly_speed") * 2;
    }

    @Override
    public float getWalkSpeed() {
        return askDecimal("walk_speed") * 2;
    }

    @Override
    public void hidePlayer(Player other) {
        if(other.equals(this)) {
            return;
        }

        hidden.put(other.getUniqueId(), true);
        Host.post("player.hide", id, other.getEntityId(), true);
    }

    @Override
    public void showPlayer(Player other) {
        if(hidden.remove(other.getUniqueId()) != null) {
            Host.post("player.hide", id, other.getEntityId(), false);
        }
    }

    @Override
    public boolean canSee(Player other) {
        return !hidden.containsKey(other.getUniqueId());
    }

    @Override
    public void setTexturePack(String url) {
        setResourcePack(url);
    }

    @Override
    public void setResourcePack(String url) {
        Host.post("player.pack", id, url);
    }

    @Override
    public Scoreboard getScoreboard() {
        return Boards.of(askNumber("board"));
    }

    @Override
    public void setScoreboard(Scoreboard board) {
        if(board == null) {
            throw new IllegalArgumentException("Scoreboard cannot be null");
        }

        Boards chosen = (Boards) board;
        Boards.keep(getUniqueId(), chosen);
        tell("board", chosen.id);
    }

    @Override
    public boolean isHealthScaled() {
        return scaled;
    }

    private void scale(boolean on) {
        scaled = on;
        tell("health_scale", on ? (Object) (float) shownHealth : null);
    }

    @Override
    public void setHealthScaled(boolean on) {
        scale(on);
    }

    @Override
    public void setHealthScale(double shown) {
        if(shown <= 0) {
            throw new IllegalArgumentException("Must be greater than 0");
        }

        shownHealth = shown;
        scale(true);
    }

    @Override
    public double getHealthScale() {
        return shownHealth;
    }

    @Override
    public Entity getSpectatorTarget() {
        Object ret = ask("watching");

        return ret == null ? null : Beings.of((Integer) ret);
    }

    @Override
    public void setSpectatorTarget(Entity target) {
        if(getGameMode() != GameMode.SPECTATOR) {
            throw new IllegalArgumentException("Player must be in spectator mode");
        }

        tell("watching", target == null ? null : target.getEntityId());
    }

    @Override
    public void sendTitle(String title, String subtitle) {
        Host.post("player.title", id, title, subtitle);
    }

    @Override
    public void resetTitle() {
        Host.post("player.title_reset", id);
    }

    @Override
    public PlayerInventory getInventory() {
        return (PlayerInventory) Box.of(InventoryType.PLAYER, Box.PLAYER, id);
    }

    @Override
    public Inventory getEnderChest() {
        return Box.of(InventoryType.ENDER_CHEST, Box.ENDER, id);
    }

    @Override
    public boolean setWindowProperty(InventoryView.Property property, int value) {
        return Host.flag("window.property", id, property.getId(), value);
    }

    void forgetView() {
        view = null;
    }

    @Override
    public InventoryView getOpenInventory() {
        if(view == null) {
            view = Screen.of(this);
        }

        return view;
    }

    private InventoryView opened(boolean done) {
        return done ? getOpenInventory() : null;
    }

    @Override
    public InventoryView openInventory(Inventory inventory) {
        Box box = (Box) inventory;
        boolean done = Host.flag("window.open", id, box.ref, box.getType().name(), box.getTitle());
        InventoryView ret = opened(done);
        if(done && box.ref[0] == Box.CUSTOM) {
            view = new Screen(this, box);
            return view;
        }

        return ret;
    }

    @Override
    public void openInventory(InventoryView wanted) {
        if(!equals(wanted.getPlayer())) {
            throw new IllegalArgumentException("The view belongs to someone else");
        }

        openInventory(wanted.getTopInventory());
        view = wanted;
    }

    private InventoryView openBench(Location spot, boolean force, String kind) {
        Location place = spot == null ? getLocation() : spot;

        return opened(Host.flag("window.bench", id, Realm.cell(place), kind, force));
    }

    @Override
    public InventoryView openWorkbench(Location spot, boolean force) {
        return openBench(spot, force, "WORKBENCH");
    }

    @Override
    public InventoryView openEnchanting(Location spot, boolean force) {
        return openBench(spot, force, "ENCHANTING");
    }

    @Override
    public void closeInventory() {
        Host.post("window.close", id);
    }

    @Override
    public ItemStack getItemInHand() {
        return getInventory().getItemInHand();
    }

    @Override
    public void setItemInHand(ItemStack stack) {
        getInventory().setItemInHand(stack);
    }

    @Override
    public ItemStack getItemOnCursor() {
        ItemStack ret = Items.read(ask("cursor"));

        return ret == null ? new ItemStack(Material.AIR) : ret;
    }

    @Override
    public void setItemOnCursor(ItemStack stack) {
        tell("cursor", Items.write(stack));
    }

    @Override
    public boolean isSleeping() {
        return askFlag("sleeping");
    }

    @Override
    public int getSleepTicks() {
        return askNumber("sleep_ticks");
    }

    @Override
    public GameMode getGameMode() {
        return GameMode.getByValue(askNumber("mode"));
    }

    @Override
    public void setGameMode(GameMode mode) {
        tell("mode", mode.getValue());
    }

    @Override
    public boolean isBlocking() {
        return askFlag("blocking");
    }

    @Override
    public int getExpToLevel() {
        return askNumber("next_level");
    }

    @Override
    public double getEyeHeight() {
        return isSneaking() ? 1.54 : 1.62;
    }

    @Override
    public double getEyeHeight(boolean ignoreSneaking) {
        return ignoreSneaking ? 1.62 : getEyeHeight();
    }

    @Override
    public void remove() {
        throw new UnsupportedOperationException("Cannot remove player entities");
    }

    @Override
    public boolean isConversing() {
        return talks.isTalking();
    }

    @Override
    public void acceptConversationInput(String input) {
        talks.hear(input);
    }

    @Override
    public boolean beginConversation(Conversation conversation) {
        return talks.begin(conversation);
    }

    @Override
    public void abandonConversation(Conversation conversation) {
        abandonConversation(conversation, new ConversationAbandonedEvent(conversation, new ManuallyAbandonedConversationCanceller()));
    }

    @Override
    public void abandonConversation(Conversation conversation, ConversationAbandonedEvent details) {
        talks.abandon(conversation, details);
    }

    @Override
    public void sendPluginMessage(Plugin plugin, String channel, byte[] data) {
        StandardMessenger.validatePluginMessage(Bukkit.getMessenger(), plugin, channel, data);
        Host.post("player.plugin", id, channel, data);
    }

    @Override
    public Set<String> getListeningPluginChannels() {
        List<String> channels = ask("channels");

        return channels.stream().collect(Collectors.toSet());
    }

    @Override
    public boolean isOnline() {
        return Beings.byUuid(getUniqueId()) != null;
    }

    @Override
    public boolean isBanned() {
        return Nbt.flag(Absent.get(getUniqueId(), "banned"));
    }

    @Override
    public void setBanned(boolean banned) {
        Absent.set(getUniqueId(), name, "banned", banned);
    }

    @Override
    public boolean isWhitelisted() {
        return Nbt.flag(Absent.get(getUniqueId(), "listed"));
    }

    @Override
    public void setWhitelisted(boolean listed) {
        Absent.set(getUniqueId(), name, "listed", listed);
    }

    @Override
    public boolean isOp() {
        return Nbt.flag(Absent.get(getUniqueId(), "operator"));
    }

    @Override
    public void setOp(boolean operator) {
        Absent.set(getUniqueId(), name, "operator", operator);
        recalculatePermissions();
    }

    @Override
    public Player getPlayer() {
        return this;
    }

    @Override
    public long getFirstPlayed() {
        return ((Number) ask("first")).longValue();
    }

    @Override
    public long getLastPlayed() {
        return ((Number) ask("last")).longValue();
    }

    @Override
    public boolean hasPlayedBefore() {
        return askFlag("known");
    }

    @Override
    public Map<String, Object> serialize() {
        Map<String, Object> ret = new LinkedHashMap<>();
        ret.put("name", name);

        return ret;
    }

    void enter() {
        for(Person other : new ArrayList<>(Beings.PEOPLE.values())) {
            if(other.hidden.containsKey(getUniqueId())) {
                Host.post("player.hide", other.id, id, true);
            }
        }
    }

    void leave() {
        permissions().clearPermissions();
        talks.end();
        Boards.keep(getUniqueId(), null);
    }

    @Override
    public Player.Spigot spigot() {
        return new Player.Spigot() {
            @Override
            public InetSocketAddress getRawAddress() {
                return address;
            }

            @Override
            public void playEffect(Location spot, Effect effect, int kind, int data, float x, float y, float z, float speed, int count, int radius) {
                Sounds.playEffect(id, spot, effect, kind, data, new float[] {x, y, z, speed}, count, radius);
            }

            @Override
            public boolean getCollidesWithEntities() {
                return askFlag("collides");
            }

            @Override
            public void setCollidesWithEntities(boolean collides) {
                tell("collides", collides);
            }

            @Override
            public void respawn() {
                if(getHealth() <= 0) {
                    Host.post("player.respawn", id);
                }
            }

            @Override
            public String getLocale() {
                return ask("locale");
            }

            @Override
            public Set<Player> getHiddenPlayers() {
                return Beings.PEOPLE.values().stream().filter(other -> !canSee(other)).collect(Collectors.toSet());
            }

            @Override
            public void sendMessage(BaseComponent part) {
                sendMessage(new BaseComponent[] {part});
            }

            @Override
            public void sendMessage(BaseComponent... parts) {
                Host.post("player.json", id, ComponentSerializer.toString(parts));
            }

            @Override
            public boolean isInvulnerable() {
                return flag("invulnerable");
            }
        };
    }

    @Override
    public String toString() {
        return "CraftPlayer{name=" + name + "}";
    }
}
