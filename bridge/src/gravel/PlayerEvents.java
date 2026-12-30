package gravel;

import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.UUID;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import org.bukkit.Bukkit;
import org.bukkit.GameMode;
import org.bukkit.Location;
import org.bukkit.Statistic;
import org.bukkit.block.Block;
import org.bukkit.entity.ArmorStand;
import org.bukkit.entity.Egg;
import org.bukkit.entity.EntityType;
import org.bukkit.entity.Fish;
import org.bukkit.entity.Item;
import org.bukkit.entity.Player;
import org.bukkit.event.Event;
import org.bukkit.event.block.Action;
import org.bukkit.event.entity.FoodLevelChangeEvent;
import org.bukkit.event.entity.PlayerLeashEntityEvent;
import org.bukkit.event.player.AsyncPlayerChatEvent;
import org.bukkit.event.player.AsyncPlayerPreLoginEvent;
import org.bukkit.event.player.PlayerAchievementAwardedEvent;
import org.bukkit.event.player.PlayerAnimationEvent;
import org.bukkit.event.player.PlayerArmorStandManipulateEvent;
import org.bukkit.event.player.PlayerBedEnterEvent;
import org.bukkit.event.player.PlayerBedLeaveEvent;
import org.bukkit.event.player.PlayerBucketEmptyEvent;
import org.bukkit.event.player.PlayerBucketEvent;
import org.bukkit.event.player.PlayerBucketFillEvent;
import org.bukkit.event.player.PlayerChangedWorldEvent;
import org.bukkit.event.player.PlayerChatEvent;
import org.bukkit.event.player.PlayerChatTabCompleteEvent;
import org.bukkit.event.player.PlayerCommandPreprocessEvent;
import org.bukkit.event.player.PlayerDropItemEvent;
import org.bukkit.event.player.PlayerEditBookEvent;
import org.bukkit.event.player.PlayerEggThrowEvent;
import org.bukkit.event.player.PlayerExpChangeEvent;
import org.bukkit.event.player.PlayerFishEvent;
import org.bukkit.event.player.PlayerGameModeChangeEvent;
import org.bukkit.event.player.PlayerInteractAtEntityEvent;
import org.bukkit.event.player.PlayerInteractEntityEvent;
import org.bukkit.event.player.PlayerInteractEvent;
import org.bukkit.event.player.PlayerItemBreakEvent;
import org.bukkit.event.player.PlayerItemConsumeEvent;
import org.bukkit.event.player.PlayerItemDamageEvent;
import org.bukkit.event.player.PlayerItemHeldEvent;
import org.bukkit.event.player.PlayerJoinEvent;
import org.bukkit.event.player.PlayerKickEvent;
import org.bukkit.event.player.PlayerLevelChangeEvent;
import org.bukkit.event.player.PlayerLoginEvent;
import org.bukkit.event.player.PlayerMoveEvent;
import org.bukkit.event.player.PlayerPickupItemEvent;
import org.bukkit.event.player.PlayerPortalEvent;
import org.bukkit.event.player.PlayerQuitEvent;
import org.bukkit.event.player.PlayerResourcePackStatusEvent;
import org.bukkit.event.player.PlayerRespawnEvent;
import org.bukkit.event.player.PlayerShearEntityEvent;
import org.bukkit.event.player.PlayerStatisticIncrementEvent;
import org.bukkit.event.player.PlayerTeleportEvent;
import org.bukkit.event.player.PlayerToggleFlightEvent;
import org.bukkit.event.player.PlayerToggleSneakEvent;
import org.bukkit.event.player.PlayerToggleSprintEvent;
import org.bukkit.event.player.PlayerUnleashEntityEvent;
import org.bukkit.event.player.PlayerVelocityEvent;
import org.bukkit.inventory.EquipmentSlot;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.meta.BookMeta;
import org.spigotmc.event.player.PlayerSpawnLocationEvent;

final class PlayerEvents {
    private static final ExecutorService ASIDE = Executors.newCachedThreadPool(PlayerEvents::thread);
    private static final ExecutorService CHAT = Executors.newSingleThreadExecutor(PlayerEvents::thread);

    private PlayerEvents() {
    }

    private static Thread thread(Runnable job) {
        Thread ret = new Thread(job, "Plugin events");
        ret.setDaemon(true);

        return ret;
    }

    private static void aside(ExecutorService where, Runnable job) {
        where.execute(() -> {
            try {
                job.run();
            }
            catch(RuntimeException error) {
                Output.problem("A plugin caused a problem", error);
            }
        });
    }

    static void register() {
        Events.raw("prelogin", PlayerEvents::check, AsyncPlayerPreLoginEvent.class);
        Events.raw("login", PlayerEvents::login);
        Events.raw("join", PlayerEvents::join);
        Events.raw("quit", PlayerEvents::quit);
        Events.add("kick", PlayerKickEvent.class, args -> new PlayerKickEvent(args.person(0), args.text(1), args.text(2)),
            event -> Events.unless(event, Events.reply("reason", event.getReason(), "leave", event.getLeaveMessage())));
        Events.add("spawn_spot", PlayerSpawnLocationEvent.class, args -> new PlayerSpawnLocationEvent(args.person(0), args.location(1)),
            event -> Realm.write(event.getSpawnLocation()));

        Events.raw("chat", PlayerEvents::chat);
        Events.add("command", PlayerCommandPreprocessEvent.class, args -> new PlayerCommandPreprocessEvent(args.person(0), args.text(1)),
            event -> Events.unless(event, event.getMessage()));
        Events.raw("complete_chat", PlayerEvents::complete, PlayerChatTabCompleteEvent.class);

        Events.raw("move", PlayerEvents::move, PlayerMoveEvent.class);
        Events.raw("teleport", PlayerEvents::teleport, PlayerTeleportEvent.class);
        Events.raw("portal", PlayerEvents::portal, PlayerPortalEvent.class);
        Events.add("changed_world", PlayerChangedWorldEvent.class, args -> new PlayerChangedWorldEvent(args.person(0), Realm.of(args.number(1))));
        Events.add("respawn", PlayerRespawnEvent.class, args -> new PlayerRespawnEvent(args.person(0), args.location(1), args.flag(2)),
            event -> Realm.write(event.getRespawnLocation()));
        Events.add("velocity", PlayerVelocityEvent.class, args -> new PlayerVelocityEvent(args.person(0), Events.vector(args.list(1))),
            event -> Events.unless(event, Events.write(event.getVelocity())));

        actions();
        items();
        numbers();
    }

    private static void actions() {
        Events.raw("interact", PlayerEvents::interact, PlayerInteractEvent.class);
        Events.add("interact_entity", PlayerInteractEntityEvent.class, args -> new PlayerInteractEntityEvent(args.person(0), args.entity(1)));
        Events.add("interact_at", PlayerInteractAtEntityEvent.class,
            args -> new PlayerInteractAtEntityEvent(args.person(0), args.entity(1), Events.vector(args.list(2))));
        Events.add("stand", PlayerArmorStandManipulateEvent.class, args -> new PlayerArmorStandManipulateEvent(args.person(0),
            (ArmorStand) args.entity(1), args.item(2), args.item(3), EquipmentSlot.values()[args.number(4)]));
        Events.add("shear", PlayerShearEntityEvent.class, args -> new PlayerShearEntityEvent(args.person(0), args.entity(1)));
        Events.add("leash", PlayerLeashEntityEvent.class, args -> new PlayerLeashEntityEvent(args.entity(1), args.person(0), args.person(0)));
        Events.add("unleash", PlayerUnleashEntityEvent.class, args -> new PlayerUnleashEntityEvent(args.entity(1), args.person(0)));

        Events.add("bed_enter", PlayerBedEnterEvent.class, args -> new PlayerBedEnterEvent(args.person(0), args.block(1)));
        Events.add("bed_leave", PlayerBedLeaveEvent.class, args -> new PlayerBedLeaveEvent(args.person(0), args.block(1)));
        Events.add("sneak", PlayerToggleSneakEvent.class, args -> new PlayerToggleSneakEvent(args.person(0), args.flag(1)));
        Events.add("sprint", PlayerToggleSprintEvent.class, args -> new PlayerToggleSprintEvent(args.person(0), args.flag(1)));
        Events.add("flight", PlayerToggleFlightEvent.class, args -> new PlayerToggleFlightEvent(args.person(0), args.flag(1)));
        Events.add("swing", PlayerAnimationEvent.class, args -> new PlayerAnimationEvent(args.person(0)));
        Events.add("mode", PlayerGameModeChangeEvent.class,
            args -> new PlayerGameModeChangeEvent(args.person(0), GameMode.getByValue(args.number(1))));
        Events.add("pack", PlayerResourcePackStatusEvent.class,
            args -> new PlayerResourcePackStatusEvent(args.person(0), PlayerResourcePackStatusEvent.Status.values()[args.number(1)]));
        Events.add("fish", PlayerFishEvent.class, args -> new PlayerFishEvent(args.person(0), args.entity(1), (Fish) args.entity(2),
            PlayerFishEvent.State.valueOf(args.text(3))), event -> Events.unless(event, event.getExpToDrop()));
        Events.add("egg", PlayerEggThrowEvent.class, args -> new PlayerEggThrowEvent(args.person(0), (Egg) args.entity(1), args.flag(2),
            (byte) args.number(3), EntityType.CHICKEN), event -> Events.reply("hatching", event.isHatching(), "count", (int) event.getNumHatches(),
            "kind", Beings.nameOf(event.getHatchingType())));
    }

    private static void items() {
        Events.add("drop", PlayerDropItemEvent.class, args -> new PlayerDropItemEvent(args.person(0), (Item) args.entity(1)));
        Events.add("pickup", PlayerPickupItemEvent.class,
            args -> new PlayerPickupItemEvent(args.person(0), (Item) args.entity(1), args.number(2)));
        Events.add("held", PlayerItemHeldEvent.class, args -> new PlayerItemHeldEvent(args.person(0), args.number(1), args.number(2)));
        Events.add("consume", PlayerItemConsumeEvent.class, args -> new PlayerItemConsumeEvent(args.person(0), args.item(1)),
            event -> Events.unless(event, Items.write(event.getItem())));
        Events.add("item_break", PlayerItemBreakEvent.class, args -> new PlayerItemBreakEvent(args.person(0), args.item(1)));
        Events.add("item_damage", PlayerItemDamageEvent.class,
            args -> new PlayerItemDamageEvent(args.person(0), args.item(1), args.number(2)), event -> Events.unless(event, event.getDamage()));
        Events.add("bucket_fill", PlayerBucketFillEvent.class, args -> new PlayerBucketFillEvent(args.person(0), args.block(1),
            Cell.side(args.number(2)), Events.material(args.number(3)), args.item(4)), PlayerEvents::bucket);
        Events.add("bucket_empty", PlayerBucketEmptyEvent.class, args -> new PlayerBucketEmptyEvent(args.person(0), args.block(1),
            Cell.side(args.number(2)), Events.material(args.number(3)), args.item(4)), PlayerEvents::bucket);
        Events.raw("book", PlayerEvents::book, PlayerEditBookEvent.class);
    }

    private static void numbers() {
        Events.add("experience", PlayerExpChangeEvent.class, args -> new PlayerExpChangeEvent(args.person(0), args.number(1)),
            PlayerExpChangeEvent::getAmount);
        Events.add("level", PlayerLevelChangeEvent.class, args -> new PlayerLevelChangeEvent(args.person(0), args.number(1), args.number(2)));
        Events.add("food", FoodLevelChangeEvent.class, args -> new FoodLevelChangeEvent(args.person(0), args.number(1)),
            event -> Events.unless(event, event.getFoodLevel()));
        Events.add("achievement", PlayerAchievementAwardedEvent.class,
            args -> new PlayerAchievementAwardedEvent(args.person(0), Sounds.goalOf(args.text(1))));
        Events.raw("statistic", PlayerEvents::count, PlayerStatisticIncrementEvent.class);
    }

    private static Object count(Args args) {
        String name = args.text(1);
        Statistic stat = Sounds.statOf(name);
        if(stat == null) {
            return null;
        }

        int before = args.number(2);
        int after = args.number(3);
        String detail = name.substring(name.lastIndexOf('.') + 1);
        if(stat.isBlock() || stat.getType() == Statistic.Type.ITEM) {
            return Events.cancelled(Events.fire(new PlayerStatisticIncrementEvent(args.person(0), stat, before, after,
                Unsafe.VALUES.getMaterialFromInternalName(detail))));
        }

        if(stat.getType() == Statistic.Type.ENTITY) {
            return Events.cancelled(Events.fire(new PlayerStatisticIncrementEvent(args.person(0), stat, before, after, EntityType.fromName(detail))));
        }

        return Events.cancelled(Events.fire(new PlayerStatisticIncrementEvent(args.person(0), stat, before, after)));
    }

    private static Object bucket(PlayerBucketEvent event) {
        return Events.unless(event, Items.write(event.getItemStack()));
    }

    private static Object check(Args args) {
        int token = args.number(0);
        String name = args.text(1);
        UUID uuid = UUID.fromString(args.text(2));
        InetAddress address = new InetSocketAddress(args.text(3), 0).getAddress();
        aside(ASIDE, () -> {
            AsyncPlayerPreLoginEvent event = new AsyncPlayerPreLoginEvent(name, address, uuid);
            try {
                Events.fire(event);
            }
            finally {
                boolean fine = event.getLoginResult() == AsyncPlayerPreLoginEvent.Result.ALLOWED;
                Host.post("login.checked", token, fine ? null : event.getKickMessage());
            }
        });

        return null;
    }

    private static Object login(Args args) {
        Person person = new Person(args.number(0), args.text(1), args.text(2), args.number(3));
        Beings.PEOPLE.put(person.getEntityId(), person);
        PlayerLoginEvent event = new PlayerLoginEvent(person, args.text(4), person.getAddress().getAddress());
        String refusal = args.text(5);
        if(refusal != null) {
            event.disallow(PlayerLoginEvent.Result.values()[args.number(6)], refusal);
        }

        Events.fire(event);
        if(event.getResult() == PlayerLoginEvent.Result.ALLOWED) {
            return null;
        }

        Beings.PEOPLE.remove(person.getEntityId());
        person.leave();

        return event.getKickMessage();
    }

    private static Object join(Args args) {
        Person person = args.person(0);
        person.enter();

        return Events.fire(new PlayerJoinEvent(person, args.text(1))).getJoinMessage();
    }

    private static Object quit(Args args) {
        Person person = args.person(0);
        if(person == null) {
            return args.text(1);
        }

        String ret = Events.fire(new PlayerQuitEvent(person, args.text(1))).getQuitMessage();
        person.leave();
        Beings.PEOPLE.remove(person.getEntityId());

        return ret;
    }

    private static Object chat(Args args) {
        Person person = args.person(0);
        String message = args.text(1);
        if(person.isConversing()) {
            person.acceptConversationInput(message);
            return true;
        }

        if(!Events.isHeard(AsyncPlayerChatEvent.class) && !Events.isHeard(PlayerChatEvent.class)) {
            return null;
        }

        if(args.flag(2)) {
            talk(person, message, false);
            return true;
        }

        aside(CHAT, () -> talk(person, message, true));

        return true;
    }

    private static void talk(Person person, String message, boolean async) {
        AsyncPlayerChatEvent event = new AsyncPlayerChatEvent(async, person, message, new HashSet<>(Beings.PEOPLE.values()));
        Events.fire(event);
        if(!Events.isHeard(PlayerChatEvent.class)) {
            say(event);
            return;
        }

        Host.later(() -> {
            PlayerChatEvent old = new PlayerChatEvent(person, event.getMessage(), event.getFormat(), event.getRecipients());
            old.setCancelled(event.isCancelled());
            Events.fire(old);
            event.setCancelled(old.isCancelled());
            event.setMessage(old.getMessage());
            event.setFormat(old.getFormat());
            say(event);
        });
    }

    private static void say(AsyncPlayerChatEvent event) {
        if(event.isCancelled()) {
            return;
        }

        String line = String.format(event.getFormat(), event.getPlayer().getDisplayName(), event.getMessage());
        Bukkit.getConsoleSender().sendMessage(line);
        event.getRecipients().forEach(listener -> listener.sendMessage(line));
    }

    private static Object complete(Args args) {
        PlayerChatTabCompleteEvent event = new PlayerChatTabCompleteEvent(args.person(0), args.text(1), args.list(2));

        return new ArrayList<>(Events.fire(event).getTabCompletions());
    }

    private static Object move(Args args) {
        Location from = args.location(1);
        Location to = args.location(2);
        PlayerMoveEvent event = Events.fire(new PlayerMoveEvent(args.person(0), from, to.clone()));

        return Events.unless(event, Events.moved(to, event.getTo()));
    }

    private static Object teleport(Args args) {
        Location to = args.location(2);
        PlayerTeleportEvent event = new PlayerTeleportEvent(args.person(0), args.location(1), to.clone(),
            PlayerTeleportEvent.TeleportCause.valueOf(args.text(3)));
        Events.fire(event);

        return Events.unless(event, Events.moved(to, event.getTo()));
    }

    private static Object portal(Args args) {
        Location to = args.location(2);
        PlayerPortalEvent event = new PlayerPortalEvent(args.person(0), args.location(1), to.clone(), Portals.AGENT,
            PlayerTeleportEvent.TeleportCause.valueOf(args.text(3)));
        Events.fire(event);

        return Events.unless(event, Events.moved(to, event.getTo()));
    }

    private static Object interact(Args args) {
        Player person = args.person(0);
        Block block = args.block(2);
        ItemStack held = person.getItemInHand();
        PlayerInteractEvent event = new PlayerInteractEvent(person, Action.values()[args.number(1)], held, block, Cell.side(args.number(3)));
        Events.fire(event);
        boolean blockDenied = event.useInteractedBlock() == Event.Result.DENY;
        boolean itemDenied = event.useItemInHand() == Event.Result.DENY
            || block != null && blockDenied && event.useItemInHand() != Event.Result.ALLOW;

        return (blockDenied ? 1 : 0) | (itemDenied ? 2 : 0);
    }

    private static Object book(Args args) {
        ItemStack before = args.item(2);
        ItemStack after = args.item(3);
        PlayerEditBookEvent event = new PlayerEditBookEvent(args.person(0), args.number(1), (BookMeta) before.getItemMeta(),
            (BookMeta) after.getItemMeta(), args.flag(4));
        Events.fire(event);
        after.setItemMeta(event.getNewBookMeta());

        return Events.unless(event, Items.write(after));
    }
}
