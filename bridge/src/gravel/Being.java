package gravel;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.stream.Collectors;
import org.bukkit.Bukkit;
import org.bukkit.EntityEffect;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.Rotation;
import org.bukkit.Server;
import org.bukkit.World;
import org.bukkit.block.Block;
import org.bukkit.entity.AnimalTamer;
import org.bukkit.entity.Arrow;
import org.bukkit.entity.Egg;
import org.bukkit.entity.Entity;
import org.bukkit.entity.EntityType;
import org.bukkit.entity.LivingEntity;
import org.bukkit.entity.Player;
import org.bukkit.entity.Projectile;
import org.bukkit.entity.Snowball;
import org.bukkit.event.entity.EntityDamageEvent;
import org.bukkit.event.player.PlayerTeleportEvent.TeleportCause;
import org.bukkit.inventory.EntityEquipment;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.meta.FireworkMeta;
import org.bukkit.metadata.MetadataValue;
import org.bukkit.permissions.PermissibleBase;
import org.bukkit.permissions.Permission;
import org.bukkit.permissions.PermissionAttachment;
import org.bukkit.permissions.PermissionAttachmentInfo;
import org.bukkit.permissions.ServerOperator;
import org.bukkit.plugin.Plugin;
import org.bukkit.potion.PotionEffect;
import org.bukkit.potion.PotionEffectType;
import org.bukkit.projectiles.ProjectileSource;
import org.bukkit.util.BlockIterator;
import org.bukkit.util.Vector;

public class Being implements ServerOperator {
    final int id;
    final EntityType type;
    Entity self;
    private final Location bolt;
    private final UUID uuid;
    private EntityDamageEvent lastDamage;
    private PermissibleBase permissions;

    Being(int id, EntityType type) {
        this.id = id;
        this.type = type;
        bolt = null;
        uuid = UUID.fromString(get("uuid"));
    }

    Being(Location bolt) {
        id = -1;
        type = EntityType.LIGHTNING;
        uuid = UUID.randomUUID();
        this.bolt = bolt;
    }

    <T> T get(String key) {
        return Host.call("entity.get", id, key);
    }

    int number(String key) {
        return Nbt.number(get(key), 0);
    }

    boolean flag(String key) {
        return Nbt.flag(get(key));
    }

    double decimal(String key) {
        Object ret = get(key);

        return ret == null ? 0 : ((Number) ret).doubleValue();
    }

    void set(String key, Object value) {
        Host.post("entity.set", id, key, value);
    }

    Map<String, Object> tag() {
        return Nbt.map(Host.call("entity.tag", id));
    }

    public Location getLocation() {
        return bolt == null ? Realm.locationFrom(get("place")) : bolt.clone();
    }

    public Location getLocation(Location into) {
        return Realm.fill(into, getLocation());
    }

    public void setVelocity(Vector speed) {
        set("motion", Arrays.asList(speed.getX(), speed.getY(), speed.getZ()));
    }

    public Vector getVelocity() {
        List<Double> speed = get("motion");

        return speed == null ? new Vector() : new Vector(speed.get(0), speed.get(1), speed.get(2));
    }

    public boolean isOnGround() {
        return flag("on_ground");
    }

    public World getWorld() {
        return bolt == null ? Realm.of(number("dimension")) : bolt.getWorld();
    }

    public boolean teleport(Location to) {
        return teleport(to, TeleportCause.PLUGIN);
    }

    public boolean teleport(Location to, TeleportCause cause) {
        return Host.flag("entity.teleport", id, Realm.write(to), cause.name());
    }

    public boolean teleport(Entity to) {
        return teleport(to.getLocation());
    }

    public boolean teleport(Entity to, TeleportCause cause) {
        return teleport(to.getLocation(), cause);
    }

    public List<Entity> getNearbyEntities(double x, double y, double z) {
        List<Entity> ret = Beings.near(getLocation(), x, y, z);
        ret.removeIf(other -> other.getEntityId() == id);

        return ret;
    }

    public int getEntityId() {
        return id;
    }

    public int getFireTicks() {
        return number("fire");
    }

    public int getMaxFireTicks() {
        return 1;
    }

    public void setFireTicks(int ticks) {
        set("fire", ticks);
    }

    public void remove() {
        Host.post("entity.remove", id);
    }

    public boolean isDead() {
        return bolt == null && !flag("alive");
    }

    public boolean isValid() {
        return bolt != null || flag("alive");
    }

    public Server getServer() {
        return Bukkit.getServer();
    }

    private static Entity optional(Object other) {
        return other == null ? null : Beings.of((Integer) other);
    }

    public Entity getPassenger() {
        return optional(get("rider"));
    }

    public boolean setPassenger(Entity rider) {
        eject();

        return Host.flag("entity.mount", rider.getEntityId(), id);
    }

    public boolean isEmpty() {
        return getPassenger() == null;
    }

    public boolean eject() {
        Object rider = get("rider");
        if(rider != null) {
            Host.post("entity.dismount", rider);
        }

        return rider != null;
    }

    public float getFallDistance() {
        return (float) decimal("fall");
    }

    public void setFallDistance(float distance) {
        set("fall", distance);
    }

    public void setLastDamageCause(EntityDamageEvent event) {
        lastDamage = event;
    }

    public EntityDamageEvent getLastDamageCause() {
        return lastDamage;
    }

    public UUID getUniqueId() {
        return uuid;
    }

    public int getTicksLived() {
        return number("age");
    }

    public void setTicksLived(int ticks) {
        set("age", ticks);
    }

    public void playEffect(EntityEffect effect) {
        Host.post("entity.status", id, (int) effect.getData());
    }

    public EntityType getType() {
        return type;
    }

    public boolean isInsideVehicle() {
        return getVehicle() != null;
    }

    public boolean leaveVehicle() {
        boolean ret = isInsideVehicle();
        Host.post("entity.dismount", id);

        return ret;
    }

    public Entity getVehicle() {
        return optional(get("vehicle"));
    }

    public void setCustomName(String name) {
        set("name", name == null || name.isEmpty() ? null : name);
    }

    public String getCustomName() {
        return get("name");
    }

    public void setCustomNameVisible(boolean visible) {
        set("name_shown", visible);
    }

    public boolean isCustomNameVisible() {
        return flag("name_shown");
    }

    public Entity.Spigot spigot() {
        return new Entity.Spigot() {
            @Override
            public boolean isInvulnerable() {
                return flag("invulnerable");
            }
        };
    }

    public void setMetadata(String key, MetadataValue value) {
        Marks.ENTITIES.setMetadata(this, key, value);
    }

    public List<MetadataValue> getMetadata(String key) {
        return Marks.ENTITIES.of(this, key);
    }

    public boolean hasMetadata(String key) {
        return Marks.ENTITIES.hasMetadata(this, key);
    }

    public void removeMetadata(String key, Plugin plugin) {
        Marks.ENTITIES.removeMetadata(this, key, plugin);
    }

    public void sendMessage(String message) {
    }

    public void sendMessage(String[] messages) {
        Arrays.stream(messages).forEach(this::sendMessage);
    }

    public String getName() {
        String name = getCustomName();

        return name == null ? type.getName() : name;
    }

    PermissibleBase permissions() {
        if(permissions == null) {
            permissions = new PermissibleBase(this);
        }

        return permissions;
    }

    @Override
    public boolean isOp() {
        return false;
    }

    @Override
    public void setOp(boolean operator) {
        throw new UnsupportedOperationException("Only players can be operators");
    }

    public boolean isPermissionSet(String name) {
        return permissions().isPermissionSet(name);
    }

    public boolean isPermissionSet(Permission permission) {
        return permissions().isPermissionSet(permission);
    }

    public boolean hasPermission(String name) {
        return permissions().hasPermission(name);
    }

    public boolean hasPermission(Permission permission) {
        return permissions().hasPermission(permission);
    }

    public PermissionAttachment addAttachment(Plugin plugin, String name, boolean value) {
        return permissions().addAttachment(plugin, name, value);
    }

    public PermissionAttachment addAttachment(Plugin plugin) {
        return permissions().addAttachment(plugin);
    }

    public PermissionAttachment addAttachment(Plugin plugin, String name, boolean value, int ticks) {
        return permissions().addAttachment(plugin, name, value, ticks);
    }

    public PermissionAttachment addAttachment(Plugin plugin, int ticks) {
        return permissions().addAttachment(plugin, ticks);
    }

    public void removeAttachment(PermissionAttachment attachment) {
        permissions().removeAttachment(attachment);
    }

    public void recalculatePermissions() {
        permissions().recalculatePermissions();
    }

    public Set<PermissionAttachmentInfo> getEffectivePermissions() {
        return permissions().getEffectivePermissions();
    }

    public void damage(double amount) {
        damage(amount, null);
    }

    public void damage(double amount, Entity source) {
        Host.post("entity.hurt", id, amount, source == null ? null : source.getEntityId());
    }

    public void _INVALID_damage(int amount) {
        damage(amount);
    }

    public void _INVALID_damage(int amount, Entity source) {
        damage(amount, source);
    }

    public double getHealth() {
        return Math.max(decimal("health"), 0);
    }

    public int _INVALID_getHealth() {
        return (int) Math.ceil(getHealth());
    }

    public void setHealth(double health) {
        if(health < 0 || health > getMaxHealth()) {
            throw new IllegalArgumentException("Health must be between 0 and " + getMaxHealth());
        }

        set("health", health);
    }

    public void _INVALID_setHealth(int health) {
        setHealth(health);
    }

    public double getMaxHealth() {
        return decimal("max_health");
    }

    public int _INVALID_getMaxHealth() {
        return (int) Math.ceil(getMaxHealth());
    }

    public void setMaxHealth(double health) {
        set("max_health", health);
    }

    public void _INVALID_setMaxHealth(int health) {
        setMaxHealth(health);
    }

    public void resetMaxHealth() {
        set("max_health", null);
    }

    public double getEyeHeight() {
        return decimal("eyes");
    }

    public double getEyeHeight(boolean ignoreSneaking) {
        return getEyeHeight();
    }

    public Location getEyeLocation() {
        return getLocation().add(0, getEyeHeight(), 0);
    }

    private static Set<Material> materials(HashSet<Byte> ids) {
        if(ids == null) {
            return null;
        }

        return ids.stream().map(id -> Material.getMaterial(id & 255)).collect(Collectors.toSet());
    }

    private List<Block> sight(Set<Material> clear, int distance, int most) {
        List<Block> ret = new ArrayList<>();
        BlockIterator line = new BlockIterator(getWorld(), getEyeLocation().toVector(), getEyeLocation().getDirection(), 0, Math.min(distance, 120));
        while(line.hasNext()) {
            Block block = line.next();
            ret.add(block);
            if(most != 0 && ret.size() > most) {
                ret.remove(0);
            }

            boolean open = clear == null ? block.getType() == Material.AIR : clear.contains(block.getType());
            if(!open) {
                break;
            }
        }

        return ret;
    }

    public List<Block> getLineOfSight(HashSet<Byte> clear, int distance) {
        return sight(materials(clear), distance, 0);
    }

    public List<Block> getLineOfSight(Set<Material> clear, int distance) {
        return sight(clear, distance, 0);
    }

    public Block getTargetBlock(HashSet<Byte> clear, int distance) {
        return sight(materials(clear), distance, 1).get(0);
    }

    public Block getTargetBlock(Set<Material> clear, int distance) {
        return sight(clear, distance, 1).get(0);
    }

    public List<Block> getLastTwoTargetBlocks(HashSet<Byte> clear, int distance) {
        return sight(materials(clear), distance, 2);
    }

    public List<Block> getLastTwoTargetBlocks(Set<Material> clear, int distance) {
        return sight(clear, distance, 2);
    }

    public Egg throwEgg() {
        return launchProjectile(Egg.class);
    }

    public Snowball throwSnowball() {
        return launchProjectile(Snowball.class);
    }

    public Arrow shootArrow() {
        return launchProjectile(Arrow.class);
    }

    public <T extends Projectile> T launchProjectile(Class<? extends T> kind) {
        return launchProjectile(kind, null);
    }

    public <T extends Projectile> T launchProjectile(Class<? extends T> kind, Vector speed) {
        Vector way = speed == null ? getEyeLocation().getDirection().multiply(kind == Arrow.class ? 3 : 1.5) : speed;
        List<Double> motion = Arrays.asList(way.getX(), way.getY(), way.getZ());
        int made = Host.number("entity.launch", id, Beings.nameOf(kind), motion);

        return kind.cast(Beings.of(made));
    }

    public int getRemainingAir() {
        return number("air");
    }

    public void setRemainingAir(int ticks) {
        set("air", ticks);
    }

    public int getMaximumAir() {
        return 300;
    }

    public void setMaximumAir(int ticks) {
    }

    public int getMaximumNoDamageTicks() {
        return 20;
    }

    public void setMaximumNoDamageTicks(int ticks) {
        set("resistant_max", ticks);
    }

    public double getLastDamage() {
        return decimal("last_damage");
    }

    public int _INVALID_getLastDamage() {
        return (int) Math.ceil(getLastDamage());
    }

    public void setLastDamage(double damage) {
        set("last_damage", damage);
    }

    public void _INVALID_setLastDamage(int damage) {
        setLastDamage(damage);
    }

    public int getNoDamageTicks() {
        return number("resistant");
    }

    public void setNoDamageTicks(int ticks) {
        set("resistant", ticks);
    }

    public Player getKiller() {
        Entity killer = optional(get("attacker"));

        return killer instanceof Player ? (Player) killer : null;
    }

    public boolean addPotionEffect(PotionEffect effect) {
        return addPotionEffect(effect, false);
    }

    public boolean addPotionEffect(PotionEffect effect, boolean force) {
        if(hasPotionEffect(effect.getType()) && !force) {
            return false;
        }

        if(force) {
            removePotionEffect(effect.getType());
        }

        Host.post("entity.effect", id, Metas.writeEffect(effect));

        return true;
    }

    public boolean addPotionEffects(Collection<PotionEffect> effects) {
        boolean ret = true;
        for(PotionEffect effect : effects) {
            ret &= addPotionEffect(effect);
        }

        return ret;
    }

    public boolean hasPotionEffect(PotionEffectType kind) {
        return getActivePotionEffects().stream().anyMatch(effect -> effect.getType().equals(kind));
    }

    public void removePotionEffect(PotionEffectType kind) {
        Host.post("entity.uneffect", id, kind.getId());
    }

    public Collection<PotionEffect> getActivePotionEffects() {
        return Metas.readEffects(get("effects"));
    }

    public boolean hasLineOfSight(Entity other) {
        return Host.flag("entity.sees", id, other.getEntityId());
    }

    public boolean getRemoveWhenFarAway() {
        return !flag("persistent");
    }

    public void setRemoveWhenFarAway(boolean remove) {
        set("persistent", !remove);
    }

    public EntityEquipment getEquipment() {
        return new Outfit(this);
    }

    public void setCanPickupItems(boolean pickup) {
        set("loots", pickup);
    }

    public boolean getCanPickupItems() {
        return flag("loots");
    }

    public boolean isLeashed() {
        return get("leash") != null;
    }

    public Entity getLeashHolder() {
        if(!isLeashed()) {
            throw new IllegalStateException("Entity not leashed");
        }

        return optional(get("leash"));
    }

    public boolean setLeashHolder(Entity holder) {
        set("leash", holder == null ? null : holder.getEntityId());

        return true;
    }

    public void setTarget(LivingEntity target) {
        set("target", target == null ? null : target.getEntityId());
    }

    public LivingEntity getTarget() {
        Entity ret = optional(get("target"));

        return ret instanceof LivingEntity ? (LivingEntity) ret : null;
    }

    public boolean isTamed() {
        return flag("tame");
    }

    public void setTamed(boolean tame) {
        set("tame", tame);
    }

    public AnimalTamer getOwner() {
        String owner = get("owner");

        return owner == null ? null : Bukkit.getOfflinePlayer(UUID.fromString(owner));
    }

    public void setOwner(AnimalTamer owner) {
        set("owner", owner == null ? null : owner.getUniqueId().toString());
    }

    public ItemStack getItemStack() {
        return Items.read(get("item"));
    }

    public void setItemStack(ItemStack stack) {
        set("item", Items.write(stack));
    }

    public ItemStack getItem() {
        ItemStack ret = getItemStack();

        return ret == null ? new ItemStack(Material.AIR) : ret;
    }

    public void setItem(ItemStack stack) {
        setItemStack(stack);
    }

    public Rotation getRotation() {
        return Rotation.values()[number("turn") & 7];
    }

    public void setRotation(Rotation rotation) {
        set("turn", rotation.ordinal());
    }

    public Collection<PotionEffect> getEffects() {
        return Metas.readEffects(Host.call("kinds.potion", (int) getItem().getDurability()));
    }

    public FireworkMeta getFireworkMeta() {
        return (FireworkMeta) getItem().getItemMeta();
    }

    public void setFireworkMeta(FireworkMeta meta) {
        ItemStack stack = new ItemStack(Material.FIREWORK);
        stack.setItemMeta(meta);
        setItemStack(stack);
    }

    public void detonate() {
        set("detonate", true);
    }

    public ProjectileSource getShooter() {
        Entity ret = optional(get("shooter"));

        return ret instanceof ProjectileSource ? (ProjectileSource) ret : null;
    }

    public void setShooter(ProjectileSource shooter) {
        set("shooter", shooter instanceof Entity ? ((Entity) shooter).getEntityId() : null);
    }

    public LivingEntity _INVALID_getShooter() {
        return (LivingEntity) getShooter();
    }

    public void _INVALID_setShooter(LivingEntity shooter) {
        setShooter(shooter);
    }

    public boolean doesBounce() {
        return false;
    }

    public void setBounce(boolean bounce) {
    }

    public int getKnockbackStrength() {
        return number("punch");
    }

    public void setKnockbackStrength(int strength) {
        set("punch", strength);
    }

    public Entity getSource() {
        return optional(get("shooter"));
    }

    public float getYield() {
        return (float) decimal("power");
    }

    public void setYield(float power) {
        set("power", power);
    }

    public boolean isIncendiary() {
        return type == EntityType.FIREBALL || type == EntityType.SMALL_FIREBALL;
    }

    public void setIsIncendiary(boolean fire) {
    }

    public Vector getDirection() {
        return getVelocity();
    }

    public void setDirection(Vector direction) {
        setVelocity(direction);
    }

    public boolean isEffect() {
        return true;
    }

    public Inventory getInventory() {
        return Box.of(org.bukkit.event.inventory.InventoryType.CHEST, Box.ENTITY, id);
    }

    public ItemStack getItemInHand() {
        return getEquipment().getItemInHand();
    }

    public void setItemInHand(ItemStack stack) {
        getEquipment().setItemInHand(stack);
    }

    public ItemStack getHelmet() {
        return getEquipment().getHelmet();
    }

    public void setHelmet(ItemStack stack) {
        getEquipment().setHelmet(stack);
    }

    public ItemStack getChestplate() {
        return getEquipment().getChestplate();
    }

    public void setChestplate(ItemStack stack) {
        getEquipment().setChestplate(stack);
    }

    public ItemStack getLeggings() {
        return getEquipment().getLeggings();
    }

    public void setLeggings(ItemStack stack) {
        getEquipment().setLeggings(stack);
    }

    public ItemStack getBoots() {
        return getEquipment().getBoots();
    }

    public void setBoots(ItemStack stack) {
        getEquipment().setBoots(stack);
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Entity && ((Entity) other).getEntityId() == id && ((Entity) other).getUniqueId().equals(uuid);
    }

    @Override
    public int hashCode() {
        return uuid.hashCode();
    }

    @Override
    public String toString() {
        return "Craft" + type.getName();
    }
}
