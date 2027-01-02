use super::Game;
use super::combat::{Cause, Damage};
use super::entity::{Arrow, EntityKind, Thrown};
use super::explosion::Blast;
use super::herds::{self, Fauna, Herd};
use super::mob::{Aim, KILLER_RABBIT, MOBS, Mob, MobKind, Moves, WITHER_SKELETON};
use super::movement::{in_lava, in_water};
use super::physics::{current, slide};
use super::plugins::wire::Spot;
use crate::data::blocks::{self, BlockState};
use crate::data::effects::{self, Effect};
use crate::data::items;
use crate::item::ItemStack;
use crate::net::packets;
use crate::random::is_slime_chunk;
use crate::version::{Aimed, Saves, rules, wire};
use crate::world::aabb::Aabb;
use crate::world::position::{BlockPos, ChunkPos, Vec3};
use crate::world::{Dimension, World};
use crate::{fire, refused};

const SLIME_REACH: f64 = 0.6;
const BLAZE_SHOTS: i32 = 3;

const SIGHT: f64 = 16.0;
const AIMING: i32 = 20;
const MONSTERS: usize = 0;
const ANIMALS: usize = 1;
const AMBIENT: usize = 3;
const SWAMP: u8 = 6;
const BATS_EVERY: i32 = 32;
const ROUNDS: i32 = 3;
const STEPS: i32 = 4;
const CROWD_REACH: f64 = 144.0;
const HUT_FLOOR: BlockState = BlockState::new(blocks::PLANKS, 1);
const DESPAWN_FAR: f64 = 128.0;
const DESPAWN_NEAR: f64 = 32.0;
const PATIENCE: i32 = 600;

fn turn_towards(from: f32, to: f32, limit: f32) -> f32 {
    let gap = (to - from + 540.0).rem_euclid(360.0) - 180.0;

    from + gap.clamp(-limit, limit)
}

fn yaw_to(from: Vec3, to: Vec3) -> f32 {
    (-(to.x - from.x)).atan2(to.z - from.z).to_degrees() as f32
}

fn avoids(world: &World, from: Vec3, direction: Vec3) -> bool {
    let ahead = BlockPos::containing(from + direction * 0.9);
    let drop = (0..4).all(|down| {
        let state = world.block(ahead.offset(0, -down, 0));
        !state.blocks_movement() && !state.is_water()
    });
    let danger = (0..2).any(|down| {
        let state = world.block(ahead.offset(0, -down, 0));
        state.is_lava() || matches!(state.id(), blocks::FIRE | blocks::CACTUS)
    });

    drop || danger
}

impl Game {
    pub fn tick_mob(&mut self, id: i32) {
        if self.mob_of(id).is_boss() {
            return self.tick_boss(id);
        }

        let living = self.living(id).unwrap();
        if living.is_dead() {
            return self.tick_corpse(id);
        }

        self.tick_hazards(id);
        self.tick_effects(id);
        if self.living(id).is_none_or(|living| living.is_dead()) {
            return;
        }

        let entity = self.entities.get_mut(&id).unwrap();
        let mob = entity.mob_mut().unwrap();
        mob.cooldown = (mob.cooldown - 1).max(0);
        mob.panic = (mob.panic - 1).max(0);
        mob.love = (mob.love - 1).max(0);
        mob.breeding_pause = (mob.breeding_pause - 1).max(0);
        let grown = mob.growth == -1;
        mob.growth += (mob.growth < 0 && mob.grows()) as i32;
        if grown {
            (entity.body.width, entity.body.height) = entity.mob().unwrap().size();
        }

        if entity.mob().unwrap().frozen {
            return;
        }

        self.burn_in_daylight(id);
        self.lay_egg(id);
        self.beg(id);
        self.choose_target(id);
        self.tick_habits(id);
        if self.entities[&id].body.removed {
            return;
        }

        self.pull_leash(id);
        if self.entities[&id].mob().unwrap().moves() != Moves::Walks {
            self.tick_flyer(id);
            self.chatter(id);
            return self.despawn(id);
        }

        let mounted = self.entities[&id].body.vehicle.is_some();
        let steer = self.steers_mount(id);
        let goal = self.choose_goal(id).filter(|_| !mounted && steer.is_none());
        let goal = goal.map(|(goal, speed)| (self.next_step(id, goal), speed));
        if let Some(steer) = steer {
            self.ride_steps(id, steer);
        }

        if !mounted {
            self.walk(id, goal);
        }

        self.act_on_target(id);
        self.press_plates_under(id);
        self.despawn(id);
        self.chatter(id);
    }

    pub fn tick_corpse(&mut self, id: i32) {
        let living = self.living_mut(id).unwrap();
        living.death_ticks += 1;
        let done = living.death_ticks >= 20;
        let (entity, world) = self.entity_and_world(id);
        entity.body.motion.y -= 0.08;
        slide(world, entity, 0.0);
        entity.body.motion = entity.body.motion * 0.8;
        if !done {
            return;
        }

        entity.body.removed = true;
        let (dimension, pos, height) = (entity.body.dimension, entity.body.pos, entity.body.height);
        let poof = wire().particles(0, pos.raised(height / 2.0), Vec3::new(0.3, 0.3, 0.3), 0.02, 20, &[]);
        self.send_near(dimension, pos, 32.0, None, poof);
    }

    fn burn_in_daylight(&mut self, id: i32) {
        let entity = &self.entities[&id];
        let mob = entity.mob().unwrap();
        let pos = BlockPos::containing(entity.body.eyes());
        let day = self.sky_darkness() < 4 && !self.level.raining;
        let world = self.world(entity.body.dimension);
        let shuns_light = match mob.kind {
            MobKind::Zombie | MobKind::Skeleton => !mob.is_wither_skeleton(),
            MobKind::Enderman => rules().wild.endermen_burn,
            _ => false,
        };
        let burns = shuns_light && !mob.is_baby() && day && world.sees_sky(pos) && !in_water(world, &entity.body);
        if !burns || self.random.below(20) != 0 {
            return;
        }

        if mob.gear[4].is_none() {
            return self.ignite(id, 160, None);
        }

        let mut helmet = self.mob_of(id).gear[4].take();
        super::inventory::damage_item(&mut helmet, 1, &mut self.random);
        self.mob_of(id).gear[4] = helmet;
    }

    fn lay_egg(&mut self, id: i32) {
        let entity = self.entities.get_mut(&id).unwrap();
        let (dimension, pos) = (entity.body.dimension, entity.body.pos);
        let mob = entity.mob_mut().unwrap();
        if mob.kind != MobKind::Chicken || mob.is_baby() {
            return;
        }

        mob.egg_timer -= 1;
        if mob.egg_timer > 0 {
            return;
        }

        mob.egg_timer = 6000 + self.random.below(6000);
        self.sound(dimension, pos, "mob.chicken.plop", 1.0, 1.0);
        self.drop_item(dimension, pos, Vec3::ZERO, ItemStack::new(items::EGG, 1, 0));
    }

    fn choose_target(&mut self, id: i32) {
        let entity = &self.entities[&id];
        let mob = entity.mob().unwrap();
        let (dimension, eyes) = (entity.body.dimension, entity.body.eyes());
        let bold = rules().olden.creative_players_get_chased || rules().wild.simple_minded.contains(&mob.kind);
        let valid = |target: i32, reach: f64| {
            let player = self.players.get(&target);
            let allowed = player.is_none_or(|player| {
                player.is_alive() && (player.mode.is_vulnerable() || bold && player.is_creative())
            });
            let alive = self.living(target).is_some_and(|living| !living.is_dead());
            let body = self.body(target).filter(|body| body.dimension == dimension);
            allowed && alive && body.is_some_and(|body| body.pos.distance_squared(eyes) < reach * reach)
        };
        if mob.target.is_some_and(|target| valid(target, rules().wild.zombie_sight.max(SIGHT * 2.0))) {
            return;
        }

        let bright = self.world(dimension).light_at(entity.body.block(), self.sky_darkness()) >= 8;
        let calm = matches!(mob.kind, MobKind::Spider | MobKind::CaveSpider) && bright;
        let turn = self.tick % 10 == id as i64 % 10;
        let hunts = (mob.info().hostile || mob.variant == KILLER_RABBIT) && !calm && self.difficulty > 0 && turn;
        let sight = match mob.kind {
            MobKind::Ghast => 64.0,
            MobKind::Zombie => rules().wild.zombie_sight,
            _ => SIGHT,
        };
        let noticed = |player: &&super::player::Player| {
            let hidden = player.living.effect(crate::data::effects::INVISIBILITY).is_some();
            let reach = sight * [1.0, 0.8][player.sneaking as usize] * [1.0, 0.1][hidden as usize];
            hunts && valid(player.id(), reach) && self.world(dimension).can_see(eyes, player.eyes())
        };
        let seen = self.players.values().find(noticed).map(|player| player.id());
        let target = seen.or_else(|| self.find_prey(id).filter(|_| turn));
        let reason = ["CLOSEST_ENTITY", "CLOSEST_PLAYER"][seen.is_some() as usize];
        self.set_target(id, target, [reason, "FORGOT_TARGET"][target.is_none() as usize]);
    }

    fn find_prey(&self, id: i32) -> Option<i32> {
        let entity = &self.entities[&id];
        let mob = entity.mob()?;
        let wild = mob.owner.is_none();
        let wanted = |other: &Mob| match mob.kind {
            MobKind::IronGolem | MobKind::SnowMan => other.info().hostile && other.kind != MobKind::Creeper,
            MobKind::Zombie => other.kind == MobKind::Villager && !rules().wild.mobs_ignore_villages,
            MobKind::Wolf => {
                wild && matches!(other.kind, MobKind::Sheep | MobKind::Rabbit) || other.kind == MobKind::Skeleton
            }
            MobKind::Ocelot => wild && other.kind == MobKind::Chicken,
            _ => false,
        };
        let hunter = matches!(
            mob.kind,
            MobKind::IronGolem | MobKind::SnowMan | MobKind::Zombie | MobKind::Wolf | MobKind::Ocelot
        );
        if !hunter || mob.sitting || self.tick % 10 != id as i64 % 10 {
            return None;
        }

        let near = self.entities.values().filter(|other| {
            let close = other.body.dimension == entity.body.dimension
                && other.body.pos.distance_squared(entity.body.pos) < 256.0;
            close && other.body.id != id && other.mob().is_some_and(wanted)
        });
        let alive = near.filter(|other| other.living.as_ref().is_some_and(|living| !living.is_dead()));
        let world = self.world(entity.body.dimension);

        alive
            .into_iter()
            .find(|other| world.can_see(entity.body.eyes(), other.body.eyes()))
            .map(|other| other.body.id)
    }

    pub fn provoke(&mut self, id: i32, attacker: Option<i32>) {
        let Some(kind) = self.entities.get(&id).and_then(|entity| entity.mob()).map(|mob| mob.kind) else {
            return;
        };

        let entity = &self.entities[&id];
        let (dimension, pos) = (entity.body.dimension, entity.body.pos);
        if kind == MobKind::Silverfish && attacker.is_some() && self.random.below(3) == 0 {
            self.wake_silverfish(id);
        }

        let mob = self.mob_of(id);
        mob.sitting = false;
        let timid = mob.is_animal() && kind != MobKind::Wolf && mob.variant != KILLER_RABBIT;
        if kind == MobKind::Villager && rules().wild.mobs_ignore_villages {
            return;
        }

        if timid || matches!(kind, MobKind::Villager | MobKind::Bat | MobKind::Squid) {
            mob.panic = 100;
            mob.wander = None;
            return;
        }

        let target = attacker.filter(|attacker| *attacker != id).or(mob.target);
        self.set_target(id, target, "TARGET_ATTACKED_ENTITY");
        let helped = kind == MobKind::Zombie && rules().wild.zombies_call_for_help;
        if !helped && !matches!(kind, MobKind::PigZombie | MobKind::Wolf) {
            return;
        }

        self.hold_grudge(id);
        let pack = self
            .entities
            .values()
            .filter(|other| other.body.dimension == dimension && other.body.pos.distance_squared(pos) < 1024.0);
        let mates = pack.filter(|other| other.mob().is_some_and(|mob| mob.kind == kind && mob.owner.is_none()));
        let mates: Vec<i32> = mates.map(|other| other.body.id).filter(|mate| *mate != id).collect();
        for mate in mates {
            self.set_target(mate, attacker, "TARGET_ATTACKED_ENTITY");
            self.hold_grudge(mate);
        }
    }

    fn chase_spot(&mut self, id: i32, target: i32, spot: Vec3) -> Option<Vec3> {
        const SHORT: f64 = 0.75;

        let body = &self.entities[&id].body;
        let (pos, stop) = (body.pos, body.width.max(SHORT));
        let mob = self.entities[&id].mob().unwrap();
        let away = |spot: &Vec3| (*spot - pos).horizontal() > stop;
        if rules().wild.simple_minded.contains(&mob.kind) {
            return Some(spot).filter(away);
        }

        let left = self.random.between(4, 10);
        let known = mob.aim.filter(|aim| aim.target == target);
        let mut aim = match known {
            None => Aim {
                target,
                spot: pos,
                left,
            },
            Some(aim) if aim.left == 0 => Aim { target, spot, left },
            Some(aim) => aim,
        };
        aim.left -= 1;
        self.mob_of(id).aim = Some(aim);

        Some(aim.spot).filter(away)
    }

    fn choose_goal(&mut self, id: i32) -> Option<(Vec3, f64)> {
        let entity = &self.entities[&id];
        let mob = entity.mob().unwrap();
        let pos = entity.body.pos;
        if let Some(target) = mob.target.and_then(|target| self.body(target)) {
            let distance = target.pos.distance_squared(pos);
            let shoots = shoots(mob);
            let far = mob.kind == MobKind::Blaze || mob.kind == MobKind::Skeleton && rules().wild.skilled_archers;
            let range = [10.0, 15.0][far as usize];
            let close_enough = shoots && distance < range * range && mob.watching >= AIMING;
            let sees = mob.watching > 0 || !rules().early.creepers_hold_their_breath;
            let waits = mob.kind == MobKind::Creeper && mob.fuse >= 0 && sees;
            let frozen = rules().wild.stares_freeze_endermen && self.is_stared_down(id);
            let (target, spot) = (target.id, target.pos);

            return match close_enough || waits || frozen {
                true => None,
                false => self.chase_spot(id, target, spot).map(|spot| (spot, 1.0)),
            };
        }

        if mob.sitting {
            return None;
        }

        let calm = self.flee_goal(id).or_else(|| self.follow_goal(id)).or_else(|| self.follow_owner(id));
        if calm.is_some() {
            self.leave_perch(id);
            return calm;
        }

        let seat = self.perch_goal(id);
        if seat.is_some() || self.mob_of(id).perch.is_some() {
            return seat;
        }

        let mob = self.entities[&id].mob().unwrap();
        let hurried = mob.panic > 0;
        let arrived = mob.wander.is_some_and(|goal| (goal - pos).horizontal() < 1.0);
        let restless = mob.wander.is_none() && (hurried || self.random.below(rules().wild.strolls_every) == 0);
        let next = (self.random.double() * 20.0 - 10.0, self.random.double() * 20.0 - 10.0);
        let mob = self.entities.get_mut(&id).unwrap().mob_mut().unwrap();
        if arrived || mob.stuck > 40 {
            mob.wander = None;
            mob.stuck = 0;
        }

        if restless {
            mob.wander = Some(pos + Vec3::new(next.0, 0.0, next.1));
        }

        let speed = [mob.stroll_pace(), mob.panic_pace()][hurried as usize];

        mob.wander.map(|goal| (goal, speed))
    }

    fn flee_goal(&self, id: i32) -> Option<(Vec3, f64)> {
        let entity = &self.entities[&id];
        let mob = entity.mob()?;
        let scary = |other: &Mob| match mob.kind {
            MobKind::Creeper => other.kind == MobKind::Ocelot,
            MobKind::Villager => other.kind == MobKind::Zombie && !rules().wild.mobs_ignore_villages,
            MobKind::Rabbit => other.kind == MobKind::Wolf,
            _ => false,
        };
        if !matches!(mob.kind, MobKind::Creeper | MobKind::Villager | MobKind::Rabbit) {
            return None;
        }

        let (dimension, pos) = (entity.body.dimension, entity.body.pos);
        let threat = self.entities.values().find(|other| {
            let near = other.body.dimension == dimension && other.body.pos.distance_squared(pos) < 64.0;
            near && other.mob().is_some_and(scary)
        })?;
        let away = pos - threat.body.pos;

        Some((pos + Vec3::new(away.x, 0.0, away.z).normalized() * 8.0, 1.4))
    }

    fn follow_goal(&mut self, id: i32) -> Option<(Vec3, f64)> {
        let entity = &self.entities[&id];
        let mob = entity.mob().unwrap();
        let (pos, dimension, kind) = (entity.body.pos, entity.body.dimension, mob.kind);
        let breeds = !mob.food().is_empty() || mob.kind == MobKind::Horse;
        if !breeds {
            return None;
        }

        if mob.may_mate() {
            let partner = self.entities.values().find(|other| {
                let fits = other.mob().is_some_and(|mob| mob.kind == kind && mob.may_mate());
                fits && other.body.id != id
                    && other.body.dimension == dimension
                    && other.body.pos.distance_squared(pos) < 64.0
            });
            let partner = partner.map(|partner| (partner.body.id, partner.body.pos))?;
            if partner.1.distance_squared(pos) < 2.25 {
                self.breed(id, partner.0);
            }

            return Some((partner.1, 1.0));
        }

        if kind == MobKind::Wolf {
            return None;
        }

        let tempted = self.players.values().find(|player| {
            let near = player.body.dimension == dimension && player.body.pos.distance_squared(pos) < 100.0;
            near && mob.food().contains(&player.inventory.held_id())
        });

        tempted
            .filter(|player| player.body.pos.distance_squared(pos) > 6.25)
            .map(|player| (player.body.pos, 1.0))
    }

    fn beg(&mut self, id: i32) {
        const HEARING: f64 = 64.0;

        let entity = &self.entities[&id];
        let mob = entity.mob().unwrap();
        if mob.kind != MobKind::Wolf || self.tick % 10 != id as i64 % 10 {
            return;
        }

        let treats = [mob.food(), mob.tame_food()];
        let wanted = &treats[..1 + mob.owner.is_none() as usize];
        let body = &entity.body;
        let begging = self.players.values().any(|player| {
            let near = player.body.dimension == body.dimension && player.body.pos.distance_squared(body.pos) < HEARING;
            near && wanted.iter().any(|treats| treats.contains(&player.inventory.held_id()))
        });
        self.mob_of(id).begging = begging;
    }

    pub fn breed(&mut self, first: i32, second: i32) {
        let feeders = [first, second].map(|parent| self.mob_of(parent).feeder.take());
        let cow = self.mob_of(first).kind == MobKind::Cow;
        for feeder in feeders.into_iter().flatten().take(1) {
            self.count_stat(feeder, "stat.animalsBred", 1);
            if cow {
                self.award(feeder, "breedCow");
            }
        }

        for parent in [first, second] {
            let mob = self.entities.get_mut(&parent).unwrap().mob_mut().unwrap();
            mob.love = 0;
            mob.breeding_pause = 6000;
        }

        let baby = self.offspring(first, second);
        let body = &self.entities[&first].body;
        let (dimension, pos) = (body.dimension, body.pos);
        let baby = self.spawn(dimension, pos, Vec3::ZERO, EntityKind::Mob(Box::new(baby)));
        if !self.announce(baby, "BREEDING") {
            return;
        }

        if rules().handling.breeding_and_fishing_teach {
            let experience = self.random.between(1, 7);
            self.drop_orb(dimension, pos, experience);
        }
    }

    fn walk(&mut self, id: i32, goal: Option<(Vec3, f64)>) {
        const EFFORT: f64 = 0.98;

        let chased = self.entities[&id].mob().unwrap().target.is_some();
        let (entity, world) = self.entity_and_world(id);
        let (wet, hot) = (in_water(world, &entity.body), in_lava(world, &entity.body));
        let pos = entity.body.pos;
        let mob = entity.mob().unwrap();
        let (info, slime, climbs) =
            (mob.info(), mob.is_slime(), matches!(mob.kind, MobKind::Spider | MobKind::CaveSpider));
        let info_speed = mob.horse.as_ref().map_or(mob.pace.unwrap_or(info.speed), |horse| horse.speed);
        let info_speed = info_speed * [1.0, 1.5][(mob.is_baby() && !mob.grows()) as usize];
        let slowness = entity.living.as_ref().unwrap().level(effects::SLOWNESS) as f64;
        let anger = [0.0, mob.anger_speed()][chased as usize];
        let speed = (info_speed + anger) * (1.0 - slowness * 0.15).max(0.0);
        let mut blocked = false;
        if let Some((goal, hurry)) = goal {
            let yaw = turn_towards(entity.body.yaw, yaw_to(pos, goal), 30.0);
            entity.body.yaw = yaw;
            entity.body.head = yaw;
            let ahead = Vec3::looking(yaw, 0.0);
            blocked = entity.body.on_ground && !chased && avoids(world, pos, ahead);
            let slide = world.block(entity.body.block().down()).slipperiness() / 0.6;
            let push = match entity.body.on_ground {
                true => (speed * hurry).powi(2) * EFFORT / slide.powi(3),
                false if slime => 0.0864 * speed,
                false => 0.02 * speed * hurry * EFFORT,
            };
            let hops = !slime || !entity.body.on_ground;
            if !blocked && hops {
                entity.body.motion += ahead * push;
            }

            let front = Aabb::standing(pos, entity.body.width, entity.body.height).moved(ahead * 0.35);
            let wall = !world.is_free(&front) && entity.body.on_ground;
            let door = wall.then(|| front.blocks().find(|pos| world.block(*pos).is_door())).flatten();
            let leaps = slime && entity.body.on_ground && self.tick % 20 == id as i64 % 20;
            let entity = self.entities.get_mut(&id).unwrap();
            if wall || leaps {
                entity.body.motion.y = 0.42;
                entity.body.push_motion = true;
                self.bounce_sound(id, false);
            }

            let entity = self.entities.get_mut(&id).unwrap();
            if climbs && wall {
                entity.body.motion.y = 0.3;
            }

            if let Some(door) = door.filter(|_| !rules().wild.mobs_ignore_villages) {
                self.push_door(id, door);
            }
        }

        let (entity, world) = self.entity_and_world(id);
        if wet || hot {
            entity.body.motion.y += 0.05;
            entity.body.fall_distance = 0.0;
        }

        let before = entity.body.pos;
        entity.body.motion += current(world, entity.body.block()) * rules().bare.current_push;
        let friction = match (wet || hot, entity.body.on_ground) {
            (true, _) => 0.8,
            (_, true) => world.block(entity.body.block().down()).slipperiness() * 0.91,
            _ => 0.91,
        };
        slide(world, entity, 0.6);
        let chicken = entity.mob().unwrap().kind == MobKind::Chicken;
        let motion = &mut entity.body.motion;
        motion.x *= friction;
        motion.z *= friction;
        motion.y = (motion.y - [0.08, 0.02][(wet || hot) as usize]) * 0.98;
        if chicken && motion.y < 0.0 {
            motion.y *= 0.6;
        }

        let moved = entity.body.pos - before;
        let still = moved.horizontal() < 0.01;
        let rider = entity.body.rider;
        let landed = entity.body.on_ground.then(|| std::mem::take(&mut entity.body.fall_distance));
        let mob = entity.mob_mut().unwrap();
        mob.stuck = [0, mob.stuck + 1][(goal.is_some() && (still || blocked)) as usize];
        self.footsteps(id, moved);
        if let Some(distance) = landed.filter(|distance| *distance > 0.0) {
            self.bounce_sound(id, true);
            self.trample_landing(id, distance);
        }

        if let Some(distance) = landed.filter(|distance| *distance > 3.0) {
            let kind = self.entities[&id].mob().unwrap().kind;
            let felt = distance * [1.0, 0.5][(kind == MobKind::Horse) as usize];
            self.landing_dust(id, distance);
            self.fall_damage(id, felt);
            if let Some(rider) = rider.filter(|_| !rules().early.riders_land_softly) {
                self.fall_damage(rider, felt);
            }

            if let Some(rider) = rider.filter(|_| kind == MobKind::Pig && distance > 5.0) {
                self.award(rider, "flyPig");
            }
        }

        self.push_apart(id);
    }

    fn push_apart(&mut self, id: i32) {
        let body = &self.entities[&id].body;
        let area = body.aabb().grown(0.2, 0.0, 0.2);
        let near = self.living_in(body.dimension, |other| {
            other.id != id && other.vehicle != Some(id) && other.aabb().intersects(&area)
        });
        for other in near.into_iter().take(6) {
            let gap = self.entities[&id].body.pos - self.body(other).unwrap().pos;
            let distance = gap.x.abs().max(gap.z.abs());
            if distance < 0.01 {
                continue;
            }

            let push = Vec3::new(gap.x, 0.0, gap.z) * (0.05 / distance.sqrt().max(1.0) / distance.sqrt());
            self.entities.get_mut(&id).unwrap().body.motion += push;
        }
    }

    fn act_on_target(&mut self, id: i32) {
        let entity = &self.entities[&id];
        let mob = entity.mob().unwrap();
        let Some(target) = mob.target.and_then(|target| self.body(target)) else {
            self.mob_of(id).watching = 0;
            return self.defuse(id, false);
        };

        let (pos, spot, eyes) = (entity.body.pos, target.pos, target.eyes());
        let (victim, distance) = (target.id, spot.distance_squared(pos));
        let level = spot.y < pos.y + entity.body.height && spot.y + target.height > pos.y;
        let sees = self.world(entity.body.dimension).can_see(entity.body.eyes(), eyes);
        let gaze = self.players.get(&victim).map_or(eyes, |player| player.eyes());
        let (kind, width) = (mob.kind, entity.body.width);
        let ranged = shoots(mob);
        let armed = mob.gear[0].as_ref().map_or(0.0, |stack| items::attack_damage(stack.id));
        let lost = entity.living.as_ref().map_or(0.0, |living| 1.0 - living.health / living.max_health);
        let rage = (lost * 4.0).floor();
        let base = match (kind, mob.variant) {
            _ if mob.strength.is_some() => mob.strength.unwrap() as f32,
            (MobKind::Skeleton, _) => 4.0,
            (MobKind::Rabbit, KILLER_RABBIT) => 8.0,
            (MobKind::Zombie, _) if rules().fight.hurt_zombies_rage => mob.bite_damage() + rage,
            _ => mob.bite_damage(),
        };
        let damage = (base + armed) * [1.0, mob.size as f32 / 2.0][mob.is_slime() as usize];
        let within = match kind {
            _ if mob.is_slime() => sees && distance < (mob.size as f64 * SLIME_REACH).powi(2),
            _ if rules().wild.simple_minded.contains(&kind) => sees && level && distance < simple_reach(kind).powi(2),
            _ => distance < ((width * 2.0).powi(2) + 0.6).max(2.0),
        };
        let yaw = yaw_to(pos, spot);
        let height = match kind {
            MobKind::Skeleton => match rules().wild.archery.aims_at {
                Aimed::Feet => -0.2,
                Aimed::Eyes(below) => gaze.y - spot.y - below,
                Aimed::Chest => target.height / 3.0,
            },
            MobKind::Blaze => target.height / 2.0,
            _ if ranged => eyes.y - spot.y - 1.1,
            _ => eyes.y - spot.y,
        };
        let aim = spot.raised(height) - entity.body.eyes();
        let mob = self.mob_of(id);
        mob.watching = (mob.watching + 1) * sees as i32;
        let skilled = kind != MobKind::Skeleton || rules().wild.skilled_archers;
        if ranged && skilled && mob.watching == 1 {
            mob.cooldown = mob.cooldown.max(shooting_pause(kind, aim.length()));
        }

        let ready = mob.cooldown == 0 && (skilled || mob.watching >= AIMING);
        let body = &mut self.entities.get_mut(&id).unwrap().body;
        body.head = yaw;
        body.pitch = -(aim.y.atan2(aim.horizontal()).to_degrees() as f32);
        match kind {
            MobKind::Creeper => self.fuse(id, distance, sees),
            MobKind::Blaze if ready && distance < 4.0 => self.bite(id, victim, damage, pos),
            _ if ranged && sees && ready && distance < [100.0, 225.0][skilled as usize] => {
                self.entities.get_mut(&id).unwrap().body.yaw = yaw;
                if rules().primal.missiles_fly && self.loads(id) {
                    self.shoot_at(id, kind, aim);
                }
            }
            _ if ranged => {}
            _ => {
                if ready && within && damage > 0.0 {
                    self.bite(id, victim, damage, pos);
                }
            }
        }
    }

    fn bite(&mut self, id: i32, target: i32, damage: f32, from: Vec3) {
        let mob = self.entities.get_mut(&id).unwrap().mob_mut().unwrap();
        mob.cooldown = 20;
        let kind = mob.kind;
        let swings = mob.gear[0].is_some() && rules().wild.armed_mobs_swing.contains(&kind);
        if swings {
            self.send_viewers(id, false, wire().animation(id, packets::SWING));
        }

        let hit = self.hurt(
            target,
            Damage {
                cause: Cause::Attack,
                amount: damage,
                attacker: Some(id),
                by: None,
                from: Some(from),
            },
        );
        if !hit {
            return;
        }

        match kind {
            MobKind::IronGolem => {
                self.send_viewers(id, false, wire().status(id, 4));
                self.sound_from(id, "mob.irongolem.throw");
                let body = self.body_mut(target).unwrap();
                body.motion.y += 0.4;
                body.push_motion = true;
            }
            MobKind::Skeleton => self.add_effect(target, Effect::new(effects::WITHER, 0, 200)),
            MobKind::Zombie => self.pass_fire(id, target),
            _ => {}
        }

        if kind == MobKind::CaveSpider {
            let seconds = [0, 0, 7, 15][self.difficulty as usize];
            let poison = Effect::new(effects::POISON, 0, seconds * 20);
            self.add_effect(target, poison);
        }
    }

    fn pass_fire(&mut self, id: i32, target: i32) {
        let zombie = &self.entities[&id];
        let bare = zombie.mob().is_some_and(|mob| mob.gear[0].is_none());
        let burning = zombie.body.fire > 0 && bare && rules().wild.burning_zombies_ignite;
        let level = self.difficulty as i32;
        if burning && self.random.float() < level as f32 * 0.3 {
            self.ignite(target, level * 40, Some(id));
        }
    }

    fn defuse(&mut self, id: i32, sees: bool) {
        let mob = self.entities.get_mut(&id).unwrap().mob_mut().unwrap();
        let calms = sees || !rules().early.creepers_hold_their_breath;
        if mob.kind == MobKind::Creeper && mob.timer == 0 && calms {
            mob.fuse = (mob.fuse - 1).max(-1);
        }

        if mob.kind == MobKind::Blaze {
            mob.phase = 0;
        }
    }

    fn fuse(&mut self, id: i32, distance: f64, sees: bool) {
        let mob = self.entities.get_mut(&id).unwrap().mob_mut().unwrap();
        let lit = mob.fuse >= 0;
        let forced = mob.timer > 0;
        let power = [3.0, 6.0][(mob.variant > 0) as usize];
        if !forced && (!sees || distance > [9.0, 49.0][lit as usize]) {
            return self.defuse(id, sees);
        }

        mob.fuse += 1;
        let fuse = mob.fuse;
        let body = &self.entities[&id].body;
        let (dimension, pos) = (body.dimension, body.pos);
        if fuse == 0 {
            self.sound(dimension, pos, "creeper.primed", 1.0, 0.5);
        }

        if fuse < 30 {
            return;
        }

        self.entities.get_mut(&id).unwrap().body.removed = true;
        let blew = self.explode(Blast {
            dimension,
            spot: pos,
            power,
            fire: false,
            breaks: self.level.rule("mobGriefing"),
            source: Some(id),
            by: Some(id),
        });
        if !blew {
            self.entities.get_mut(&id).unwrap().body.removed = false;
            self.mob_of(id).fuse = 0;
        }
    }

    fn loads(&mut self, id: i32) -> bool {
        let mob = self.mob_of(id);
        if mob.kind != MobKind::Blaze {
            return true;
        }

        let shoots = (1..=BLAZE_SHOTS).contains(&mob.phase);
        (mob.phase, mob.cooldown) = match mob.phase {
            0 => (1, 60),
            _ if shoots => (mob.phase + 1, 6),
            _ => (0, 100),
        };

        shoots
    }

    fn shoot_at(&mut self, id: i32, kind: MobKind, aim: Vec3) {
        let skilled = rules().wild.skilled_archers;
        let power = [1.0, bow_power(aim.length())][skilled as usize];
        let entity = self.entities.get_mut(&id).unwrap();
        let steady = kind == MobKind::Skeleton && rules().wild.steady_archers;
        let raise = match kind {
            MobKind::Skeleton => [-0.1, 1.3][steady as usize],
            _ => 0.0,
        };
        let ahead = match kind {
            MobKind::Skeleton => bow_hand(aim, entity.body.yaw),
            _ => Vec3::ZERO,
        };
        let (dimension, from) = (entity.body.dimension, entity.body.eyes().raised(raise) + ahead);
        let aim = aim.raised(-raise);
        let mob = entity.mob_mut().unwrap();
        if kind != MobKind::Blaze {
            mob.cooldown = shooting_pause(kind, aim.length());
        }

        let lift = aim.horizontal() * 0.2;
        let spread = match kind {
            MobKind::Skeleton if skilled => 14.0 - self.difficulty as f64 * 4.0,
            MobKind::Skeleton | MobKind::SnowMan => 12.0,
            _ => 8.0,
        };
        let mut wobble = || self.random.gaussian() * 0.0075 * spread;
        let direction = (aim + Vec3::new(0.0, lift, 0.0)).normalized() + Vec3::new(wobble(), wobble(), wobble());
        let (projectile, speed, sound) = match kind {
            MobKind::Skeleton => {
                let bow = self.entities[&id].mob().and_then(|mob| mob.gear[0].clone());
                let level = |id: i16| bow.as_ref().map_or(0, |bow| bow.enchantment(id));
                let luck = self.random.gaussian() * 0.25 + self.difficulty as f64 * 0.11;
                let luck = [0.0, luck][skilled as usize];
                let extra = [0.0, 0.5 + level(48) as f64 * 0.5][(level(48) > 0) as usize];
                let arrow = Arrow {
                    damage: power * 2.0 + luck + extra,
                    punch: level(49) as i32,
                    critical: false,
                    can_pick_up: false,
                    stuck_in: None,
                    stuck_ticks: 0,
                };
                (EntityKind::Arrow(arrow), [1.6, 0.6][steady as usize], "random.bow")
            }
            MobKind::Blaze => {
                let stack = ItemStack::new(items::FIRE_CHARGE, 1, 0);
                let fire = EntityKind::Thrown {
                    kind: Thrown::SmallFireball,
                    stack,
                };
                (fire, 0.1, "mob.ghast.fireball")
            }
            MobKind::SnowMan => {
                let stack = ItemStack::new(items::SNOWBALL, 1, 0);
                let ball = EntityKind::Thrown {
                    kind: Thrown::Snowball,
                    stack,
                };
                (ball, 1.6, "random.bow")
            }
            _ => {
                let damage = [16428, 16388, 16394][self.random.below(3) as usize];
                let stack = ItemStack::new(items::POTION, 1, damage);
                (
                    EntityKind::Thrown {
                        kind: Thrown::Potion,
                        stack,
                    },
                    0.75,
                    "random.bow",
                )
            }
        };
        let motion = match kind {
            MobKind::Blaze => {
                let drift = aim.length().sqrt() * 0.5;
                let mut astray = || self.random.gaussian() * drift;

                (aim + Vec3::new(astray(), 0.0, astray())).normalized() * speed
            }
            _ => direction * speed,
        };
        let bow = self.entities[&id].mob().and_then(|mob| mob.gear[0].clone());
        let shot = self.shoot(dimension, from, motion, projectile, Some(id));
        if kind != MobKind::Skeleton || self.may_loose(id, &bow, shot, 0.8) {
            self.sound(dimension, from, sound, 1.0, 1.0);
        }
    }

    fn despawn(&mut self, id: i32) {
        let entity = &self.entities[&id];
        let mob = entity.mob().unwrap();
        let (dimension, pos) = (entity.body.dimension, entity.body.pos);
        let peaceful = mob.kind == MobKind::Slime && rules().wild.slimes_like_peace;
        if self.difficulty == 0 && mob.is_monster() && !peaceful {
            self.entities.get_mut(&id).unwrap().body.removed = true;
            return;
        }

        let wild = mob.kind == MobKind::Bat || mob.kind == MobKind::Squid && !rules().wild.squids_stay;
        let strays = rules().wild.vanishing.contains(&mob.kind) && entity.body.age > rules().wild.vanishing_after;
        let monster = mob.is_monster();
        let hostile = monster || wild || strays;
        let kept = mob.persistent || mob.owner.is_some() || mob.leash.is_some() || entity.body.rider.is_some();
        let lingers = rules().wild.lingering.contains(&mob.kind);
        if kept || lingers || entity.body.name.is_some() || !hostile {
            return;
        }

        let players = self.players.values().filter(|player| player.body.dimension == dimension);
        let gaps = players.map(|player| player.body.pos.distance_squared(pos));
        let closest = gaps.reduce(f64::min).unwrap_or(0.0);
        let far = closest > DESPAWN_FAR * DESPAWN_FAR;
        let leaves = self.random.below(800) == 0;
        let light = self.world(dimension).light_at(BlockPos::containing(pos), self.sky_darkness());
        let entity = self.entities.get_mut(&id).unwrap();
        let mob = entity.mob_mut().unwrap();
        mob.lonely = match closest > DESPAWN_NEAR * DESPAWN_NEAR {
            true if monster && light >= 12 => mob.lonely + 3,
            true => mob.lonely + 1,
            false => 0,
        };
        let bored = mob.lonely > PATIENCE && leaves;
        entity.body.removed |= far || bored;
    }

    pub fn split_slime(&mut self, id: i32, dimension: Dimension, pos: Vec3, kind: MobKind, size: i32) {
        let count = self.random.between(2, 4);
        let count = fire!(self, "slime", id, count).map_or(count, |reply| reply.number());
        for _ in 0..count {
            let mut child = Mob::new(kind, &mut self.random);
            child.size = size;
            let shift = Vec3::new(self.random.double() - 0.5, 0.5, self.random.double() - 0.5);
            let child = self.spawn(dimension, pos + shift, Vec3::ZERO, EntityKind::Mob(Box::new(child)));
            self.announce(child, "SLIME_SPLIT");
        }
    }

    pub fn spawn_mobs(&mut self) {
        if self.players.is_empty() || !self.level.rule("doMobSpawning") {
            return;
        }

        let ids: Vec<i32> =
            self.players.values().filter(|player| !player.is_spectator()).map(|player| player.id()).collect();
        if self.config.world.monsters && self.difficulty > 0 {
            ids.iter().for_each(|id| self.spawn_near(*id, true));
        }

        let restless = rules().wild.fauna.animals_everywhere;
        if self.config.world.animals && (restless || self.tick % 100 == 0) {
            ids.iter().for_each(|id| self.spawn_near(*id, false));
        }
    }

    fn spawn_near(&mut self, id: i32, hostile: bool) {
        let player = &self.players[&id];
        let (dimension, middle) = (player.body.dimension, player.body.pos);
        let near = self.entities.values().filter(|entity| {
            let counted = entity.mob().is_some_and(|mob| match hostile {
                true => mob.is_monster(),
                false => mob.is_animal(),
            });
            let gap = entity.body.pos - middle;
            counted && entity.body.dimension == dimension && gap.x.abs().max(gap.z.abs()) < CROWD_REACH
        });
        if near.count() >= self.limits[[ANIMALS, MONSTERS][hostile as usize]] as usize {
            return;
        }

        let middle = BlockPos::containing(middle);
        if hostile || rules().wild.fauna.animals_everywhere {
            return self.spawn_around(dimension, middle, hostile);
        }

        let column = middle.offset(self.random.between(-64, 64), 0, self.random.between(-64, 64));
        self.spawn_pack(dimension, column, false);
    }

    fn spawn_around(&mut self, dimension: Dimension, middle: BlockPos, hostile: bool) {
        let Fauna {
            reach, tries_per_herd, ..
        } = rules().wild.fauna;
        let span = -reach..=reach;
        for (dx, dz) in span.clone().flat_map(|dx| span.clone().map(move |dz| (dx, dz))) {
            if self.random.below(tries_per_herd) > 0 {
                continue;
            }

            let corner = BlockPos::new(((middle.x >> 4) + dx) * 16, 0, ((middle.z >> 4) + dz) * 16);
            let column = corner.offset(self.random.below(16), 0, self.random.below(16));
            self.spawn_pack(dimension, column, hostile);
        }
    }

    fn spawn_pack(&mut self, dimension: Dimension, column: BlockPos, hostile: bool) {
        let world = self.world(dimension);
        if !world.is_ready(ChunkPos::new(column.x >> 4, column.z >> 4)) {
            return;
        }

        let top = world.height(column.x, column.z);
        let y = match hostile {
            true if rules().saves == Saves::Sections => self.random.below((top / 16 + 1) * 16),
            true => self.random.below(128),
            false => top,
        };
        let pos = BlockPos::new(column.x, y, column.z);
        if self.world(dimension).block(pos).is_cube() {
            return;
        }

        let Some(herd) = self.pick_herd(dimension, pos, hostile) else {
            return;
        };

        let mut left = self.random.between(herd.pack[0], herd.pack[1]);
        let mut spot = pos;
        for step in 0..ROUNDS * STEPS {
            if step % STEPS == 0 {
                spot = pos;
            }

            let (dx, dz) = (self.sway(), self.sway());
            spot = spot.offset(dx, 0, dz);
            left -= self.try_spawn(dimension, spot, herd.kind, hostile) as i32;
            if left <= 0 {
                return;
            }
        }
    }

    fn sway(&mut self) -> i32 {
        self.random.below(6) - self.random.below(6)
    }

    fn pick_herd(&mut self, dimension: Dimension, pos: BlockPos, hostile: bool) -> Option<Herd> {
        const BATS: Herd = herds::herd(MobKind::Bat, 1, [1, 4]);
        const SQUIDS: Herd = herds::herd(MobKind::Squid, 1, [1, 4]);
        const GUARDIANS: Herd = herds::herd(MobKind::Guardian, 1, [1, 3]);
        const WITCH: Herd = herds::herd(MobKind::Witch, 1, [1, 1]);

        let world = self.world(dimension);
        let biome = world.biome(pos.x, pos.z) & 127;
        let (inside, floor) = (world.block(pos), world.block(pos.down()));
        let bats = || self.entities.values().filter(|entity| entity.mob().is_some_and(|mob| mob.kind == MobKind::Bat));
        if hostile && dimension == Dimension::Overworld && pos.y < 60 && self.random.below(BATS_EVERY) == 0 {
            let free = bats().count() < self.limits[AMBIENT] as usize;

            return herds::choose(&[BATS][..free as usize], &mut self.random);
        }

        let herds = match (dimension, hostile) {
            (Dimension::Overworld, true) if inside.is_water() => {
                Vec::from_iter(self.in_monument(pos).then_some(GUARDIANS))
            }
            (Dimension::Overworld, true) if biome == SWAMP && floor == HUT_FLOOR => vec![WITCH],
            (Dimension::Overworld, true) => herds::monsters(biome),
            (Dimension::Overworld, false) if floor.is_water() => vec![SQUIDS],
            (Dimension::Overworld, false) => herds::animals(biome),
            (Dimension::Nether, true) => herds::nether(floor.id() == blocks::NETHER_BRICK).to_vec(),
            (Dimension::End, true) => herds::end().to_vec(),
            _ => Vec::new(),
        };

        herds::choose(&herds, &mut self.random)
    }

    fn slimes_like(&mut self, pos: BlockPos, dark: bool) -> bool {
        let fauna = &rules().wild.fauna;
        let moonlight = [1.0, self.moonlight()][rules().wild.slimes_follow_moon as usize];
        let marsh = self.world(Dimension::Overworld).biome(pos.x, pos.z) & 127 == SWAMP;
        if fauna.slimes_like_swamps && marsh && (51..70).contains(&pos.y) && dark {
            return self.random.float() < 0.5 && self.random.float() < moonlight;
        }

        let home = is_slime_chunk(self.level.seed, pos.x >> 4, pos.z >> 4);

        home && pos.y < fauna.slime_ceiling && self.random.below(10) == 0
    }

    pub fn monster_fits(&mut self, dimension: Dimension, pos: BlockPos, kind: MobKind) -> bool {
        let dark = self.world(dimension).light_at(pos, self.sky_darkness()) <= self.random.below(8) as u8;
        let covered = self.world(dimension).sky_light_at(pos) <= self.random.below(32) as u8;

        match kind {
            MobKind::Slime => self.slimes_like(pos, dark),
            MobKind::Ghast => self.random.below(20) == 0,
            _ => dark && covered || dimension != Dimension::Overworld,
        }
    }

    fn in_monument(&self, pos: BlockPos) -> bool {
        let world = self.world(Dimension::Overworld);
        let below = (1..24).map(|down| world.block(pos.offset(0, -down, 0))).find(|state| !state.is_water());

        below.is_some_and(|state| matches!(state.id(), blocks::PRISMARINE | blocks::SEA_LANTERN))
    }

    pub fn spawn_wild(&mut self, dimension: Dimension, spot: Vec3, kind: MobKind) -> i32 {
        let mob = self.wild_mob(dimension, spot, kind);
        let id = self.spawn(dimension, spot, Vec3::ZERO, EntityKind::Mob(Box::new(mob)));
        self.add_jockey(id);

        id
    }

    pub fn wild_mob(&mut self, dimension: Dimension, spot: Vec3, kind: MobKind) -> Mob {
        let withers = kind == MobKind::Skeleton && dimension == Dimension::Nether && self.random.below(5) > 0;
        let mut mob = match withers {
            true => Mob::with_variant(kind, WITHER_SKELETON, &mut self.random),
            false => Mob::new(kind, &mut self.random),
        };
        let undead = matches!(kind, MobKind::Zombie | MobKind::PigZombie);
        if undead && rules().wild.baby_zombies && self.random.below(20) == 0 {
            mob.growth = -1;
        }

        if kind == MobKind::Rabbit && self.random.below(2500) == 0 && self.difficulty > 0 {
            mob.variant = KILLER_RABBIT;
        }

        self.outfit(&mut mob, dimension, spot);

        mob
    }

    pub fn add_jockey(&mut self, id: i32) {
        let entity = &self.entities[&id];
        let (dimension, pos) = (entity.body.dimension, entity.body.pos);
        let mob = entity.mob().unwrap();
        let baby = mob.is_baby() && mob.kind == MobKind::Zombie;
        let (kind, odds, carries) = match mob.kind {
            MobKind::Spider => (MobKind::Skeleton, 100, true),
            MobKind::Zombie if baby && rules().wild.chicken_jockeys => (MobKind::Chicken, 20, false),
            _ => return,
        };
        if self.random.below(odds) != 0 {
            return;
        }

        let other = self.wild_mob(dimension, pos, kind);
        let other = self.spawn(dimension, pos, Vec3::ZERO, EntityKind::Mob(Box::new(other)));
        if !self.announce(other, "JOCKEY") {
            return;
        }

        match carries {
            true => self.mount(other, id),
            false => self.mount(id, other),
        }
    }

    fn try_spawn(&mut self, dimension: Dimension, pos: BlockPos, kind: MobKind, hostile: bool) -> bool {
        let mut mob = self.wild_mob(dimension, pos.middle(), kind);
        let swims = mob.moves() == Moves::Swims;
        let (width, height) = mob.size();
        let spot = pos.middle();
        let world = self.world(dimension);
        let ground = world.block(pos.down());
        let lit = match hostile {
            true => self.monster_fits(dimension, pos, kind),
            false if swims => ground.is_water(),
            false => {
                let soil = matches!(ground.id(), blocks::GRASS | blocks::MYCELIUM);
                soil && self.world(dimension).light_at(pos, 0) > 8
            }
        };
        let world = self.world(dimension);
        let wet = world.block(pos).is_liquid() && ground.is_water();
        let free = world.is_free(&Aabb::standing(spot, width, height)) && (swims || !world.block(pos).is_liquid());
        let firm = ground.is_cube() || swims && (wet || ground.is_water()) || mob.moves() == Moves::Flies;
        let near = self.players.values().any(|player| player.body.pos.distance_squared(spot) < 576.0);
        if !lit || !free || !firm || ground.id() == blocks::BEDROCK || hostile && near {
            return false;
        }

        mob.persistent = !hostile && !swims && !rules().wild.vanishing.contains(&kind);
        let id = self.spawn(dimension, spot, Vec3::ZERO, EntityKind::Mob(Box::new(mob)));
        let yaw = self.random.float() * 360.0;
        let body = &mut self.entities.get_mut(&id).unwrap().body;
        body.yaw = yaw;
        body.head = yaw;
        if self.announce(id, "NATURAL") {
            self.add_jockey(id);
        }

        true
    }

    fn push_door(&mut self, id: i32, pos: BlockPos) {
        let dimension = self.entities[&id].body.dimension;
        let state = self.world(dimension).block(pos);
        let lower = [pos, pos.down()][(state.meta() & 8 != 0) as usize];
        let bottom = self.world(dimension).block(lower);
        let kind = self.mob_of(id).kind;
        let closed = state.id() != blocks::IRON_DOOR && bottom.is_door() && bottom.meta() & 4 == 0;
        if closed && kind == MobKind::Villager {
            return self.turn_door(dimension, lower, None);
        }

        if !closed || kind != MobKind::Zombie || self.mob_of(id).target.is_none() {
            return;
        }

        let mob = self.mob_of(id);
        mob.phase += 1;
        let hits = mob.phase;
        if hits % 20 == 0 {
            self.world_event(dimension, lower, 1010, 0, None);
        }

        if hits >= 240 && self.difficulty == 3 {
            self.mob_of(id).phase = 0;
            if refused!(self, "break_door", id, Spot(dimension, lower)) {
                return;
            }

            self.world_event(dimension, lower, 1012, 0, None);
            self.change_block(dimension, lower, crate::data::blocks::BlockState::AIR);
        }
    }

    pub fn swap_held(&mut self, id: i32, replacement: ItemStack) {
        let player = self.players.get_mut(&id).unwrap();
        if player.is_creative() {
            return;
        }

        player.inventory.take_held(1);
        if player.inventory.held_item().is_none() {
            *player.inventory.held_mut() = Some(replacement);
            return;
        }

        self.give(id, replacement);
    }

    pub fn spawn_mob(&mut self, dimension: Dimension, pos: Vec3, kind: MobKind) -> i32 {
        let mut mob = Mob::new(kind, &mut self.random);
        mob.persistent = true;

        self.spawn(dimension, pos, Vec3::ZERO, EntityKind::Mob(Box::new(mob)))
    }
}

fn bow_power(distance: f64) -> f64 {
    (distance / 15.0).clamp(0.1, 1.0)
}

fn bow_hand(aim: Vec3, yaw: f32) -> Vec3 {
    if rules().wild.archery.shoots_from_ahead {
        return Vec3::new(aim.x, 0.0, aim.z).normalized();
    }

    let (sin, cos) = (yaw as f64).to_radians().sin_cos();

    Vec3::new(-cos, 0.0, -sin) * 0.16
}

fn shooting_pause(kind: MobKind, distance: f64) -> i32 {
    match kind {
        MobKind::Blaze => 0,
        MobKind::Skeleton if rules().wild.skilled_archers => (20.0 + bow_power(distance) * 40.0) as i32,
        MobKind::SnowMan => 20,
        MobKind::Skeleton if rules().wild.steady_archers => 30,
        _ => 60,
    }
}

fn simple_reach(kind: MobKind) -> f64 {
    match kind {
        MobKind::Silverfish => 1.2,
        MobKind::Wolf => 1.5,
        _ => rules().wild.simple_reach,
    }
}

fn shoots(mob: &Mob) -> bool {
    let bow = mob.gear[0].as_ref().is_some_and(|stack| stack.id == items::BOW);

    matches!(mob.kind, MobKind::Blaze | MobKind::Witch | MobKind::SnowMan) || mob.kind == MobKind::Skeleton && bow
}

pub fn looks_at(player: &super::player::Player, spot: Vec3) -> bool {
    let gap = spot - player.eyes();
    let masked = player.inventory.armor()[0].as_ref().is_some_and(|stack| stack.id == blocks::PUMPKIN as i16);
    let look = player.look();
    let aim = gap.normalized();
    let facing = look.x * aim.x + look.y * aim.y + look.z * aim.z;

    !masked && facing > 1.0 - 0.025 / gap.length()
}

pub fn mob_names() -> impl Iterator<Item = &'static str> {
    MOBS.iter().map(|info| info.name)
}
