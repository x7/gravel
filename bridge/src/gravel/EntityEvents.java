package gravel;

import com.google.common.base.Function;
import com.google.common.base.Functions;
import java.util.ArrayList;
import java.util.EnumMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.bukkit.block.Block;
import org.bukkit.entity.Creeper;
import org.bukkit.entity.Entity;
import org.bukkit.entity.Firework;
import org.bukkit.entity.Hanging;
import org.bukkit.entity.HumanEntity;
import org.bukkit.entity.Horse;
import org.bukkit.entity.Item;
import org.bukkit.entity.LivingEntity;
import org.bukkit.entity.Painting;
import org.bukkit.entity.Pig;
import org.bukkit.entity.PigZombie;
import org.bukkit.entity.Projectile;
import org.bukkit.entity.Sheep;
import org.bukkit.entity.Slime;
import org.bukkit.entity.ThrownExpBottle;
import org.bukkit.entity.ThrownPotion;
import org.bukkit.entity.Vehicle;
import org.bukkit.event.entity.CreatureSpawnEvent;
import org.bukkit.event.entity.CreeperPowerEvent;
import org.bukkit.event.entity.EntityBreakDoorEvent;
import org.bukkit.event.entity.EntityChangeBlockEvent;
import org.bukkit.event.entity.EntityCombustByBlockEvent;
import org.bukkit.event.entity.EntityCombustByEntityEvent;
import org.bukkit.event.entity.EntityCombustEvent;
import org.bukkit.event.entity.EntityDamageByBlockEvent;
import org.bukkit.event.entity.EntityDamageByEntityEvent;
import org.bukkit.event.entity.EntityDamageEvent;
import org.bukkit.event.entity.EntityDamageEvent.DamageModifier;
import org.bukkit.event.entity.EntityDeathEvent;
import org.bukkit.event.entity.EntityExplodeEvent;
import org.bukkit.event.entity.EntityInteractEvent;
import org.bukkit.event.entity.EntityPortalEnterEvent;
import org.bukkit.event.entity.EntityPortalEvent;
import org.bukkit.event.entity.EntityRegainHealthEvent;
import org.bukkit.event.entity.EntityShootBowEvent;
import org.bukkit.event.entity.EntityTameEvent;
import org.bukkit.event.entity.EntityTargetEvent;
import org.bukkit.event.entity.EntityTargetLivingEntityEvent;
import org.bukkit.event.entity.EntityTeleportEvent;
import org.bukkit.event.entity.ExpBottleEvent;
import org.bukkit.event.entity.ExplosionPrimeEvent;
import org.bukkit.event.entity.FireworkExplodeEvent;
import org.bukkit.event.entity.HorseJumpEvent;
import org.bukkit.event.entity.ItemDespawnEvent;
import org.bukkit.event.entity.ItemMergeEvent;
import org.bukkit.event.entity.ItemSpawnEvent;
import org.bukkit.event.entity.PigZapEvent;
import org.bukkit.event.entity.PlayerDeathEvent;
import org.bukkit.event.entity.PotionSplashEvent;
import org.bukkit.event.entity.ProjectileHitEvent;
import org.bukkit.event.entity.ProjectileLaunchEvent;
import org.bukkit.event.entity.SheepRegrowWoolEvent;
import org.bukkit.event.entity.SlimeSplitEvent;
import org.bukkit.event.hanging.HangingBreakByEntityEvent;
import org.bukkit.event.hanging.HangingBreakEvent;
import org.bukkit.event.hanging.HangingPlaceEvent;
import org.bukkit.event.painting.PaintingBreakByEntityEvent;
import org.bukkit.event.painting.PaintingBreakEvent;
import org.bukkit.event.painting.PaintingPlaceEvent;
import org.bukkit.event.vehicle.VehicleCreateEvent;
import org.bukkit.event.vehicle.VehicleDamageEvent;
import org.bukkit.event.vehicle.VehicleDestroyEvent;
import org.bukkit.event.vehicle.VehicleEnterEvent;
import org.bukkit.event.vehicle.VehicleExitEvent;
import org.bukkit.event.vehicle.VehicleMoveEvent;
import org.spigotmc.event.entity.EntityDismountEvent;
import org.spigotmc.event.entity.EntityMountEvent;

final class EntityEvents {
    private static final DamageModifier[] PARTS = DamageModifier.values();

    private EntityEvents() {
    }

    static void register() {
        spawns();
        fights();
        changes();
        vehicles();
        hangings();
    }

    private static void spawns() {
        Events.add("spawn", CreatureSpawnEvent.class,
            args -> new CreatureSpawnEvent(args.living(0), CreatureSpawnEvent.SpawnReason.valueOf(args.text(1))));
        Events.add("item_spawn", ItemSpawnEvent.class, args -> new ItemSpawnEvent((Item) args.entity(0)));
        Events.add("item_despawn", ItemDespawnEvent.class,
            args -> new ItemDespawnEvent((Item) args.entity(0), args.entity(0).getLocation()));
        Events.add("item_merge", ItemMergeEvent.class, args -> new ItemMergeEvent((Item) args.entity(0), (Item) args.entity(1)));
        Events.add("launch", ProjectileLaunchEvent.class, args -> new ProjectileLaunchEvent(args.entity(0)));
        Events.add("projectile_hit", ProjectileHitEvent.class, args -> new ProjectileHitEvent((Projectile) args.entity(0)));
        Events.add("bow", EntityShootBowEvent.class, args -> new EntityShootBowEvent(args.living(0), args.item(1), (Projectile) args.entity(2),
            (float) args.decimal(3)), event -> Events.unless(event, event.getProjectile() == null ? true : event.getProjectile().getEntityId()));
        Events.raw("splash", EntityEvents::splash, PotionSplashEvent.class);
        Events.add("bottle", ExpBottleEvent.class, args -> new ExpBottleEvent((ThrownExpBottle) args.entity(0), args.number(1)),
            ExpBottleEvent::getExperience);
        Events.add("rocket", FireworkExplodeEvent.class, args -> new FireworkExplodeEvent((Firework) args.entity(0)));
        Events.add("slime", SlimeSplitEvent.class, args -> new SlimeSplitEvent((Slime) args.entity(0), args.number(1)),
            event -> event.isCancelled() ? 0 : event.getCount());
    }

    private static void fights() {
        Events.raw("hurt", EntityEvents::hurt, EntityDamageEvent.class);
        Events.add("death", EntityDeathEvent.class, args -> new EntityDeathEvent(args.living(0), Items.readList(args.get(1)), args.number(2)),
            event -> Events.reply("drops", Items.writeList(event.getDrops()), "experience", event.getDroppedExp()));
        Events.raw("player_death", EntityEvents::died, EntityDeathEvent.class);
        Events.add("heal", EntityRegainHealthEvent.class, args -> new EntityRegainHealthEvent(args.entity(0), args.decimal(1),
            EntityRegainHealthEvent.RegainReason.valueOf(args.text(2))), event -> Events.unless(event, event.getAmount()));
        Events.raw("target", EntityEvents::target, EntityTargetEvent.class);
        Events.raw("combust", EntityEvents::combust, EntityCombustEvent.class);
        Events.add("prime", ExplosionPrimeEvent.class, args -> new ExplosionPrimeEvent(args.entity(0), (float) args.decimal(1), args.flag(2)),
            event -> Events.unless(event, Events.reply("power", event.getRadius(), "fire", event.getFire())));
        Events.add("explode", EntityExplodeEvent.class, args -> new EntityExplodeEvent(args.entity(0), args.location(1),
            Events.blocks((int[]) args.get(2)), (float) args.decimal(3)),
            event -> Events.unless(event, Events.reply("blocks", Events.write(event.blockList()), "yield", event.getYield())));
    }

    private static void changes() {
        Events.add("change_block", EntityChangeBlockEvent.class, args -> new EntityChangeBlockEvent(args.entity(0), args.block(1),
            Events.material(args.number(2) >> 4), (byte) (args.number(2) & 15)));
        Events.add("break_door", EntityBreakDoorEvent.class, args -> new EntityBreakDoorEvent(args.living(0), args.block(1)));
        Events.add("press", EntityInteractEvent.class, args -> new EntityInteractEvent(args.entity(0), args.block(1)));
        Events.add("tame", EntityTameEvent.class, args -> new EntityTameEvent(args.living(0), (HumanEntity) args.entity(1)));
        Events.add("entity_teleport", EntityTeleportEvent.class,
            args -> new EntityTeleportEvent(args.entity(0), args.location(1), args.location(2)),
            event -> Events.unless(event, Realm.write(event.getTo())));
        Events.add("portal_enter", EntityPortalEnterEvent.class, args -> new EntityPortalEnterEvent(args.entity(0), args.location(1)));
        Events.add("entity_portal", EntityPortalEvent.class,
            args -> new EntityPortalEvent(args.entity(0), args.location(1), args.location(2), Portals.AGENT));
        Events.add("creeper_power", CreeperPowerEvent.class,
            args -> new CreeperPowerEvent((Creeper) args.entity(0), CreeperPowerEvent.PowerCause.LIGHTNING));
        Events.add("pig_zap", PigZapEvent.class, args -> new PigZapEvent((Pig) args.entity(0), null, (PigZombie) args.entity(1)));
        Events.add("regrow", SheepRegrowWoolEvent.class, args -> new SheepRegrowWoolEvent((Sheep) args.entity(0)));
        Events.add("horse_jump", HorseJumpEvent.class, args -> new HorseJumpEvent((Horse) args.entity(0), (float) args.decimal(1)),
            event -> Events.unless(event, event.getPower()));
        Events.add("mount", EntityMountEvent.class, args -> new EntityMountEvent(args.entity(0), args.entity(1)));
        Events.add("dismount", EntityDismountEvent.class, args -> new EntityDismountEvent(args.entity(0), args.entity(1)));
    }

    private static void vehicles() {
        Events.add("vehicle_create", VehicleCreateEvent.class, args -> new VehicleCreateEvent((Vehicle) args.entity(0)));
        Events.add("vehicle_damage", VehicleDamageEvent.class,
            args -> new VehicleDamageEvent((Vehicle) args.entity(0), args.entity(1), args.decimal(2)),
            event -> Events.unless(event, event.getDamage()));
        Events.add("vehicle_destroy", VehicleDestroyEvent.class, args -> new VehicleDestroyEvent((Vehicle) args.entity(0), args.entity(1)));
        Events.add("vehicle_enter", VehicleEnterEvent.class, args -> new VehicleEnterEvent((Vehicle) args.entity(0), args.entity(1)));
        Events.add("vehicle_exit", VehicleExitEvent.class, args -> new VehicleExitEvent((Vehicle) args.entity(0), args.living(1)));
        Events.add("vehicle_move", VehicleMoveEvent.class,
            args -> new VehicleMoveEvent((Vehicle) args.entity(0), args.location(1), args.location(2)));
    }

    private static void hangings() {
        Events.raw("hang", EntityEvents::hang, HangingPlaceEvent.class, PaintingPlaceEvent.class);
        Events.raw("unhang", EntityEvents::unhang, HangingBreakEvent.class, PaintingBreakEvent.class);
    }

    private static Object hang(Args args) {
        Hanging hanging = (Hanging) args.entity(0);
        HangingPlaceEvent event = new HangingPlaceEvent(hanging, args.person(1), args.block(2), Cell.side(args.number(3)));
        if(hanging instanceof Painting) {
            PaintingPlaceEvent old = new PaintingPlaceEvent((Painting) hanging, args.person(1), args.block(2), Cell.side(args.number(3)));
            event.setCancelled(Events.fire(old).isCancelled());
        }

        return Events.cancelled(Events.fire(event));
    }

    private static Object unhang(Args args) {
        Hanging hanging = (Hanging) args.entity(0);
        Entity remover = args.entity(2);
        HangingBreakEvent.RemoveCause cause = HangingBreakEvent.RemoveCause.valueOf(args.text(1));
        HangingBreakEvent event = remover == null ? new HangingBreakEvent(hanging, cause) : new HangingBreakByEntityEvent(hanging, remover);
        if(hanging instanceof Painting && remover != null) {
            event.setCancelled(Events.fire(new PaintingBreakByEntityEvent((Painting) hanging, remover)).isCancelled());
        }

        return Events.cancelled(Events.fire(event));
    }

    private static Function<Double, Double> part(int index, List<Double> amounts) {
        double before = amounts.subList(0, index).stream().mapToDouble(Double::doubleValue).sum();
        double own = amounts.get(index);
        if(own == 0 || before == 0) {
            return damage -> 0.0;
        }

        return PARTS[index] == DamageModifier.ABSORPTION ? damage -> -Math.min(damage, -own) : damage -> damage * own / before;
    }

    private static Object hurt(Args args) {
        Entity entity = args.entity(0);
        EntityDamageEvent.DamageCause cause = EntityDamageEvent.DamageCause.valueOf(args.text(1));
        List<Double> amounts = args.list(2);
        Map<DamageModifier, Double> parts = new EnumMap<>(DamageModifier.class);
        Map<DamageModifier, Function<? super Double, Double>> changes = new EnumMap<>(DamageModifier.class);
        for(int idx = 0; idx < amounts.size(); idx++) {
            parts.put(PARTS[idx], amounts.get(idx));
            changes.put(PARTS[idx], idx == 0 ? Functions.constant(-0.0) : part(idx, amounts));
        }

        EntityDamageEvent event = make(entity, args.entity(3), args.block(4), cause, parts, changes);
        entity.setLastDamageCause(event);
        Events.fire(event);
        if(event.isCancelled()) {
            return true;
        }

        List<Double> ret = new ArrayList<>();
        for(DamageModifier part : PARTS) {
            ret.add(event.getDamage(part));
        }

        return ret;
    }

    private static EntityDamageEvent make(Entity entity, Entity attacker, Block block, EntityDamageEvent.DamageCause cause,
        Map<DamageModifier, Double> parts, Map<DamageModifier, Function<? super Double, Double>> changes) {
        if(attacker != null) {
            return new EntityDamageByEntityEvent(attacker, entity, cause, parts, changes);
        }

        boolean byBlock = block != null || cause == EntityDamageEvent.DamageCause.VOID || cause == EntityDamageEvent.DamageCause.CONTACT;

        return byBlock ? new EntityDamageByBlockEvent(block, entity, cause, parts, changes) : new EntityDamageEvent(entity, cause, parts, changes);
    }

    private static Object died(Args args) {
        PlayerDeathEvent event = new PlayerDeathEvent(args.person(0), Items.readList(args.get(1)), args.number(2), 0, args.text(3));
        event.setKeepInventory(args.flag(4));
        event.setKeepLevel(args.flag(4));
        Events.fire(event);

        return Events.reply("drops", Items.writeList(event.getDrops()), "experience", event.getDroppedExp(), "message", event.getDeathMessage(),
            "keep_items", event.getKeepInventory(), "keep_level", event.getKeepLevel(), "level", event.getNewLevel(), "new_experience",
            event.getNewExp());
    }

    private static Object target(Args args) {
        Entity wanted = args.entity(1);
        EntityTargetEvent.TargetReason reason = EntityTargetEvent.TargetReason.valueOf(args.text(2));
        EntityTargetEvent event = wanted == null || wanted instanceof LivingEntity
            ? new EntityTargetLivingEntityEvent(args.entity(0), (LivingEntity) wanted, reason) : new EntityTargetEvent(args.entity(0), wanted, reason);
        Events.fire(event);

        return event.isCancelled() ? -2 : Beings.idOf(event.getTarget());
    }

    private static Object combust(Args args) {
        Entity entity = args.entity(0);
        int seconds = args.number(1);
        Entity by = args.entity(2);
        Block block = args.block(3);
        EntityCombustEvent event = new EntityCombustEvent(entity, seconds);
        if(by != null) {
            event = new EntityCombustByEntityEvent(by, entity, seconds);
        }

        if(block != null) {
            event = new EntityCombustByBlockEvent(block, entity, seconds);
        }

        Events.fire(event);

        return event.isCancelled() ? -1 : event.getDuration();
    }

    private static Object splash(Args args) {
        List<Integer> ids = args.list(1);
        List<Double> strengths = args.list(2);
        Map<LivingEntity, Double> affected = new LinkedHashMap<>();
        for(int idx = 0; idx < ids.size(); idx++) {
            affected.put((LivingEntity) Beings.of(ids.get(idx)), strengths.get(idx));
        }

        PotionSplashEvent event = Events.fire(new PotionSplashEvent((ThrownPotion) args.entity(0), affected));
        List<Double> ret = new ArrayList<>();
        for(int id : ids) {
            ret.add(event.getIntensity((LivingEntity) Beings.of(id)));
        }

        return Events.unless(event, ret);
    }
}
