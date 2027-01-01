use super::Game;
use super::entity::EntityKind;
use super::mob::{Horse, Mob, MobKind, ZOMBIE_VILLAGER};
use crate::data::blocks;
use crate::data::effects;
use crate::data::items;
use crate::item::ItemStack;
use crate::nbt::Tag;
use crate::net::packets::IN_LOVE;
use crate::version::{rules, wire};
use crate::world::Dimension;
use crate::world::position::{BlockPos, Vec3};
use crate::{fire, refused};

const LEASH_PULL: f64 = 6.0;
const LEASH_BREAK: f64 = 10.0;
const HEARTS: i8 = 7;
const SMOKE: i8 = 6;

fn horse_food(item: i16) -> Option<(f32, i32, i32)> {
    let ret = match item {
        items::WHEAT => (2.0, 400, 3),
        items::SUGAR => (1.0, 600, 3),
        items::APPLE => (3.0, 1200, 3),
        items::GOLDEN_CARROT => (4.0, 1200, 5),
        items::GOLDEN_APPLE => (10.0, 4800, 10),
        _ if item == blocks::HAY_BLOCK as i16 => (20.0, 3600, 0),
        _ => return None,
    };

    Some(ret)
}

impl Game {
    pub fn interact_entity(&mut self, id: i32, target: i32) {
        let Some(entity) = self.entities.get(&target) else {
            return;
        };

        match entity.kind {
            EntityKind::Boat { .. } => self.mount(id, target),
            EntityKind::Cart(_) => self.use_cart(id, target),
            EntityKind::Frame { .. } => self.use_frame(id, target),
            EntityKind::Knot { .. } => self.use_knot(id, target),
            EntityKind::Mob(_) => self.use_mob(id, target),
            _ => {}
        }
    }

    fn use_mob(&mut self, id: i32, target: i32) {
        let held = self.players[&id].inventory.held_item().clone();
        if self.mob_of(target).leash == Some(id) {
            return match refused!(self, "unleash", id, target) {
                true => self.tie(target, id),
                false => self.unleash(target, true),
            };
        }

        let item = held.as_ref().map_or(0, |stack| stack.id);
        let done = match item {
            items::LEAD => self.leash_mob(id, target),
            items::NAME_TAG => self.name_mob(id, target),
            items::SPAWN_EGG => self.spawn_child(id, target, held.as_ref().unwrap()),
            _ if self.mob_of(target).food().contains(&item) => self.feed_animal(id, target),
            _ => false,
        };
        if done {
            return;
        }

        let mob = self.mob_of(target);
        let (kind, baby) = (mob.kind, mob.is_baby());
        match kind {
            MobKind::Wolf | MobKind::Ocelot => self.use_pet(id, target, held),
            MobKind::Horse => self.use_horse(id, target, item),
            MobKind::Villager if !baby && !rules().olden.villagers_never_trade => self.open_trades(id, target),
            _ => self.use_farm_mob(id, target, held),
        }
    }

    fn use_farm_mob(&mut self, id: i32, target: i32, held: Option<ItemStack>) {
        let shears = held.as_ref().is_some_and(|stack| stack.id == items::SHEARS);
        let mob = self.mob_of(target);
        let woolly = matches!(mob.kind, MobKind::Sheep | MobKind::Mooshroom) && !mob.sheared && !mob.is_baby();
        if shears && woolly && refused!(self, "shear", id, target) {
            return;
        }

        let entity = self.entities.get_mut(&target).unwrap();
        let (dimension, pos) = (entity.body.dimension, entity.body.pos);
        let weak = entity.living.as_ref().is_some_and(|living| living.effect(effects::WEAKNESS).is_some());
        let mob = entity.mob_mut().unwrap();
        let item = held.as_ref().map_or(0, |stack| stack.id);
        match (mob.kind, item) {
            (MobKind::Cow | MobKind::Mooshroom, items::BUCKET) if !mob.is_baby() => {
                self.sound(dimension, pos, "mob.cow.say", 1.0, 1.0);
                self.swap_held(id, ItemStack::new(items::MILK_BUCKET, 1, 0));
            }
            (MobKind::Squid, items::BUCKET) if rules().raw.squids_give_milk => {
                self.swap_held(id, ItemStack::new(items::MILK_BUCKET, 1, 0));
            }
            (MobKind::Mooshroom, items::BOWL) if !mob.is_baby() => {
                self.swap_held(id, ItemStack::new(items::MUSHROOM_STEW, 1, 0));
            }
            (MobKind::Mooshroom, items::SHEARS) if !mob.is_baby() => self.shear_mooshroom(id, target),
            (MobKind::Sheep, items::SHEARS) if !mob.sheared && !mob.is_baby() => {
                self.take_fleece(target);
                self.sound(dimension, pos, "mob.sheep.shear", 1.0, 1.0);
                self.wear_held(id, 1);
            }
            (MobKind::Sheep, items::DYE) => {
                let color = 15 - held.unwrap().damage.clamp(0, 15) as u8;
                if mob.sheared || mob.color == color {
                    return;
                }

                mob.color = color;
                self.players.get_mut(&id).unwrap().use_up_held();
            }
            (MobKind::Creeper, items::FLINT_AND_STEEL) => {
                mob.timer = 1;
                mob.fuse = mob.fuse.max(0);
                self.sound(dimension, pos, "fire.ignite", 1.0, 1.0);
                self.wear_held(id, 1);
            }
            (MobKind::Zombie, items::GOLDEN_APPLE) if mob.variant == ZOMBIE_VILLAGER && weak => {
                mob.timer = 3600 + self.random.below(2400);
                self.players.get_mut(&id).unwrap().use_up_held();
                self.sound(dimension, pos, "mob.zombie.remedy", 1.0, 1.0);
            }
            (MobKind::Pig, items::SADDLE) if !mob.saddled && !rules().crude.saddles_need_a_hit => {
                self.saddle_up(id, target);
            }
            (MobKind::Pig, _) if mob.saddled => self.mount(id, target),
            _ => {}
        }
    }

    pub fn saddle_up(&mut self, id: i32, target: i32) {
        let holds_saddle = self.players[&id].inventory.held_id() == items::SADDLE;
        let Some(entity) = self.entities.get_mut(&target).filter(|_| holds_saddle) else {
            return;
        };

        let (dimension, pos) = (entity.body.dimension, entity.body.pos);
        let fits = |mob: &&mut Mob| !mob.is_baby() || rules().olden.saddles_fit_piglets;
        let bare = |mob: &&mut Mob| mob.kind == MobKind::Pig && !mob.saddled;
        let Some(pig) = entity.mob_mut().filter(bare).filter(fits) else {
            return;
        };

        pig.saddled = true;
        self.players.get_mut(&id).unwrap().use_up_held();
        self.sound(dimension, pos, "mob.horse.leather", 0.5, 1.0);
    }

    pub fn take_fleece(&mut self, id: i32) {
        let body = &self.entities[&id].body;
        let (dimension, pos) = (body.dimension, body.pos);
        let mob = self.mob_of(id);
        mob.sheared = true;
        let wool = ItemStack::new(blocks::WOOL as i16, 1, mob.color as i16);
        let [least, most] = rules().wild.fleece;
        for _ in 0..self.random.between(least, most) {
            self.toss_item(dimension, pos.raised(1.0), wool.clone());
        }
    }

    fn shear_mooshroom(&mut self, id: i32, target: i32) {
        let body = &mut self.entities.get_mut(&target).unwrap().body;
        body.removed = true;
        let (dimension, pos) = (body.dimension, body.pos);
        self.spawn_mob(dimension, pos, MobKind::Cow);
        let mushrooms = ItemStack::new(blocks::RED_MUSHROOM as i16, 5, 0);
        self.scatter_item(dimension, BlockPos::containing(pos), mushrooms);
        self.sound(dimension, pos, "mob.sheep.shear", 1.0, 1.0);
        if rules().wild.mooshrooms_wear_shears {
            self.wear_held(id, 1);
        }
    }

    fn name_mob(&mut self, id: i32, target: i32) -> bool {
        let player = self.players.get_mut(&id).unwrap();
        let name = player.inventory.held_item().as_ref().and_then(ItemStack::display_name).map(str::to_string);
        let Some(name) = name else {
            return false;
        };

        player.use_up_held();
        self.mob_of(target).persistent = true;
        self.entities.get_mut(&target).unwrap().body.name = Some(name);

        true
    }

    fn spawn_child(&mut self, id: i32, target: i32, egg: &ItemStack) -> bool {
        let entity = &self.entities[&target];
        let (dimension, pos) = (entity.body.dimension, entity.body.pos);
        let mob = entity.mob().unwrap();
        let kind = mob.kind;
        let grows = mob.is_animal() || matches!(kind, MobKind::Villager | MobKind::Zombie);
        if super::mob::by_id(egg.damage as i64) != Some(kind) || !grows || !rules().wild.eggs_make_babies {
            return false;
        }

        self.players.get_mut(&id).unwrap().use_up_held();
        let mut baby = Mob::new(kind, &mut self.random);
        baby.growth = -24000;
        baby.persistent = true;
        let baby = self.spawn(dimension, pos, Vec3::ZERO, EntityKind::Mob(Box::new(baby)));
        self.announce(baby, "SPAWNER_EGG");

        true
    }

    fn feed_animal(&mut self, id: i32, target: i32) -> bool {
        let living = self.living(target).unwrap();
        let hurt = living.health < living.max_health;
        let points = items::food(self.players[&id].inventory.held_id()).map_or(1, |food| food.points);
        let mob = self.mob_of(target);
        let pet = mob.owner.is_some();
        if pet && hurt {
            self.players.get_mut(&id).unwrap().use_up_held();
            self.heal(target, points as f32, "EATING");
            return true;
        }

        if mob.is_baby() && rules().wild.babies_eat {
            mob.growth = (mob.growth * 9 / 10).min(-1);
            self.players.get_mut(&id).unwrap().use_up_held();
            return true;
        }

        let busy = mob.love > 0 && !rules().wild.lovers_keep_eating;
        let busy = busy || mob.kind == MobKind::Wolf && rules().wild.wolves_never_mate;
        if busy || mob.is_baby() || mob.breeding_pause > 0 {
            return false;
        }

        mob.love = 600;
        mob.feeder = Some(id);
        self.players.get_mut(&id).unwrap().use_up_held();
        self.send_viewers(target, false, wire().status(target, IN_LOVE));

        true
    }

    fn use_pet(&mut self, id: i32, target: i32, held: Option<ItemStack>) {
        let uuid = self.players[&id].profile.uuid;
        let lucky = self.random.below(3) == 0;
        let mob = self.mob_of(target);
        let item = held.as_ref().map_or(0, |stack| stack.id);
        if mob.owner == Some(uuid) {
            if mob.kind == MobKind::Wolf && item == items::DYE && rules().wild.wolves_wear_collars {
                mob.color = 15 - held.unwrap().damage.clamp(0, 15) as u8;
                return self.players.get_mut(&id).unwrap().use_up_held();
            }

            mob.sitting = !(mob.sitting || mob.perched);
            mob.perch = None;
            mob.perched = false;
            mob.target = None;
            mob.wander = None;
            return;
        }

        if mob.owner.is_some() || !mob.tame_food().contains(&item) || mob.target.is_some() {
            return;
        }

        self.players.get_mut(&id).unwrap().use_up_held();
        let lucky = lucky && !refused!(self, "tame", target, id);
        self.send_viewers(target, false, wire().status(target, [SMOKE, HEARTS][lucky as usize]));
        if !lucky {
            return;
        }

        let cat = self.random.between(1, 3);
        let mob = self.mob_of(target);
        mob.owner = Some(uuid);
        mob.sitting = true;
        mob.persistent = true;
        mob.color = 14;
        if mob.kind == MobKind::Ocelot {
            mob.variant = cat;
        }

        let health = mob.max_health();
        let living = self.living_mut(target).unwrap();
        living.max_health = health;
        living.health = health;
    }

    pub fn owner_of(&self, id: i32) -> Option<i32> {
        let uuid = self.entities.get(&id)?.mob()?.owner?;

        self.players.values().find(|player| player.profile.uuid == uuid).map(|player| player.id())
    }

    pub fn follow_owner(&mut self, id: i32) -> Option<(Vec3, f64)> {
        let owner = self.owner_of(id)?;
        let body = &self.players[&owner].body;
        let (dimension, goal) = (body.dimension, body.pos);
        let body = &self.entities[&id].body;
        let distance = body.pos.distance_squared(goal);
        let same = body.dimension == dimension && self.entities[&id].mob()?.kind != MobKind::Horse;
        let mob = self.mob_of(id);
        let close = [100.0, 6.25][(mob.phase > 0) as usize];
        mob.phase = (same && distance >= close) as i32;
        if mob.phase == 0 {
            return None;
        }

        if distance > 144.0 {
            self.jump_to_owner(id, goal);
        }

        Some((goal, 1.2))
    }

    fn jump_to_owner(&mut self, id: i32, goal: Vec3) {
        let dimension = self.entities[&id].body.dimension;
        let world = self.world(dimension);
        let corner = BlockPos::containing(goal).offset(-2, 0, -2);
        let spots = (0..25)
            .filter(|idx| idx % 5 % 4 == 0 || idx / 5 % 4 == 0)
            .map(|idx| corner.offset(idx % 5, 0, idx / 5));
        let fits = |pos: &BlockPos| {
            let open = |pos: BlockPos| !world.block(pos).blocks_movement() && !world.block(pos).is_liquid();
            world.is_solid_top(pos.down()) && open(*pos) && open(pos.up())
        };
        let found = spots.into_iter().find(fits);
        if let Some(pos) = found {
            self.go_to(id, dimension, pos.middle(), "UNKNOWN");
        }
    }

    pub fn rally_pets(&mut self, owner: i32, target: i32) {
        if self.owner_of(target) == Some(owner) {
            return;
        }

        let uuid = self.players[&owner].profile.uuid;
        let prey = self.entities.get(&target).and_then(|entity| entity.mob()).map(|mob| mob.kind);
        if prey == Some(MobKind::Creeper) {
            return;
        }

        let loyal = |mob: &Mob| mob.kind == MobKind::Wolf && mob.owner == Some(uuid) && !mob.sitting;
        let wolves = self.entities.values().filter(|entity| entity.mob().is_some_and(loyal));
        let wolves: Vec<i32> = wolves.map(|entity| entity.body.id).collect();
        wolves.into_iter().for_each(|wolf| self.set_target(wolf, Some(target), "OWNER_ATTACKED_TARGET"));
    }

    fn use_horse(&mut self, id: i32, target: i32, item: i16) {
        let sneaking = self.players[&id].sneaking;
        let baby = self.mob_of(target).is_baby();
        let horse = self.mob_of(target).horse.as_mut().unwrap();
        let undead = horse.breed > 2;
        if let Some((health, growth, temper)) = horse_food(item).filter(|_| !undead) {
            horse.temper += temper * !horse.tame as i32;
            self.heal(target, health, "EATING");
            let mob = self.mob_of(target);
            mob.growth = (mob.growth + growth * baby as i32).min(-(baby as i32));
            self.sound_from(target, "eating");
            return self.players.get_mut(&id).unwrap().use_up_held();
        }

        if horse.tame && horse.has_room() && !horse.chest && item == blocks::CHEST as i16 {
            horse.add_chest();
            self.sound_from(target, "mob.chickenplop");
            return self.players.get_mut(&id).unwrap().use_up_held();
        }

        let armor = (items::IRON_HORSE_ARMOR..=items::DIAMOND_HORSE_ARMOR).contains(&item) && horse.breed == 0;
        let slot = match item {
            items::SADDLE => Some(0),
            _ if armor => Some(1),
            _ => None,
        };
        if let Some(slot) = slot.filter(|slot| horse.tame && horse.slots[*slot].is_none() && !undead) {
            horse.slots[slot] = Some(ItemStack::new(item, 1, 0));
            self.sound_from(target, ["mob.horse.leather", "mob.horse.armor"][slot]);
            return self.players.get_mut(&id).unwrap().use_up_held();
        }

        if horse.tame && sneaking {
            return self.open_entity(id, target);
        }

        if !baby {
            self.mount(id, target);
        }
    }

    pub fn tick_horse(&mut self, id: i32) {
        let rider = self.entities[&id].body.rider.filter(|rider| self.players.contains_key(rider));
        let roll = (self.random.below(50), self.random.below(100));
        let horse = self.mob_of(id).horse.as_mut().unwrap();
        horse.rearing = (horse.rearing - 1).max(0);
        let Some(rider) = rider.filter(|_| !horse.tame && roll.0 == 0) else {
            return;
        };

        let tamed = roll.1 < horse.temper;
        let tamed = tamed && !refused!(self, "tame", id, rider);
        let horse = self.mob_of(id).horse.as_mut().unwrap();
        horse.tame = tamed;
        horse.temper += 5;
        horse.rearing = 20 * !tamed as i32;
        self.send_viewers(id, false, wire().status(id, [SMOKE, HEARTS][tamed as usize]));
        if tamed {
            let uuid = self.players[&rider].profile.uuid;
            let mob = self.mob_of(id);
            mob.owner = Some(uuid);
            mob.persistent = true;
            return;
        }

        self.sound_from(id, "mob.horse.angry");
        self.dismount(rider);
    }

    pub fn charge_horse(&mut self, id: i32, strength: i32) {
        let Some(vehicle) = self.players[&id].body.vehicle else {
            return;
        };

        if self.steers_mount(vehicle).is_none() {
            return;
        }

        let charge = match strength {
            90.. => 1.0,
            _ => 0.4 + 0.4 * strength.max(0) as f64 / 90.0,
        };
        let reply = fire!(self, "horse_jump", vehicle, charge);
        if reply.as_ref().is_some_and(Tag::is_refusal) {
            return;
        }

        let charge = reply.and_then(|reply| reply.as_f64()).unwrap_or(charge);
        if let Some(horse) = self.entities.get_mut(&vehicle).and_then(|entity| entity.mob_mut()?.horse.as_mut()) {
            horse.charge = charge;
        }
    }

    pub fn ride_steps(&mut self, id: i32, (sideways, forward, yaw): (f32, f32, f32)) {
        let entity = self.entities.get_mut(&id).unwrap();
        entity.body.yaw = yaw;
        entity.body.head = yaw;
        let on_ground = entity.body.on_ground;
        let mob = entity.mob_mut().unwrap();
        let speed = mob.horse.as_ref().map_or(0.22, |horse| horse.speed);
        let jump = mob.horse.as_mut().filter(|_| on_ground).map(|horse| std::mem::take(&mut horse.charge) * horse.jump);
        let ahead = Vec3::looking(yaw, 0.0);
        let left = Vec3::looking(yaw - 90.0, 0.0);
        let forward = forward as f64 * [1.0, 0.25][(forward < 0.0) as usize];
        let wish = ahead * forward + left * (sideways as f64 * 0.5);
        let grip = [0.1, 0.98][on_ground as usize];
        entity.body.motion += wish * (speed * grip);
        if let Some(jump) = jump.filter(|jump| *jump > 0.0) {
            entity.body.motion.y = jump;
            entity.body.motion += ahead * (0.4 * jump * (forward > 0.0) as i32 as f64);
            entity.body.push_motion = true;
            self.sound_from(id, "mob.horse.jump");
        }
    }

    pub fn offspring(&mut self, first: i32, second: i32) -> Mob {
        let parents = [first, second].map(|id| self.entities[&id].mob().unwrap());
        let (kind, owner) = (parents[0].kind, parents[0].owner);
        let pick = self.random.below(2) as usize;
        let (color, variant) = (parents[pick].color, parents[pick].variant);
        let traits = parents.map(|mob| mob.horse.as_ref().map(|horse| (horse.breed, horse.speed, horse.jump)));
        let mut baby = Mob::new(kind, &mut self.random);
        baby.growth = -24000;
        baby.color = color;
        baby.persistent = true;
        baby.owner = owner.filter(|_| kind != MobKind::Horse);
        if kind != MobKind::Horse || self.random.below(9) > 0 {
            baby.variant = variant;
        }

        if let [Some(one), Some(two)] = traits {
            let fresh = Horse::new(&mut self.random);
            let horse = baby.horse.as_mut().unwrap();
            horse.breed = [2, one.0][(one.0 == two.0) as usize];
            horse.speed = (one.1 + two.1 + fresh.speed) / 3.0;
            horse.jump = (one.2 + two.2 + fresh.jump) / 3.0;
        }

        baby
    }

    fn leash_mob(&mut self, id: i32, target: i32) -> bool {
        let mob = self.mob_of(target);
        let fits = mob.is_animal() || matches!(mob.kind, MobKind::IronGolem | MobKind::SnowMan);
        if !fits || mob.leash.is_some() {
            return false;
        }

        if refused!(self, "leash", id, target) {
            self.unleash(target, false);
            return false;
        }

        self.tie(target, id);
        self.players.get_mut(&id).unwrap().use_up_held();

        true
    }

    pub fn tie(&mut self, mob: i32, holder: i32) {
        self.mob_of(mob).leash = Some(holder);
        self.mob_of(mob).persistent = true;
        self.send_viewers(mob, false, wire().attach(mob, Some(holder), true));
    }

    pub fn unleash(&mut self, id: i32, drops: bool) {
        self.mob_of(id).leash = None;
        self.send_viewers(id, false, wire().attach(id, None, true));
        let body = &self.entities[&id].body;
        if drops {
            self.scatter_item(body.dimension, body.block(), ItemStack::new(items::LEAD, 1, 0));
        }
    }

    pub fn pull_leash(&mut self, id: i32) {
        let Some(holder) = self.mob_of(id).leash else {
            return;
        };

        let body = &self.entities[&id].body;
        let (dimension, pos) = (body.dimension, body.pos);
        let spot = self.body(holder).filter(|body| body.dimension == dimension && !body.removed).map(|body| body.pos);
        let Some(spot) = spot.filter(|spot| spot.distance_squared(pos) < LEASH_BREAK * LEASH_BREAK) else {
            return self.unleash(id, true);
        };

        let gap = spot - pos;
        let distance = gap.length();
        if distance > LEASH_PULL {
            let pull = gap * (0.4 / distance);
            let body = &mut self.entities.get_mut(&id).unwrap().body;
            body.motion += Vec3::new(pull.x * 0.4, pull.y.max(0.0) * 0.4, pull.z * 0.4);
        }

        if distance > 4.0 {
            self.mob_of(id).wander = Some(spot);
        }
    }

    fn leashed_by(&self, holder: i32) -> Vec<i32> {
        let held = self.entities.values().filter(|entity| entity.mob().is_some_and(|mob| mob.leash == Some(holder)));

        held.map(|entity| entity.body.id).collect()
    }

    pub fn free_leashed(&mut self, holder: i32) {
        self.leashed_by(holder).into_iter().for_each(|mob| self.unleash(mob, true));
    }

    pub fn knot_at(&mut self, dimension: Dimension, pos: BlockPos) -> i32 {
        let known = self.entities.values().find(|entity| {
            let here = matches!(entity.kind, EntityKind::Knot { pos: knot } if knot == pos);
            here && entity.body.dimension == dimension && !entity.body.removed
        });
        if let Some(known) = known {
            return known.body.id;
        }

        self.spawn(dimension, pos.center().raised(-0.25), Vec3::ZERO, EntityKind::Knot { pos })
    }

    pub fn tie_to_fence(&mut self, id: i32, pos: BlockPos) -> bool {
        let dimension = self.players[&id].body.dimension;
        let held = self.leashed_by(id);
        if held.is_empty() {
            return false;
        }

        let knot = self.knot_at(dimension, pos);
        held.into_iter().for_each(|mob| self.tie(mob, knot));

        true
    }

    fn use_knot(&mut self, id: i32, target: i32) {
        let EntityKind::Knot { pos } = self.entities[&target].kind else {
            return;
        };

        if !self.tie_to_fence(id, pos) {
            self.break_hung(target, false, "ENTITY", Some(id));
        }
    }
}
