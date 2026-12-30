import org.bukkit.Bukkit;
import org.bukkit.ChatColor;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.Listener;
import org.bukkit.event.block.SignChangeEvent;
import org.bukkit.event.entity.EntityDamageEvent;
import org.bukkit.event.entity.PlayerDeathEvent;
import org.bukkit.event.inventory.InventoryClickEvent;
import org.bukkit.event.player.AsyncPlayerChatEvent;
import org.bukkit.event.player.AsyncPlayerPreLoginEvent;
import org.bukkit.event.player.PlayerJoinEvent;
import org.bukkit.event.player.PlayerLoginEvent;
import org.bukkit.event.player.PlayerQuitEvent;
import org.bukkit.event.player.PlayerRespawnEvent;
import org.bukkit.event.server.ServerListPingEvent;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.meta.ItemMeta;

public class Rules implements Listener {
    private static final String MENU = "Pick one";

    static void open(Player player) {
        Inventory menu = Bukkit.createInventory(null, 27, MENU);
        ItemStack choice = new ItemStack(Material.DIAMOND);
        ItemMeta meta = choice.getItemMeta();
        meta.setDisplayName(ChatColor.GREEN + "Yes");
        choice.setItemMeta(meta);
        menu.setItem(13, choice);
        player.openInventory(menu);
    }

    @EventHandler
    public void check(AsyncPlayerPreLoginEvent event) {
        if(event.getName().equals("Early")) {
            event.disallow(AsyncPlayerPreLoginEvent.Result.KICK_OTHER, "too early");
        }
    }

    @EventHandler
    public void login(PlayerLoginEvent event) {
        if(event.getPlayer().getName().equals("Banned")) {
            event.disallow(PlayerLoginEvent.Result.KICK_BANNED, "not you");
        }
    }

    @EventHandler
    public void join(PlayerJoinEvent event) {
        event.setJoinMessage("welcome " + event.getPlayer().getName());
    }

    @EventHandler
    public void quit(PlayerQuitEvent event) {
        event.setQuitMessage("bye " + event.getPlayer().getName());
    }

    @EventHandler
    public void chat(AsyncPlayerChatEvent event) {
        event.setFormat("[%1$s] %2$s");
        event.setMessage(event.getMessage().replace("bad", "good"));
    }

    @EventHandler
    public void ping(ServerListPingEvent event) {
        event.setMotd("probed");
        event.setMaxPlayers(123);
    }

    @EventHandler
    public void sign(SignChangeEvent event) {
        event.setLine(0, ChatColor.RED + event.getLine(0));
    }

    @EventHandler
    public void click(InventoryClickEvent event) {
        if(!event.getInventory().getTitle().equals(MENU)) {
            return;
        }

        event.setCancelled(true);
        event.getWhoClicked().sendMessage("picked " + event.getRawSlot());
        Bukkit.getScheduler().runTask(Bukkit.getPluginManager().getPlugin("Probe"), event.getWhoClicked()::closeInventory);
    }

    @EventHandler
    public void fall(EntityDamageEvent event) {
        if(event.getEntity().hasMetadata("soft")) {
            event.setDamage(1);
        }
    }

    @EventHandler
    public void death(PlayerDeathEvent event) {
        event.setDeathMessage(event.getEntity().getName() + " is no more");
        event.setKeepInventory(true);
        event.getDrops().clear();
    }

    @EventHandler
    public void respawn(PlayerRespawnEvent event) {
        event.setRespawnLocation(new Location(event.getPlayer().getWorld(), 30.5, 4, 30.5));
    }
}
