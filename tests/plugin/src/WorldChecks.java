import java.util.Arrays;
import java.util.Date;
import java.util.Iterator;
import java.util.List;
import java.util.concurrent.TimeUnit;
import org.bukkit.BanList;
import org.bukkit.Bukkit;
import org.bukkit.ChatColor;
import org.bukkit.Color;
import org.bukkit.DyeColor;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.OfflinePlayer;
import org.bukkit.SkullType;
import org.bukkit.TreeType;
import org.bukkit.World;
import org.bukkit.WorldBorder;
import org.bukkit.block.Banner;
import org.bukkit.block.Block;
import org.bukkit.block.BlockFace;
import org.bukkit.block.BlockState;
import org.bukkit.block.Chest;
import org.bukkit.block.CreatureSpawner;
import org.bukkit.block.Furnace;
import org.bukkit.block.Jukebox;
import org.bukkit.block.Sign;
import org.bukkit.block.Skull;
import org.bukkit.block.banner.Pattern;
import org.bukkit.block.banner.PatternType;
import org.bukkit.configuration.file.YamlConfiguration;
import org.bukkit.enchantments.Enchantment;
import org.bukkit.entity.ArmorStand;
import org.bukkit.entity.Entity;
import org.bukkit.entity.EntityType;
import org.bukkit.entity.Horse;
import org.bukkit.entity.Item;
import org.bukkit.entity.LivingEntity;
import org.bukkit.entity.Sheep;
import org.bukkit.entity.Slime;
import org.bukkit.entity.Villager;
import org.bukkit.entity.Zombie;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.ItemFlag;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.Recipe;
import org.bukkit.inventory.ShapedRecipe;
import org.bukkit.inventory.meta.BookMeta;
import org.bukkit.inventory.meta.ItemMeta;
import org.bukkit.inventory.meta.LeatherArmorMeta;
import org.bukkit.inventory.meta.PotionMeta;
import org.bukkit.inventory.meta.SkullMeta;
import org.bukkit.material.Wool;
import org.bukkit.metadata.FixedMetadataValue;
import org.bukkit.plugin.Plugin;
import org.bukkit.potion.PotionEffect;
import org.bukkit.potion.PotionEffectType;
import org.bukkit.scoreboard.DisplaySlot;
import org.bukkit.scoreboard.Objective;
import org.bukkit.scoreboard.Scoreboard;
import org.bukkit.scoreboard.Team;
import org.bukkit.util.EulerAngle;
import org.bukkit.util.Vector;

class WorldChecks extends Checks {
    private World world;

    WorldChecks(Plugin plugin) {
        super(plugin);
    }

    @Override
    void all() {
        world = Bukkit.getWorlds().get(0);
        step("server", this::server);
        step("worlds", this::worlds);
        step("blocks", this::blocks);
        step("signs", this::signs);
        step("chests", this::chests);
        step("tiles", this::tiles);
        step("mobs", this::mobs);
        step("items on the ground", this::droppedItems);
        step("stands", this::stands);
        step("item data", this::itemData);
        step("recipes", this::recipes);
        step("scoreboards", this::scoreboards);
        step("border", this::border);
        step("bans", this::bans);
        step("weather and rules", this::weather);
        step("explosions and trees", this::explosions);
        step("chunks", this::chunks);
        step("maps", this::maps);
        step("commands", this::commands);
        step("metadata", this::metadata);
        step("tasks", this::tasks);
        step("offline players", this::offline);
    }

    private Block at(int x, int y, int z) {
        return world.getBlockAt(x, y, z);
    }

    private Location spot(int x, int z) {
        return new Location(world, x + 0.5, 4, z + 0.5);
    }

    private void server() {
        yes(Bukkit.getVersion().contains("1.8"), "version " + Bukkit.getVersion());
        yes(Bukkit.getBukkitVersion().startsWith("1.8.8"), "api " + Bukkit.getBukkitVersion());
        same(Bukkit.getPluginManager().getPlugin("Probe"), plugin, "plugin lookup");
        yes(Bukkit.isPrimaryThread(), "main thread");
        yes(Bukkit.getMaxPlayers() > 0, "player limit");
        yes(plugin.getDataFolder().isDirectory(), "data folder");
        Bukkit.getLogger().info("probe logs");
    }

    private void worlds() {
        same(Bukkit.getWorlds().size(), 3, "worlds");
        same(Bukkit.getWorld("world"), world, "world by name");
        same(Bukkit.getWorld(world.getUID()), world, "world by id");
        same(world.getEnvironment(), World.Environment.NORMAL, "environment");
        same(Bukkit.getWorlds().get(1).getEnvironment(), World.Environment.NETHER, "nether");
        same(world.getMaxHeight(), 256, "height");
        world.setSpawnLocation(3, 4, 5);
        same(world.getSpawnLocation().getBlockZ(), 5, "spawn");
        yes(world.getHighestBlockYAt(0, 0) > 0, "highest block");
        same(world.getBiome(0, 0), org.bukkit.block.Biome.PLAINS, "biome");
        world.setFullTime(6000);
        same(world.getTime(), 6000L, "time");
    }

    private void blocks() {
        Block block = at(20, 10, 20);
        block.setType(Material.STONE);
        same(block.getType(), Material.STONE, "type");
        block.setTypeIdAndData(35, (byte) 14, true);
        same(((Wool) block.getState().getData()).getColor(), DyeColor.RED, "wool color");
        BlockState state = block.getState();
        block.setType(Material.AIR);
        yes(block.isEmpty(), "air");
        yes(state.update(true), "state update");
        same(block.getData(), (byte) 14, "restored data");
        same(block.getRelative(BlockFace.UP).getY(), 11, "relative");
        same(block.getDrops().iterator().next().getType(), Material.WOOL, "drops");
        yes(block.breakNaturally(), "break");
        same(block.getType(), Material.AIR, "broken");
        at(21, 10, 20).setType(Material.SAND, false);
        same(at(21, 10, 20).getType(), Material.SAND, "sand without physics");
        at(21, 10, 20).setType(Material.AIR);
        at(20, 10, 22).setType(Material.REDSTONE_BLOCK);
        yes(at(20, 10, 23).isBlockIndirectlyPowered() || at(20, 10, 23).getBlockPower() > 0, "redstone power");
        at(20, 10, 22).setType(Material.AIR);
    }

    private void signs() {
        at(22, 10, 20).setType(Material.SIGN_POST);
        Sign sign = (Sign) at(22, 10, 20).getState();
        sign.setLine(0, ChatColor.BLUE + "[Shop]");
        sign.setLine(1, "two");
        yes(sign.update(), "update");
        Sign again = (Sign) at(22, 10, 20).getState();
        same(again.getLine(0), ChatColor.BLUE + "[Shop]", "first line");
        same(again.getLine(1), "two", "second line");
        same(again.getLine(3), "", "empty line");
    }

    private void chests() {
        at(24, 10, 20).setType(Material.CHEST);
        Chest chest = (Chest) at(24, 10, 20).getState();
        same(chest.getInventory().getSize(), 27, "size");
        chest.getInventory().addItem(new ItemStack(Material.DIAMOND, 70));
        same(chest.getInventory().getItem(1).getAmount(), 6, "second stack");
        yes(chest.getInventory().contains(Material.DIAMOND, 70), "contains");
        ItemStack live = chest.getInventory().getItem(0);
        live.setAmount(3);
        same(((Chest) at(24, 10, 20).getState()).getInventory().getItem(0).getAmount(), 3, "live item");
        chest.getInventory().removeItem(new ItemStack(Material.DIAMOND, 9));
        same(chest.getInventory().firstEmpty(), 0, "emptied");
        at(25, 10, 20).setType(Material.CHEST);
        same(chest.getInventory().getHolder().getInventory().getSize(), 54, "double chest");
        at(24, 10, 20).setType(Material.AIR);
        at(25, 10, 20).setType(Material.AIR);
    }

    private void tiles() {
        at(26, 10, 20).setType(Material.FURNACE);
        Furnace furnace = (Furnace) at(26, 10, 20).getState();
        furnace.getInventory().setFuel(new ItemStack(Material.COAL, 4));
        furnace.setBurnTime((short) 100);
        furnace.update();
        same(((Furnace) at(26, 10, 20).getState()).getBurnTime(), (short) 100, "burn time");
        at(27, 10, 20).setType(Material.MOB_SPAWNER);
        CreatureSpawner spawner = (CreatureSpawner) at(27, 10, 20).getState();
        spawner.setSpawnedType(EntityType.BLAZE);
        spawner.update();
        same(((CreatureSpawner) at(27, 10, 20).getState()).getSpawnedType(), EntityType.BLAZE, "spawner");
        at(27, 10, 20).setType(Material.AIR);
        at(28, 10, 20).setType(Material.JUKEBOX);
        Jukebox jukebox = (Jukebox) at(28, 10, 20).getState();
        jukebox.setPlaying(Material.GOLD_RECORD);
        jukebox.update();
        same(((Jukebox) at(28, 10, 20).getState()).getPlaying(), Material.GOLD_RECORD, "record");
        at(29, 10, 20).setType(Material.SKULL);
        Skull skull = (Skull) at(29, 10, 20).getState();
        skull.setSkullType(SkullType.CREEPER);
        skull.setRotation(BlockFace.EAST);
        skull.update();
        same(((Skull) at(29, 10, 20).getState()).getSkullType(), SkullType.CREEPER, "skull");
        at(30, 10, 20).setType(Material.STANDING_BANNER);
        Banner banner = (Banner) at(30, 10, 20).getState();
        banner.setBaseColor(DyeColor.LIME);
        banner.addPattern(new Pattern(DyeColor.BLACK, PatternType.CROSS));
        banner.update();
        same(((Banner) at(30, 10, 20).getState()).numberOfPatterns(), 1, "banner");
    }

    private void mobs() {
        Zombie zombie = world.spawn(spot(40, 40), Zombie.class);
        yes(zombie.isValid(), "valid");
        same(zombie.getType(), EntityType.ZOMBIE, "type");
        zombie.setMaxHealth(60);
        zombie.setHealth(50);
        same(zombie.getHealth(), 50.0, "health");
        zombie.damage(8);
        yes(zombie.getHealth() < 50, "damaged " + zombie.getHealth());
        zombie.setBaby(true);
        yes(zombie.isBaby(), "baby");
        zombie.setCustomName("Bob");
        zombie.setCustomNameVisible(true);
        same(zombie.getCustomName(), "Bob", "name");
        zombie.getEquipment().setHelmet(new ItemStack(Material.DIAMOND_HELMET));
        same(zombie.getEquipment().getHelmet().getType(), Material.DIAMOND_HELMET, "helmet");
        yes(zombie.addPotionEffect(new PotionEffect(PotionEffectType.SPEED, 200, 1)), "effect");
        yes(zombie.hasPotionEffect(PotionEffectType.SPEED), "has effect");
        zombie.removePotionEffect(PotionEffectType.SPEED);
        same(zombie.getActivePotionEffects().size(), 0, "effects");
        zombie.setVelocity(new Vector(0, 0.5, 0));
        same(zombie.getVelocity().getY(), 0.5, "velocity");
        yes(zombie.teleport(spot(42, 42)), "teleport");
        same(zombie.getLocation().getBlockX(), 42, "place");
        yes(zombie.getNearbyEntities(3, 3, 3) != null, "nearby");
        same(Bukkit.getWorlds().get(0).getEntitiesByClass(Zombie.class).contains(zombie), true, "listed");
        zombie.setFireTicks(20);
        same(zombie.getFireTicks(), 20, "fire");
        Sheep sheep = (Sheep) world.spawnEntity(spot(44, 40), EntityType.SHEEP);
        sheep.setColor(DyeColor.PINK);
        same(sheep.getColor(), DyeColor.PINK, "sheep color");
        sheep.setSheared(true);
        yes(sheep.isSheared(), "sheared");
        yes(zombie.setPassenger(sheep), "ride");
        same(zombie.getPassenger(), sheep, "passenger");
        yes(sheep.leaveVehicle(), "leave");
        Slime slime = world.spawn(spot(46, 40), Slime.class);
        slime.setSize(4);
        same(slime.getSize(), 4, "slime");
        Horse horse = world.spawn(spot(48, 40), Horse.class);
        horse.setVariant(Horse.Variant.DONKEY);
        horse.setCarryingChest(true);
        horse.setTamed(true);
        same(horse.getInventory().getSize(), 17, "donkey chest");
        Villager villager = world.spawn(spot(50, 40), Villager.class);
        villager.setProfession(Villager.Profession.BUTCHER);
        same(villager.getProfession(), Villager.Profession.BUTCHER, "job");
        ((LivingEntity) villager).setHealth(0);
        yes(villager.isDead(), "dead");
        Arrays.<Entity>asList(zombie, sheep, slime, horse).forEach(Entity::remove);
        yes(!zombie.isValid(), "removed");
    }

    private void droppedItems() {
        Item item = world.dropItem(spot(52, 40), new ItemStack(Material.APPLE, 5));
        same(item.getItemStack().getAmount(), 5, "amount");
        item.setPickupDelay(100);
        same(item.getPickupDelay(), 100, "delay");
        item.setItemStack(new ItemStack(Material.BREAD));
        same(item.getItemStack().getType(), Material.BREAD, "changed");
        item.remove();
    }

    private void stands() {
        ArmorStand stand = world.spawn(spot(54, 40), ArmorStand.class);
        stand.setVisible(false);
        stand.setGravity(false);
        stand.setArms(true);
        stand.setMarker(true);
        stand.setHeadPose(new EulerAngle(Math.PI / 2, 0, 0));
        stand.setHelmet(new ItemStack(Material.PUMPKIN));
        yes(!stand.isVisible() && !stand.hasGravity() && stand.hasArms() && stand.isMarker(), "flags");
        yes(Math.abs(stand.getHeadPose().getX() - Math.PI / 2) < 0.001, "pose");
        same(stand.getHelmet().getType(), Material.PUMPKIN, "helmet");
        stand.remove();
    }

    private void itemData() throws Exception {
        ItemStack sword = new ItemStack(Material.DIAMOND_SWORD);
        ItemMeta meta = sword.getItemMeta();
        meta.setDisplayName(ChatColor.GOLD + "Blade");
        meta.setLore(Arrays.asList("one", "two"));
        meta.addEnchant(Enchantment.DAMAGE_ALL, 7, true);
        meta.addItemFlags(ItemFlag.HIDE_ENCHANTS);
        meta.spigot().setUnbreakable(true);
        sword.setItemMeta(meta);
        Inventory box = Bukkit.createInventory(null, 9, "box");
        box.setItem(0, sword);
        same(box.getItem(0), sword, "box copy");
        same(box.getItem(0).getEnchantmentLevel(Enchantment.DAMAGE_ALL), 7, "enchantment");
        round(sword);

        ItemStack boots = new ItemStack(Material.LEATHER_BOOTS);
        LeatherArmorMeta dye = (LeatherArmorMeta) boots.getItemMeta();
        dye.setColor(Color.fromRGB(1, 2, 3));
        boots.setItemMeta(dye);
        round(boots);

        ItemStack book = new ItemStack(Material.WRITTEN_BOOK);
        BookMeta pages = (BookMeta) book.getItemMeta();
        pages.setTitle("T");
        pages.setAuthor("A");
        pages.addPage("page one", "page two");
        book.setItemMeta(pages);
        same(((BookMeta) book.getItemMeta()).getPageCount(), 2, "pages");
        round(book);

        ItemStack potion = new ItemStack(Material.POTION);
        PotionMeta brew = (PotionMeta) potion.getItemMeta();
        brew.addCustomEffect(new PotionEffect(PotionEffectType.JUMP, 100, 2), true);
        potion.setItemMeta(brew);
        round(potion);

        ItemStack head = new ItemStack(Material.SKULL_ITEM, 1, (short) 3);
        SkullMeta owner = (SkullMeta) head.getItemMeta();
        owner.setOwner("Someone");
        head.setItemMeta(owner);
        same(((SkullMeta) head.getItemMeta()).getOwner(), "Someone", "owner");
        round(head);
    }

    private void round(ItemStack stack) throws Exception {
        YamlConfiguration saved = new YamlConfiguration();
        saved.set("item", stack);
        YamlConfiguration loaded = new YamlConfiguration();
        loaded.loadFromString(saved.saveToString());
        same(loaded.getItemStack("item"), stack, "saved item");
    }

    private void recipes() {
        ShapedRecipe recipe = new ShapedRecipe(new ItemStack(Material.BEDROCK, 2));
        recipe.shape("dd", "dd");
        recipe.setIngredient('d', Material.DIRT);
        yes(Bukkit.addRecipe(recipe), "add");
        same(Bukkit.getRecipesFor(new ItemStack(Material.BEDROCK)).size(), 1, "found");
        Iterator<Recipe> all = Bukkit.recipeIterator();
        int count = 0;
        while(all.hasNext()) {
            Recipe next = all.next();
            count++;
            if(next.getResult().getType() == Material.BOW) {
                all.remove();
            }
        }

        yes(count > 300, "count " + count);
        same(Bukkit.getRecipesFor(new ItemStack(Material.BOW)).size(), 0, "removed");
    }

    private void scoreboards() {
        Scoreboard main = Bukkit.getScoreboardManager().getMainScoreboard();
        Objective goal = main.registerNewObjective("kills", "dummy");
        goal.setDisplayName("Kills");
        goal.setDisplaySlot(DisplaySlot.SIDEBAR);
        goal.getScore("Bob").setScore(5);
        same(main.getObjective("kills").getScore("Bob").getScore(), 5, "score");
        same(main.getObjective(DisplaySlot.SIDEBAR).getName(), "kills", "slot");
        Team team = main.registerNewTeam("red");
        team.setPrefix(ChatColor.RED.toString());
        team.addEntry("Bob");
        same(main.getEntryTeam("Bob").getName(), "red", "team");
        team.unregister();
        goal.unregister();
        same(main.getObjective("kills"), null, "gone");
        Scoreboard own = Bukkit.getScoreboardManager().getNewScoreboard();
        own.registerNewObjective("mine", "dummy");
        same(main.getObjective("mine"), null, "apart");
    }

    private void border() {
        WorldBorder border = world.getWorldBorder();
        border.setCenter(1, 2);
        border.setSize(5000);
        same(border.getSize(), 5000.0, "size");
        same(border.getCenter().getBlockZ(), 2, "center");
        border.reset();
    }

    private void bans() {
        BanList bans = Bukkit.getBanList(BanList.Type.IP);
        Date end = new Date(System.currentTimeMillis() + 60000);
        bans.addBan("9.9.9.9", "why", end, "Probe");
        yes(bans.isBanned("9.9.9.9"), "banned");
        same(bans.getBanEntry("9.9.9.9").getReason(), "why", "reason");
        yes(Math.abs(bans.getBanEntry("9.9.9.9").getExpiration().getTime() - end.getTime()) < 1000, "end");
        bans.pardon("9.9.9.9");
        yes(!bans.isBanned("9.9.9.9"), "pardoned");
    }

    private void weather() {
        world.setStorm(true);
        yes(world.hasStorm(), "storm");
        world.setStorm(false);
        yes(world.setGameRuleValue("keepInventory", "true"), "rule");
        same(world.getGameRuleValue("keepInventory"), "true", "rule value");
        world.setGameRuleValue("keepInventory", "false");
        world.strikeLightningEffect(spot(60, 60));
        world.setDifficulty(org.bukkit.Difficulty.HARD);
        same(world.getDifficulty(), org.bukkit.Difficulty.HARD, "difficulty");
    }

    private void explosions() {
        at(70, 5, 40).setType(Material.DIRT);
        yes(world.createExplosion(70.5, 5.5, 40.5, 2, false, true), "explosion");
        same(at(70, 5, 40).getType(), Material.AIR, "blown up");
        same(at(60, 3, 40).getType(), Material.GRASS, "ground");
        yes(world.generateTree(new Location(world, 60, 4, 40), TreeType.BIRCH), "tree");
        same(at(60, 5, 40).getType(), Material.LOG, "trunk");
    }

    private void chunks() {
        yes(world.getChunkAt(0, 0).isLoaded(), "loaded");
        yes(world.getLoadedChunks().length > 10, "list");
        yes(world.loadChunk(40, 40, true), "load");
        same(world.getChunkAt(40, 40).getBlock(1, 0, 1).getType(), Material.BEDROCK, "block");
        same(world.getChunkAt(40, 40).getChunkSnapshot().getBlockTypeId(1, 0, 1), 7, "snapshot");
        yes(world.unloadChunk(40, 40), "unload");
        yes(!world.isChunkLoaded(40, 40), "gone");
    }

    private void maps() {
        org.bukkit.map.MapView map = Bukkit.createMap(world);
        map.setCenterX(64);
        same(Bukkit.getMap(map.getId()).getCenterX(), 64, "map");
    }

    private void commands() {
        yes(Bukkit.dispatchCommand(Bukkit.getConsoleSender(), "time set 1000"), "own command");
        same(world.getTime(), 1000L, "time");
        yes(!Bukkit.dispatchCommand(Bukkit.getConsoleSender(), "nosuchthing"), "unknown");
        yes(Bukkit.getPluginCommand("probe") != null, "plugin command");
    }

    private void metadata() {
        Block block = at(1, 1, 1);
        block.setMetadata("mark", new FixedMetadataValue(plugin, 5));
        same(at(1, 1, 1).getMetadata("mark").get(0).asInt(), 5, "block mark");
        block.removeMetadata("mark", plugin);
        yes(!at(1, 1, 1).hasMetadata("mark"), "removed");
    }

    private void tasks() throws Exception {
        String here = Bukkit.getScheduler().runTaskAsynchronously(plugin, () -> later()).isSync() ? "sync" : "async";
        same(here, "async", "kind");
        Bukkit.getScheduler().runTaskLater(plugin, () -> say("probe ok later task"), 5);
        yes(Bukkit.getScheduler().getPendingTasks().size() > 0, "pending");
    }

    private void later() {
        try {
            int total = Bukkit.getScheduler().callSyncMethod(plugin, () -> world.getMaxHeight()).get(5, TimeUnit.SECONDS);
            say("probe ok async task " + total);
        }
        catch(Exception problem) {
            say("probe FAIL async task: " + problem);
        }
    }

    private void offline() {
        OfflinePlayer player = Bukkit.getOfflinePlayer("NeverSeen");
        yes(!player.isOnline() && !player.hasPlayedBefore(), "unknown player");
        player.setOp(true);
        yes(player.isOp(), "op");
        List<OfflinePlayer> all = java.util.Arrays.asList(Bukkit.getOfflinePlayers());
        yes(all != null, "list");
        player.setOp(false);
    }
}
