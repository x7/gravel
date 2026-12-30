use super::Game;
use super::combat::{Cause, Damage};
use super::entity::{EntityKind, Thrown};
use super::mob::{ELDER, MobKind};
use super::movement::in_water;
use super::physics::slide;
use crate::data::effects::{self, Effect};
use crate::data::items;
use crate::item::ItemStack;
use crate::net::packets;
use crate::world::position::{BlockPos, Vec3};

const LASER_TICKS: i32 = 80;

impl Game {
    pub fn tick_flyer(&mut self, id: i32) {
        match self.mob_of(id).kind {
            MobKind::Ghast => self.tick_ghast(id),
            MobKind::Bat => self.tick_bat(id),
            MobKind::Squid => self.tick_squid(id),
            MobKind::Guardian => self.tick_guardian(id),
            _ => {}
        }
    }

    fn random_spot(&mut self, id: i32, range: f64) -> Vec3 {
        let mut shift = || (self.random.double() * 2.0 - 1.0) * range;
        let by = Vec3::new(shift(), shift(), shift());

        self.entities[&id].body.pos + by
    }

    fn glide(&mut self, id: i32, drag: f64) {
        let (entity, world) = self.entity_and_world(id);
        slide(world, entity, 0.0);
        entity.body.motion = entity.body.motion * drag;
        entity.body.fall_distance = 0.0;
        if entity.body.motion.horizontal() > 0.01 {
            let yaw = (-entity.body.motion.x).atan2(entity.body.motion.z).to_degrees() as f32;
            entity.body.yaw = yaw;
            entity.body.head = yaw;
        }
    }

    fn drift_to_goal(&mut self, id: i32, range: f64, push: f64) {
        let pos = self.entities[&id].body.pos;
        let mob = self.entities[&id].mob().unwrap();
        let far = mob.wander.is_none_or(|goal| !(1.0..range * range * 8.0).contains(&goal.distance_squared(pos)));
        if far || mob.stuck > 60 || self.random.below(200) == 0 {
            let goal = self.random_spot(id, range);
            let mob = self.mob_of(id);
            mob.wander = Some(goal);
            mob.stuck = 0;
        }

        let body = &self.entities[&id].body;
        let goal = self.entities[&id].mob().unwrap().wander.unwrap();
        let clear = self.world(body.dimension).can_see(body.pos, goal);
        let body = &mut self.entities.get_mut(&id).unwrap().body;
        if clear {
            body.motion += (goal - pos).normalized() * push;
        }

        self.mob_of(id).stuck += 1 + !clear as i32 * 10;
    }

    fn tick_ghast(&mut self, id: i32) {
        self.drift_to_goal(id, 16.0, 0.1 / 5.0);
        self.glide(id, 0.91);
        let entity = &self.entities[&id];
        let target = entity.mob().unwrap().target.and_then(|target| self.body(target));
        let shot = target.filter(|target| {
            let near = target.pos.distance_squared(entity.body.pos) < 4096.0;
            near && self.world(target.dimension).can_see(entity.body.eyes(), target.eyes())
        });
        let Some(spot) = shot.map(|target| target.pos.raised(target.height / 2.0)) else {
            let mob = self.mob_of(id);
            mob.timer = (mob.timer - 1).max(0);
            mob.phase = 0;
            return;
        };

        let body = &mut self.entities.get_mut(&id).unwrap().body;
        let (dimension, from) = (body.dimension, body.pos.raised(body.height / 2.0 + 0.5));
        let aim = spot - from;
        body.yaw = (-aim.x).atan2(aim.z).to_degrees() as f32;
        body.head = body.yaw;
        let mob = self.mob_of(id);
        mob.timer += 1;
        mob.phase = (mob.timer > 10) as i32;
        let ready = mob.timer;
        if ready == 10 {
            self.world_event(dimension, BlockPos::containing(from), 1007, 0, None);
        }

        if ready < 20 {
            return;
        }

        self.mob_of(id).timer = -40;
        self.world_event(dimension, BlockPos::containing(from), 1008, 0, None);
        let start = from + aim.normalized() * 4.0;
        self.fireball(id, start, spot - start, Thrown::Fireball, 0);
    }

    pub fn fireball(&mut self, id: i32, from: Vec3, aim: Vec3, kind: Thrown, charge: i16) -> i32 {
        let dimension = self.entities[&id].body.dimension;
        let mut wobble = || self.random.gaussian() * 0.02;
        let motion = aim.normalized() + Vec3::new(wobble(), wobble(), wobble());
        let stack = ItemStack::new(items::FIRE_CHARGE, 1, charge);

        self.shoot(dimension, from, motion * 0.1, EntityKind::Thrown { kind, stack }, Some(id))
    }

    fn tick_bat(&mut self, id: i32) {
        let entity = &self.entities[&id];
        let pos = entity.body.pos;
        let world = self.world(entity.body.dimension);
        let roof = world.block(BlockPos::containing(pos.raised(1.0))).is_cube();
        let watched = self.players.values().any(|player| player.body.pos.distance_squared(pos) < 16.0);
        let hanging = entity.mob().unwrap().phase > 0;
        if hanging && roof && !watched {
            self.entities.get_mut(&id).unwrap().body.motion = Vec3::ZERO;
            return;
        }

        let settles = !hanging && roof && !watched && self.random.below(100) == 0;
        self.mob_of(id).phase = settles as i32;
        self.drift_to_goal(id, 7.0, 0.06);
        let flutter = (self.random.double() - 0.45) * 0.1;
        self.entities.get_mut(&id).unwrap().body.motion.y += flutter;
        self.glide(id, 0.85);
    }

    fn tick_squid(&mut self, id: i32) {
        let entity = &self.entities[&id];
        let wet = in_water(self.world(entity.body.dimension), &entity.body);
        if !wet {
            let body = &mut self.entities.get_mut(&id).unwrap().body;
            body.motion.y -= 0.08;
            return self.glide(id, 0.9);
        }

        if self.random.below(50) == 0 || self.mob_of(id).wander.is_none() {
            let angle = self.random.double() * std::f64::consts::TAU;
            let rise = self.random.double() * 0.2 - 0.1;
            self.mob_of(id).wander = Some(Vec3::new(angle.cos() * 0.2, rise, angle.sin() * 0.2));
        }

        let heading = self.mob_of(id).wander.unwrap();
        let (entity, world) = self.entity_and_world(id);
        entity.body.motion = heading * (0.6 + (entity.body.age as f64 / 10.0).sin() * 0.4);
        let surface = !world.block_at(entity.body.pos.raised(1.0)).is_water();
        if surface {
            entity.body.motion.y = entity.body.motion.y.min(-0.02);
        }

        self.glide(id, 0.9);
    }

    fn tick_guardian(&mut self, id: i32) {
        let entity = &self.entities[&id];
        let (dimension, pos) = (entity.body.dimension, entity.body.pos);
        let elder = entity.mob().unwrap().variant == ELDER;
        let wet = in_water(self.world(dimension), &entity.body);
        if elder && entity.body.age % 1200 == id as i64 % 1200 {
            self.curse_miners(id);
        }

        let target = self.entities[&id].mob().unwrap().target;
        let spot = target.and_then(|target| self.body(target)).map(|body| (body.pos, body.eyes()));
        let sees = spot.filter(|(spot, eyes)| {
            spot.distance_squared(pos) < 225.0 && self.world(dimension).can_see(self.entities[&id].body.eyes(), *eyes)
        });
        if !wet {
            let flop = (self.random.double() - 0.5) * 0.4;
            let body = &mut self.entities.get_mut(&id).unwrap().body;
            body.motion.y = [body.motion.y - 0.08, 0.5][body.on_ground as usize];
            body.motion.x += flop * body.on_ground as i32 as f64;
            return self.glide(id, 0.9);
        }

        let Some((spot, _)) = sees else {
            self.mob_of(id).phase = 0;
            self.drift_to_goal(id, 7.0, 0.01);
            return self.glide(id, 0.9);
        };

        let aim = spot - pos;
        let body = &mut self.entities.get_mut(&id).unwrap().body;
        body.yaw = (-aim.x).atan2(aim.z).to_degrees() as f32;
        body.head = body.yaw;
        let mob = self.mob_of(id);
        mob.phase += 1;
        let charge = mob.phase;
        if charge == 10 {
            self.send_viewers(id, false, packets::status(id, 21));
        }

        self.glide(id, 0.9);
        if charge >= LASER_TICKS - 20 * elder as i32 {
            self.mob_of(id).phase = 0;
            self.fire_laser(id, target.unwrap(), elder);
        }
    }

    fn fire_laser(&mut self, id: i32, target: i32, elder: bool) {
        let magic = 1.0 + [0.0, 2.0][(self.difficulty == 3) as usize] + [0.0, 2.0][elder as usize];
        let from = Some(self.entities[&id].body.pos);
        for (cause, amount) in [(Cause::Magic, magic), (Cause::Attack, [6.0, 8.0][elder as usize])] {
            if let Some(living) = self.living_mut(target) {
                living.resistant = 0;
            }

            self.hurt(
                target,
                Damage {
                    cause,
                    amount,
                    attacker: Some(id),
                    by: None,
                    from,
                },
            );
        }
    }

    fn curse_miners(&mut self, id: i32) {
        let body = &self.entities[&id].body;
        let (dimension, pos) = (body.dimension, body.pos);
        let near: Vec<i32> = self
            .players
            .values()
            .filter(|player| player.mode.is_vulnerable() && player.body.dimension == dimension)
            .filter(|player| player.body.pos.distance_squared(pos) < 2500.0)
            .map(|player| player.id())
            .collect();
        for player in near {
            if self.living(player).unwrap().level(effects::MINING_FATIGUE) >= 3 {
                continue;
            }

            self.players[&player].send(packets::game_state(10, 0.0));
            self.add_effect(player, Effect::new(effects::MINING_FATIGUE, 2, 6000));
        }
    }
}
