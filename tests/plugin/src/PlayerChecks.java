import org.bukkit.Bukkit;
import org.bukkit.GameMode;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.Sound;
import org.bukkit.Statistic;
import org.bukkit.entity.Player;
import org.bukkit.entity.Snowball;
import org.bukkit.event.inventory.InventoryType;
import org.bukkit.inventory.ItemStack;
import org.bukkit.permissions.PermissionAttachment;
import org.bukkit.plugin.Plugin;
import org.bukkit.potion.PotionEffect;
import org.bukkit.potion.PotionEffectType;
import org.bukkit.scoreboard.Scoreboard;

class PlayerChecks extends Checks {
    private final Player player;

    PlayerChecks(Plugin plugin, Player player) {
        super(plugin);
        this.player = player;
    }

    @Override
    void all() {
        step("person", this::person);
        step("pockets", this::pockets);
        step("state", this::state);
        step("permissions", this::permissions);
        step("flight", this::flight);
        step("teleport", this::teleport);
        step("windows", this::windows);
        step("own scoreboard", this::board);
        step("throwing", this::throwing);
        step("client effects", this::effects);
    }

    private void person() {
        same(Bukkit.getPlayer(player.getName()), player, "by name");
        same(Bukkit.getPlayer(player.getUniqueId()), player, "by id");
        yes(Bukkit.getOnlinePlayers().contains(player), "online");
        yes(player.isOnline() && player.isValid(), "valid");
        yes(player.getAddress() != null, "address");
        player.setDisplayName("Shown");
        same(player.getDisplayName(), "Shown", "display name");
        player.setPlayerListName("Listed");
        same(player.getPlayerListName(), "Listed", "list name");
        player.setDisplayName(null);
        player.setPlayerListName(null);
        same(player.getDisplayName(), player.getName(), "reset name");
    }

    private void pockets() {
        player.getInventory().clear();
        yes(player.getInventory().addItem(new ItemStack(Material.ARROW, 65)).isEmpty(), "added");
        same(player.getInventory().getItem(0).getAmount(), 64, "first slot");
        player.getInventory().setHelmet(new ItemStack(Material.IRON_HELMET));
        same(player.getInventory().getArmorContents()[3].getType(), Material.IRON_HELMET, "helmet");
        player.setItemInHand(new ItemStack(Material.STICK, 2));
        same(player.getItemInHand().getAmount(), 2, "hand");
        player.getItemInHand().setAmount(1);
        same(player.getItemInHand().getAmount(), 1, "live hand");
        ItemStack[] all = player.getInventory().getContents();
        same(all.length, 36, "contents");
        player.getInventory().setContents(all);
        player.getEnderChest().setItem(3, new ItemStack(Material.CAKE));
        same(player.getEnderChest().getItem(3).getType(), Material.CAKE, "ender chest");
        player.updateInventory();
    }

    private void state() {
        player.setHealth(10);
        same(player.getHealth(), 10.0, "health");
        player.setMaxHealth(40);
        same(player.getMaxHealth(), 40.0, "most health");
        player.resetMaxHealth();
        player.setHealth(20);
        player.setFoodLevel(7);
        same(player.getFoodLevel(), 7, "food");
        player.setLevel(5);
        player.setExp(0.5f);
        same(player.getLevel(), 5, "level");
        same(player.getExp(), 0.5f, "progress");
        player.setGameMode(GameMode.CREATIVE);
        same(player.getGameMode(), GameMode.CREATIVE, "mode");
        player.setGameMode(GameMode.SURVIVAL);
        player.addPotionEffect(new PotionEffect(PotionEffectType.NIGHT_VISION, 100, 0));
        yes(player.hasPotionEffect(PotionEffectType.NIGHT_VISION), "effect");
        player.incrementStatistic(Statistic.JUMP, 3);
        yes(player.getStatistic(Statistic.JUMP) >= 3, "statistic");
    }

    private void permissions() {
        yes(player.hasPermission("probe.free"), "default permission");
        yes(!player.hasPermission("probe.secret"), "locked permission");
        PermissionAttachment extra = player.addAttachment(plugin, "probe.secret", true);
        yes(player.hasPermission("probe.secret"), "granted");
        player.removeAttachment(extra);
        yes(!player.hasPermission("probe.secret"), "taken");
    }

    private void flight() {
        yes(!player.getAllowFlight(), "grounded");
        player.setAllowFlight(true);
        player.setFlying(true);
        yes(player.isFlying(), "flying");
        player.setAllowFlight(false);
        player.setWalkSpeed(0.3f);
        same(player.getWalkSpeed(), 0.3f, "speed");
        player.setWalkSpeed(0.2f);
    }

    private void teleport() {
        Location goal = new Location(player.getWorld(), 10.5, 4, 10.5, 90, 0);
        yes(player.teleport(goal), "moved");
        same(player.getLocation().getBlockX(), 10, "place");
        same(player.getLocation().getYaw(), 90f, "turn");
    }

    private void windows() {
        same(player.getOpenInventory().getType(), InventoryType.CRAFTING, "nothing open");
        player.openInventory(Bukkit.createInventory(player, 9, "nine"));
        same(player.getOpenInventory().getTopInventory().getSize(), 9, "size");
        same(player.getOpenInventory().getTitle(), "nine", "title");
        player.closeInventory();
        same(player.getOpenInventory().getType(), InventoryType.CRAFTING, "closed");
        yes(player.openWorkbench(null, true) != null, "workbench");
        player.closeInventory();
    }

    private void board() {
        Scoreboard own = Bukkit.getScoreboardManager().getNewScoreboard();
        own.registerNewObjective("own", "dummy").setDisplayName("Own board");
        own.getObjective("own").setDisplaySlot(org.bukkit.scoreboard.DisplaySlot.SIDEBAR);
        own.getObjective("own").getScore("line").setScore(1);
        player.setScoreboard(own);
        same(player.getScoreboard(), own, "board");
    }

    private void throwing() {
        Snowball ball = player.launchProjectile(Snowball.class);
        same(ball.getShooter(), player, "shooter");
        ball.remove();
    }

    private void effects() {
        player.playSound(player.getLocation(), Sound.LEVEL_UP, 1, 1);
        player.sendTitle("Big", "small");
        player.sendBlockChange(player.getLocation(), Material.GLASS, (byte) 0);
        player.setPlayerTime(18000, false);
        player.resetPlayerTime();
        player.setCompassTarget(player.getLocation());
        player.playEffect(player.getLocation(), org.bukkit.Effect.STEP_SOUND, 1);
        player.spigot().playEffect(player.getLocation(), org.bukkit.Effect.HEART, 0, 0, 0, 0, 0, 0, 5, 16);
        player.sendRawMessage("raw words");
        player.spigot().sendMessage(new net.md_5.bungee.api.chat.TextComponent("a component"));
    }
}
