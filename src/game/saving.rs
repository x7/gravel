use super::Game;
use super::cart::{Cart, CartKind};
use super::entity::{Arrow, Entity, EntityKind, Living, Wobble};
use super::hanging::{ARTS, Hung, old_direction};
use super::mob::{self, Horse, Mob, MobKind};
use super::stand::Stand;
use super::trading::Trades;
use crate::data::blocks::{self, BlockState};
use crate::data::effects::Effect;
use crate::data::items;
use crate::game::people;
use crate::item::{ItemStack, Slot, slots_from_nbt, slots_to_nbt};
use crate::log;
use crate::nbt::{Compound, Tag};
use crate::random::Random;
use crate::version::{rules, wire};
use crate::world::Dimension;
use crate::world::level::double_list;
use crate::world::position::{BlockPos, ChunkPos, Face, SIDES, Vec3};

const OLD_CART: &str = "Minecart";

const OTHERS: [&str; 9] = [
    "Item",
    "XPOrb",
    "Arrow",
    "PrimedTnt",
    "FallingSand",
    "Boat",
    "ItemFrame",
    "Painting",
    "EnderCrystal",
];

impl Game {
    pub fn prepare_spawn(&mut self) {
        let spawn = self.level.spawn.unwrap_or(BlockPos::new(0, 64, 0));
        self.level.spawn = Some(spawn);
        self.load_now(Dimension::Overworld, spawn.chunk(), 3);
    }

    pub fn autosave(&mut self) {
        let every = self.config.world.autosave_minutes.max(1) as i64 * 1200;
        if self.saves && self.tick % every == 0 {
            self.save_all();
        }
    }

    pub fn save_all(&mut self) {
        crate::fire!(self, "save");
        self.save_chunks();
        self.players.values().for_each(|player| self.save_player(player));
        self.save_scores();
        self.save_maps();
        if let Err(error) = self.level.save(&self.folder, &self.config.world) {
            log::error(&format!("Could not save level.dat: {error}"));
        }
    }

    pub fn shut_down(&mut self) {
        self.stop_plugins();
        log::info("Saving the world");
        let ids: Vec<i32> = self.players.keys().copied().collect();
        for id in ids {
            self.release_riders(id);
            self.close_window(id, false);
            self.players[&id].send(wire().disconnect("Server closed"));
        }

        self.save_all();
        self.worlds.iter().for_each(|world| world.loader.wait_for_saves());
        self.players.clear();
        log::info("Goodbye");
    }

    pub fn collect_entities(&mut self, index: usize, pos: ChunkPos, remove: bool) -> Vec<Compound> {
        let dimension = self.worlds[index].dimension;
        let unknown = self.worlds[index].chunk(pos).into_iter().flat_map(|chunk| &chunk.saved_entities);
        let mut ret: Vec<Compound> = unknown.filter(|compound| !is_known(compound)).cloned().collect();
        let inside = self
            .entities
            .values()
            .filter(|entity| entity.body.dimension == dimension && ChunkPos::containing(entity.body.pos) == pos);
        let inside: Vec<i32> = inside.map(|entity| entity.body.id).collect();
        for id in &inside {
            let carried = self.entities[id].body.rider.is_some_and(|rider| self.entities.contains_key(&rider));
            ret.extend(self.save_entity(*id).filter(|_| !carried));
        }

        for id in inside {
            self.entities.get_mut(&id).unwrap().body.removed |= remove;
        }

        ret
    }

    pub fn save_entity(&self, id: i32) -> Option<Compound> {
        let mut ret = save(&self.entities[&id])?;
        let vehicle = self.entities[&id].body.vehicle.filter(|vehicle| self.entities.contains_key(vehicle));
        if let Some(vehicle) = vehicle.and_then(|vehicle| self.save_entity(vehicle)) {
            ret.set("Riding", vehicle);
        }

        let holder = self.entities[&id].mob().and_then(|mob| mob.leash).and_then(|holder| self.entities.get(&holder));
        if let Some(EntityKind::Knot { pos }) = holder.map(|holder| &holder.kind) {
            ret.set("Leash", Compound::new().with("X", pos.x).with("Y", pos.y).with("Z", pos.z));
        }

        Some(ret)
    }

    pub fn revive_entities(&mut self, dimension: Dimension, saved: &[Compound]) {
        saved.iter().for_each(|compound| {
            self.revive_entity(dimension, compound);
        });
    }

    pub fn revive_entity(&mut self, dimension: Dimension, compound: &Compound) -> Option<i32> {
        let kind = load(compound, &mut self.random)?;
        let [x, y, z] = compound.doubles("Pos")?;
        let id = self.spawn(dimension, Vec3::new(x, y, z), Vec3::ZERO, kind);
        let entity = self.entities.get_mut(&id).unwrap();
        dress(entity, compound);
        if let EntityKind::Frame { hung, .. } | EntityKind::Painting { hung, .. } = &entity.kind {
            entity.body.pos = hung.spot();
            entity.body.yaw = hung.face.horizontal_index() as f32 * 90.0;
        }

        if let Some(leash) = compound.compound("Leash").filter(|leash| leash.int("X").is_some()) {
            let axis = |name| leash.int_or(name, 0) as i32;
            let knot = self.knot_at(dimension, BlockPos::new(axis("X"), axis("Y"), axis("Z")));
            self.mob_of(id).leash = Some(knot);
        }

        let below = compound.compound("Riding").cloned();
        if let Some(mut below) = below {
            below.set("Pos", double_list(&[x, y, z]));
            let vehicle = self.revive_entity(dimension, &below);
            vehicle.into_iter().for_each(|vehicle| self.mount(id, vehicle));
        }

        Some(id)
    }

    pub fn merge_entity(&mut self, id: i32, extra: &Compound) -> bool {
        let Some(mut whole) = save(&self.entities[&id]) else {
            return false;
        };

        crate::snbt::merge(&mut whole, extra);
        let Some(kind) = load(&whole, &mut self.random) else {
            return false;
        };

        let entity = self.entities.get_mut(&id).unwrap();
        let leash = entity.mob().and_then(|mob| mob.leash);
        (entity.body.width, entity.body.height) = kind.size();
        entity.kind = kind;
        if let Some(mob) = entity.mob_mut() {
            mob.leash = leash;
        }

        dress(entity, &whole);
        if extra.get("Pos").is_some() {
            let pos = entity.body.pos;
            self.teleport(id, pos, 0.0, 0.0);
        }

        true
    }
}

pub fn is_known(compound: &Compound) -> bool {
    let known = |id: &str| match id {
        "ArmorStand" => items::exists(items::ARMOR_STAND),
        "LeashKnot" => items::exists(items::LEAD),
        "FireworksRocketEntity" => items::exists(items::FIREWORKS),
        _ => OTHERS.contains(&id) || cart_kind(id, compound).is_some() || mob::by_name(id).is_some(),
    };

    compound.string("id").is_some_and(known)
}

fn cart_kind(id: &str, compound: &Compound) -> Option<CartKind> {
    match id {
        OLD_CART => Some(CartKind::from_number(compound.int_or("Type", 0))),
        _ => CartKind::from_name(id),
    }
}

fn saved_name(kind: &EntityKind) -> &'static str {
    match kind {
        EntityKind::Cart(_) if rules().carts_saved_by_number => OLD_CART,
        _ => kind.name(),
    }
}

fn dress(entity: &mut Entity, compound: &Compound) {
    let number = |name: &str| compound.number(name);
    let flag = |name: &str| compound.int_or(name, 0) != 0;
    let body = &mut entity.body;
    if let Some([x, y, z]) = compound.doubles("Pos") {
        body.pos = Vec3::new(x, y, z);
    }

    body.motion = compound.doubles("Motion").map_or(Vec3::ZERO, |[x, y, z]| Vec3::new(x, y, z));
    body.push_motion = true;
    if let Some([yaw, pitch]) = compound.doubles::<2>("Rotation") {
        body.yaw = yaw as f32;
        body.head = yaw as f32;
        body.pitch = pitch as f32;
    }

    body.fire = number("Fire").unwrap_or(0.0).max(0.0) as i32;
    body.fall_distance = number("FallDistance").unwrap_or(0.0) as f32;
    body.name = compound.string("CustomName").filter(|name| !name.is_empty()).map(str::to_string);
    body.name_shown = flag("CustomNameVisible");
    body.silent = flag("Silent");
    body.invulnerable = flag("Invulnerable");
    body.stats = compound.compound("CommandStats").cloned().unwrap_or_default();
    if matches!(entity.kind, EntityKind::Item { .. } | EntityKind::Orb { .. }) {
        body.age = compound.int_or("Age", 0).max(0);
    }

    if let Some(living) = &mut entity.living {
        dress_living(living, compound);
    }
}

fn dress_living(living: &mut Living, compound: &Compound) {
    let attribute = attribute(compound, "generic.maxHealth");
    living.max_health = attribute.map_or(living.max_health, |health| health as f32);
    let health = compound.number("HealF").or(compound.number("Health"));
    living.health = health.map_or(living.max_health, |health| health as f32).min(living.max_health);
    living.absorption = compound.number("AbsorptionAmount").unwrap_or(0.0) as f32;
    living.effects = read_effects(compound);
}

pub fn attribute(compound: &Compound, name: &str) -> Option<f64> {
    let list = compound.list("Attributes").iter().filter_map(Tag::as_compound);

    list.into_iter().find(|entry| entry.string("Name") == Some(name))?.number("Base")
}

pub fn read_effects(compound: &Compound) -> Vec<Effect> {
    compound.list("ActiveEffects").iter().filter_map(Tag::as_compound).map(read_effect).collect()
}

pub fn read_effect(saved: &Compound) -> Effect {
    Effect {
        id: saved.int_or("Id", 1).clamp(1, 23) as u8,
        amplifier: saved.int_or("Amplifier", 0) as u8,
        duration: saved.int_or("Duration", 1) as i32,
        particles: saved.int_or("ShowParticles", 1) != 0,
    }
}

pub fn write_effects(effects: &[Effect]) -> Vec<Tag> {
    let write = |effect: &Effect| {
        Tag::Compound(
            Compound::new()
                .with("Id", effect.id as i8)
                .with("Amplifier", effect.amplifier as i8)
                .with("Duration", effect.duration)
                .with("Ambient", false)
                .with("ShowParticles", effect.particles),
        )
    };

    effects.iter().map(write).collect()
}

fn save(entity: &Entity) -> Option<Compound> {
    if entity.body.removed || entity.living.as_ref().is_some_and(|living| living.is_dead()) {
        return None;
    }

    let mut ret = save_kind(entity)?.with("id", saved_name(&entity.kind));
    let body = &entity.body;
    let (pos, motion) = (body.pos, body.motion);
    if let Some(name) = &body.name {
        ret = ret.with("CustomName", name.as_str()).with("CustomNameVisible", body.name_shown);
    }

    for (name, set) in [("Silent", body.silent), ("Invulnerable", body.invulnerable)] {
        if set {
            ret.set(name, true);
        }
    }

    if !body.stats.is_empty() {
        ret.set("CommandStats", body.stats.clone());
    }

    if let Some(living) = &entity.living {
        ret = ret
            .with("HealF", living.health)
            .with("Health", living.health.ceil() as i16)
            .with("AbsorptionAmount", living.absorption)
            .with("ActiveEffects", write_effects(&living.effects));
    }

    Some(
        ret.with("Pos", double_list(&[pos.x, pos.y, pos.z]))
            .with("Motion", double_list(&[motion.x, motion.y, motion.z]))
            .with("Rotation", vec![Tag::Float(body.yaw), Tag::Float(body.pitch)])
            .with("FallDistance", body.fall_distance)
            .with("Fire", body.fire as i16)
            .with("OnGround", body.on_ground)
            .with("Dimension", body.dimension.id())
            .with("UUIDMost", (body.uuid >> 64) as i64)
            .with("UUIDLeast", body.uuid as i64),
    )
}

fn with_hook(ret: Compound, hung: &Hung) -> Compound {
    let inside = hung.pos.side(hung.face.opposite());
    let facing = hung.face.horizontal_index();
    let (pos, name, facing) = match rules().hooks_saved_in_wall {
        true if rules().hooks_turned_around => (inside, "Dir", old_direction(facing)),
        true => (inside, "Direction", facing),
        false => (hung.pos, "Facing", facing),
    };

    ret.with("TileX", pos.x).with("TileY", pos.y).with("TileZ", pos.z).with(name, facing as i8)
}

fn frame_step(in_wall: bool) -> u8 {
    1 + in_wall as u8
}

fn read_hook(compound: &Compound) -> Hung {
    let axis = |name| compound.int_or(name, 0) as i32;
    let oldest = compound.int("Dir").map(|facing| old_direction(facing as u8) as _);
    let in_wall = compound.int("Direction").or(oldest);
    let facing = in_wall.unwrap_or(compound.int_or("Facing", 0)) as u8 & 3;
    let face = SIDES.into_iter().find(|side| side.horizontal_index() == facing).unwrap_or(Face::South);
    let saved = BlockPos::new(axis("TileX"), axis("TileY"), axis("TileZ"));

    Hung {
        pos: [saved, saved.side(face)][in_wall.is_some() as usize],
        face,
    }
}

fn save_kind(entity: &Entity) -> Option<Compound> {
    let ret = Compound::new();
    let ret = match &entity.kind {
        EntityKind::Item { stack, pickup_delay } => ret
            .with("Item", stack.to_nbt())
            .with("PickupDelay", (*pickup_delay).clamp(0, 32767) as i16)
            .with("Age", entity.body.age as i16),
        EntityKind::Orb { value, .. } => ret.with("Value", *value as i16).with("Age", entity.body.age as i16),
        EntityKind::Arrow(arrow) => {
            let (pos, state) = arrow.stuck_in.unwrap_or((entity.body.block(), BlockState::AIR));
            let stuck = match rules().numbered_saves {
                true => Tag::Byte(state.id() as i8),
                false => items::to_saved(state.id() as i16),
            };
            ret.with("xTile", pos.x as i16)
                .with("yTile", pos.y as i16)
                .with("zTile", pos.z as i16)
                .with("inTile", stuck)
                .with("inData", state.meta() as i8)
                .with("inGround", arrow.stuck_in.is_some())
                .with("life", arrow.stuck_ticks as i16)
                .with("pickup", arrow.can_pick_up)
                .with("damage", arrow.damage)
                .with("crit", arrow.critical)
        }
        EntityKind::Tnt { fuse } => ret.with("Fuse", *fuse as i8),
        EntityKind::Falling { state } => ret
            .with("Block", items::to_saved(state.id() as i16))
            .with("TileID", state.id() as i32)
            .with("Data", state.meta() as i8)
            .with("Time", entity.body.age.min(127) as i8),
        EntityKind::Boat { .. } => ret,
        EntityKind::Cart(cart) => save_cart(cart),
        EntityKind::Frame { hung, item, turn } => {
            let ret =
                with_hook(ret, hung).with("ItemRotation", (*turn / frame_step(rules().hooks_saved_in_wall)) as i8);
            item.iter().fold(ret, |ret, item| ret.with("Item", item.to_nbt()))
        }
        EntityKind::Painting { hung, art } => with_hook(ret, hung).with("Motive", ARTS[*art].0),
        EntityKind::Stand(stand) => stand.write(ret),
        EntityKind::Knot { .. } | EntityKind::Thrown { .. } | EntityKind::Hook { .. } | EntityKind::Eye { .. } => {
            return None;
        }
        EntityKind::Crystal => ret,
        EntityKind::Rocket { stack, life } => ret
            .with("LifeTime", *life)
            .with("Life", entity.body.age as i32)
            .with("FireworksItem", stack.to_nbt()),
        EntityKind::Mob(mob) => save_mob(mob, entity.living.as_ref()?),
    };

    Some(ret)
}

fn save_cart(cart: &Cart) -> Compound {
    let mut ret = cart.data.clone();
    if !cart.slots.is_empty() {
        ret.set("Items", slots_to_nbt(cart.slots.iter().enumerate().map(|(idx, slot)| (idx as i8, slot))));
    }

    if rules().carts_saved_by_number {
        ret.set("Type", cart.kind as i32);
    }

    match cart.kind {
        CartKind::Furnace => ret.with("Fuel", cart.fuel as i16).with("PushX", cart.push.x).with("PushZ", cart.push.z),
        CartKind::Tnt => ret.with("TNTFuse", cart.fuse),
        CartKind::Hopper => ret.with("TransferCooldown", cart.cooldown).with("Enabled", cart.enabled),
        _ => ret,
    }
}

fn save_mob(mob: &Mob, living: &Living) -> Compound {
    let mut attributes = vec![("generic.maxHealth", living.max_health as f64)];
    attributes.extend(mob.pace.map(|pace| ("generic.movementSpeed", pace)));
    attributes.extend(mob.strength.map(|strength| ("generic.attackDamage", strength)));
    attributes.extend(mob.horse.iter().flat_map(|horse| {
        [
            ("generic.movementSpeed", horse.speed),
            ("horse.jumpStrength", horse.jump),
        ]
    }));
    let attributes = attributes
        .into_iter()
        .map(|(name, base)| Tag::Compound(Compound::new().with("Name", name).with("Base", base)));
    let gear = mob.gear.iter().map(|slot| Tag::Compound(slot.as_ref().map_or(Compound::new(), ItemStack::to_nbt)));
    let mut ret = Compound::new()
        .with("Attributes", attributes.collect::<Vec<_>>())
        .with("Equipment", gear.collect::<Vec<_>>())
        .with("PersistenceRequired", mob.persistent)
        .with("Leashed", mob.leash.is_some())
        .with("NoAI", mob.frozen);
    let grows = mob.is_animal() || mob.kind == MobKind::Villager;
    if grows {
        let age = [mob.breeding_pause, mob.growth][mob.is_baby() as usize];
        ret = ret.with("Age", age).with("InLove", mob.love);
    }

    if let Some(owner) = mob.owner {
        let horse = mob.kind == MobKind::Horse;
        let key = match rules().people_by_name {
            true => ["Owner", "OwnerName"][horse as usize],
            false => "OwnerUUID",
        };
        ret.set(key, people::label(owner));
    }

    match mob.kind {
        MobKind::Zombie | MobKind::PigZombie => ret
            .with("IsBaby", mob.is_baby())
            .with("IsVillager", mob.variant > 0)
            .with("ConversionTime", [-1, mob.timer][(mob.timer > 0) as usize]),
        MobKind::Skeleton => ret.with("SkeletonType", mob.variant as i8),
        MobKind::Slime | MobKind::MagmaCube => ret.with("Size", mob.size - 1),
        MobKind::Creeper => ret.with("powered", mob.variant > 0).with("ignited", mob.timer > 0),
        MobKind::Enderman => {
            ret.with("carried", mob.carried.id() as i16).with("carriedData", mob.carried.meta() as i16)
        }
        MobKind::Sheep => ret.with("Color", mob.color as i8).with("Sheared", mob.sheared),
        MobKind::Pig => ret.with("Saddle", mob.saddled),
        MobKind::Wolf => ret.with("CollarColor", mob.color as i8).with("Sitting", mob.sitting),
        MobKind::Ocelot => ret.with("CatType", mob.variant).with("Sitting", mob.sitting),
        MobKind::Rabbit => ret.with("RabbitType", mob.variant),
        MobKind::Guardian => ret.with("Elder", mob.variant > 0),
        MobKind::Wither => ret.with("Invul", mob.timer),
        MobKind::Villager => {
            let ret = ret.with("Profession", mob.variant);
            mob.trades.iter().fold(ret, |ret, trades| trades.write(ret))
        }
        MobKind::Horse => save_horse(ret.with("Variant", mob.variant), mob.horse.as_ref().unwrap()),
        _ => ret,
    }
}

fn save_horse(ret: Compound, horse: &Horse) -> Compound {
    let bags = horse.slots.iter().enumerate().skip(2).map(|(idx, slot)| (idx as i8, slot));
    let mut ret = ret
        .with("Type", horse.breed as i32)
        .with("Tame", horse.tame)
        .with("Temper", horse.temper)
        .with("ChestedHorse", horse.chest)
        .with("Items", slots_to_nbt(bags));
    for (name, slot) in ["SaddleItem", "ArmorItem"].into_iter().zip(&horse.slots) {
        if let Some(stack) = slot {
            ret.set(name, stack.to_nbt());
        }
    }

    ret
}

fn block_named(compound: &Compound, names: [&str; 2], data: &str) -> Option<BlockState> {
    let named = compound.string(names[0]).and_then(blocks::find);
    let id = named.or(compound.int(names[1]).map(|id| id as u16 & 255)).filter(|id| blocks::exists(*id))?;

    Some(BlockState::new(id, compound.int_or(data, 0) as u8))
}

fn load(compound: &Compound, random: &mut Random) -> Option<EntityKind> {
    let number = |name: &str, fallback: i64| compound.int_or(name, fallback) as i32;
    let stack = |name: &str| compound.compound(name).and_then(ItemStack::from_nbt);
    let kind = match compound.string("id")? {
        "Item" => EntityKind::Item {
            stack: stack("Item")?,
            pickup_delay: number("PickupDelay", 10),
        },
        "XPOrb" => EntityKind::Orb {
            value: number("Value", 1),
            pickup_delay: 0,
        },
        "Arrow" => {
            let pos = BlockPos::new(number("xTile", 0), number("yTile", 0), number("zTile", 0));
            let state = block_named(compound, ["inTile", "inTile"], "inData").unwrap_or(BlockState::AIR);
            EntityKind::Arrow(Arrow {
                damage: compound.number("damage").unwrap_or(2.0),
                punch: 0,
                critical: number("crit", 0) != 0,
                can_pick_up: number("pickup", 0) == 1,
                stuck_in: (number("inGround", 0) != 0).then_some((pos, state)),
                stuck_ticks: number("life", 0),
            })
        }
        "PrimedTnt" => EntityKind::Tnt {
            fuse: number("Fuse", 80),
        },
        "FallingSand" => EntityKind::Falling {
            state: block_named(compound, ["Block", "TileID"], "Data").unwrap_or(BlockState::new(blocks::SAND, 0)),
        },
        "Boat" => EntityKind::Boat {
            wobble: Wobble::default(),
            power: 0.07,
        },
        "ItemFrame" => EntityKind::Frame {
            hung: read_hook(compound),
            item: stack("Item"),
            turn: number("ItemRotation", 0) as u8 % 8 * frame_step(compound.get("Direction").is_some()) % 8,
        },
        "Painting" => EntityKind::Painting {
            hung: read_hook(compound),
            art: ARTS.iter().position(|art| Some(art.0) == compound.string("Motive")).unwrap_or(0),
        },
        "ArmorStand" => EntityKind::Stand(Box::new(Stand::read(compound))),
        "EnderCrystal" => EntityKind::Crystal,
        "FireworksRocketEntity" => EntityKind::Rocket {
            stack: stack("FireworksItem").unwrap_or(ItemStack::new(items::FIREWORKS, 1, 0)),
            life: number("LifeTime", 20),
        },
        name => match cart_kind(name, compound) {
            Some(kind) => EntityKind::Cart(Box::new(load_cart(kind, compound))),
            None => EntityKind::Mob(Box::new(load_mob(mob::by_name(name)?, compound, random))),
        },
    };

    Some(kind)
}

fn load_cart(kind: CartKind, compound: &Compound) -> Cart {
    let mut cart = Cart::new(kind);
    let number = |name: &str| compound.number(name).unwrap_or(0.0);
    fill_slots(&mut cart.slots, compound);
    cart.fuel = number("Fuel") as i32;
    cart.push = Vec3::new(number("PushX"), 0.0, number("PushZ"));
    cart.fuse = compound.int_or("TNTFuse", -1) as i32;
    cart.enabled = compound.int_or("Enabled", 1) != 0;
    if matches!(kind, CartKind::Spawner | CartKind::Command) {
        cart.data = compound.clone();
    }

    cart
}

fn fill_slots(slots: &mut [Slot], compound: &Compound) {
    for (index, stack) in slots_from_nbt(compound.list("Items")) {
        if let Some(slot) = slots.get_mut(index as usize) {
            *slot = Some(stack);
        }
    }
}

fn load_mob(kind: MobKind, compound: &Compound, random: &mut Random) -> Mob {
    let mut mob = Mob::new(kind, random);
    let number = |name: &str, fallback: i32| compound.int_or(name, fallback as i64) as i32;
    let flag = |name: &str| compound.int_or(name, 0) != 0;
    let age = number("Age", 0);
    mob.growth = [age.min(0), -(flag("IsBaby") as i32)][(!mob.grows()) as usize];
    mob.breeding_pause = age.max(0);
    mob.love = number("InLove", 0);
    mob.color = number("Color", number("CollarColor", mob.color as i32)) as u8 & 15;
    mob.sheared = flag("Sheared");
    mob.size = (number("Size", mob.size - 1) + 1).clamp(1, 128);
    mob.persistent = flag("PersistenceRequired");
    mob.frozen = flag("NoAI");
    mob.saddled = flag("Saddle");
    mob.sitting = flag("Sitting");
    let owner = ["OwnerUUID", "Owner", "OwnerName"].into_iter().find_map(|key| compound.string(key));
    mob.owner = owner.and_then(people::identify);
    mob.pace = attribute(compound, "generic.movementSpeed");
    mob.strength = attribute(compound, "generic.attackDamage");
    let (name, fallback) = match kind {
        MobKind::Zombie | MobKind::PigZombie => ("IsVillager", 0),
        MobKind::Skeleton => ("SkeletonType", 0),
        MobKind::Creeper => ("powered", 0),
        MobKind::Ocelot => ("CatType", 0),
        MobKind::Rabbit => ("RabbitType", mob.variant),
        MobKind::Guardian => ("Elder", 0),
        MobKind::Villager => ("Profession", mob.variant),
        _ => ("Variant", mob.variant),
    };
    mob.variant = number(name, fallback);
    mob.timer = match kind {
        MobKind::Wither => number("Invul", 0),
        MobKind::Creeper => flag("ignited") as i32,
        _ => number("ConversionTime", 0).max(0),
    };
    mob.carried = BlockState::new(number("carried", 0) as u16, number("carriedData", 0) as u8);
    for (slot, tag) in mob.gear.iter_mut().zip(compound.list("Equipment")) {
        *slot = tag.as_compound().and_then(ItemStack::from_nbt);
    }

    mob.trades = Trades::read(compound).map(Box::new);
    if let Some(horse) = &mut mob.horse {
        load_horse(horse, compound);
    }

    mob
}

fn load_horse(horse: &mut Horse, compound: &Compound) {
    let flag = |name: &str| compound.int_or(name, 0) != 0;
    horse.breed = compound.int_or("Type", horse.breed as i64).clamp(0, 4) as u8;
    horse.tame = flag("Tame");
    horse.temper = compound.int_or("Temper", 0) as i32;
    horse.speed = attribute(compound, "generic.movementSpeed").unwrap_or(horse.speed);
    horse.jump = attribute(compound, "horse.jumpStrength").unwrap_or(horse.jump);
    if flag("ChestedHorse") {
        horse.add_chest();
    }

    fill_slots(&mut horse.slots, compound);
    for (index, name) in ["SaddleItem", "ArmorItem"].into_iter().enumerate() {
        let stack = compound.compound(name).and_then(ItemStack::from_nbt);
        horse.slots[index] = stack.or(horse.slots[index].take());
    }

    if flag("Saddle") && horse.slots[0].is_none() {
        horse.slots[0] = Some(ItemStack::new(items::SADDLE, 1, 0));
    }
}
