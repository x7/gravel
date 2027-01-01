use super::Game;
use super::chunks::{ISLAND, ISLAND_RADIUS};
use super::combat::{Cause, Damage};
use super::entity::{EntityKind, Thrown};
use super::explosion::Blast;
use super::mob::{Mob, MobKind};
use super::physics::slide;
use crate::data::blocks::{self, BlockState};
use crate::version::wire;
use crate::world::Dimension;
use crate::world::position::{BlockPos, Vec3};

const WITHER_BIRTH: i32 = 220;
const DRAGON_FALL: i32 = 200;
const DRAGON_SPEED: f64 = 0.65;

fn is_boss_proof(state: BlockState) -> bool {
    let tough = matches!(
        state.id(),
        blocks::OBSIDIAN
            | blocks::END_STONE
            | blocks::BEDROCK
            | blocks::BARRIER
            | blocks::COMMAND_BLOCK
            | blocks::END_PORTAL
            | blocks::END_PORTAL_FRAME
            | blocks::IRON_BARS
            | blocks::FIRE
    );

    state.is_air() || state.is_liquid() || tough
}

fn yaw_of(aim: Vec3) -> f32 {
    (-aim.x).atan2(aim.z).to_degrees() as f32
}

impl Game {
    pub fn summon_wither(&mut self, dimension: Dimension, spot: Vec3) {
        let mut wither = Mob::new(MobKind::Wither, &mut self.random);
        wither.persistent = true;
        wither.timer = WITHER_BIRTH;
        let id = self.spawn(dimension, spot, Vec3::ZERO, EntityKind::Mob(Box::new(wither)));
        self.living_mut(id).unwrap().health = 100.0;
        if self.announce(id, "BUILD_WITHER") {
            self.award_near(dimension, spot, 50.0, "spawnWither");
        }
    }

    pub fn tick_boss(&mut self, id: i32) {
        let living = self.living_mut(id).unwrap();
        living.resistant = (living.resistant - 1).max(0);
        let dead = living.is_dead();
        match (self.mob_of(id).kind, dead) {
            (MobKind::Dragon, true) => self.dragon_falls(id),
            (MobKind::Dragon, false) => self.tick_dragon(id),
            _ if self.difficulty == 0 => self.entities.get_mut(&id).unwrap().body.removed = true,
            (_, true) => self.tick_corpse(id),
            _ => self.tick_wither(id),
        }
    }

    fn tick_wither(&mut self, id: i32) {
        self.tick_effects(id);
        if self.is_being_born(id) {
            return;
        }

        let entity = &self.entities[&id];
        let (dimension, pos, age) = (entity.body.dimension, entity.body.pos, entity.body.age);
        let living = entity.living.as_ref().unwrap();
        let weak = living.health <= living.max_health / 2.0;
        if age % 20 == 0 {
            self.heal(id, 1.0, "REGEN");
        }

        if self.mob_of(id).phase > 0 {
            self.mob_of(id).phase -= 1;
            if self.mob_of(id).phase == 0 {
                self.smash_around(id);
            }
        }

        if age % 10 == 0 {
            let target = self.nearest_prey(id);
            self.set_target(id, target, "CLOSEST_ENTITY");
        }

        let target = self.mob_of(id).target;
        let spot = target.and_then(|target| self.body(target)).map(|body| body.pos);
        let (entity, world) = self.entity_and_world(id);
        let motion = &mut entity.body.motion;
        motion.y *= 0.6;
        if let Some(spot) = spot {
            let gap = spot - pos;
            let below = pos.y < spot.y || !weak && pos.y < spot.y + 5.0;
            if below {
                motion.y = motion.y.max(0.0) + (0.5 - motion.y.max(0.0)) * 0.6;
            }

            if gap.horizontal() > 3.0 {
                let ahead = Vec3::new(gap.x, 0.0, gap.z).normalized() * 0.5;
                motion.x += (ahead.x - motion.x) * 0.6;
                motion.z += (ahead.z - motion.z) * 0.6;
            }

            entity.body.yaw = yaw_of(gap);
            entity.body.head = entity.body.yaw;
        }

        slide(world, entity, 0.0);
        entity.body.motion = entity.body.motion * 0.91;
        if let Some(target) = target.filter(|_| age % 40 == 0) {
            self.shoot_skull(id, target, 0);
        }

        if age % 30 == 15 {
            self.side_heads(id, dimension, pos);
        }
    }

    fn is_being_born(&mut self, id: i32) -> bool {
        let mob = self.mob_of(id);
        if mob.timer <= 0 {
            return false;
        }

        mob.timer -= 1;
        let left = mob.timer;
        if left % 10 == 0 {
            self.heal(id, 10.0, "WITHER_SPAWN");
        }

        if left > 0 {
            return true;
        }

        let body = &self.entities[&id].body;
        let (dimension, spot, pos) = (body.dimension, body.eyes(), body.block());
        self.explode(Blast {
            dimension,
            spot,
            power: 7.0,
            fire: false,
            breaks: self.level.rule("mobGriefing"),
            source: Some(id),
            by: Some(id),
        });
        self.send_all(wire().world_event(1013, pos, 0));

        true
    }

    fn nearest_prey(&self, id: i32) -> Option<i32> {
        let body = &self.entities[&id].body;
        let near = self.living_in(body.dimension, |other| {
            let player = self.players.get(&other.id);
            let mob = self.entities.get(&other.id).and_then(|entity| entity.mob());
            let fair =
                player.is_none_or(|player| player.mode.is_vulnerable()) && mob.is_none_or(|mob| !mob.is_undead());
            fair && other.id != id && other.pos.distance_squared(body.pos) < 1600.0
        });
        let distance = |target: &i32| self.body(*target).unwrap().pos.distance_squared(body.pos);

        near.into_iter().min_by(|one, two| distance(one).total_cmp(&distance(two)))
    }

    fn side_heads(&mut self, id: i32, dimension: Dimension, pos: Vec3) {
        let near = self.living_in(dimension, |other| other.id != id && other.pos.distance_squared(pos) < 400.0);
        let prey: Vec<i32> = near
            .into_iter()
            .filter(|other| self.players.get(other).is_none_or(|player| player.mode.is_vulnerable()))
            .filter(|other| {
                let mob = self.entities.get(other).and_then(|entity| entity.mob());
                mob.is_none_or(|mob| !mob.is_undead())
            })
            .collect();
        for head in 1..3 {
            let pick = self.random.below(prey.len() as i32) as usize;
            if let Some(target) = prey.get(pick) {
                self.shoot_skull(id, *target, head);
            }
        }
    }

    fn shoot_skull(&mut self, id: i32, target: i32, head: i32) {
        let body = &self.entities[&id].body;
        let side = Vec3::looking(body.yaw + 90.0, 0.0) * [0.0, 1.3, -1.3][head as usize];
        let from = body.pos.raised([3.0, 2.2, 2.2][head as usize]) + side;
        let (dimension, pos) = (body.dimension, body.block());
        let Some(goal) = self.body(target).map(|body| body.pos.raised(body.height * 0.5)) else {
            return;
        };

        let charged = (self.random.float() < 0.001) as i16;
        self.world_event(dimension, pos, 1014, 0, None);
        self.fireball(id, from, goal - from, Thrown::WitherSkull, charged);
    }

    fn smash_around(&mut self, id: i32) {
        if !self.level.rule("mobGriefing") {
            return;
        }

        let body = &self.entities[&id].body;
        let (dimension, pos) = (body.dimension, body.block());
        for idx in 0..36 {
            let spot = pos.offset(idx % 3 - 1, idx / 9, idx / 3 % 3 - 1);
            let soft = !is_boss_proof(self.world(dimension).block(spot));
            if soft && self.may_alter(id, spot, BlockState::AIR) {
                self.destroy_block(dimension, spot);
            }
        }

        self.world_event(dimension, pos, 1012, 0, None);
    }

    fn tick_dragon(&mut self, id: i32) {
        let entity = &self.entities[&id];
        let (dimension, pos, age) = (entity.body.dimension, entity.body.pos, entity.body.age);
        let crystal = self.entities.values().find(|other| {
            let near = other.body.dimension == dimension && other.body.pos.distance_squared(pos) < 1024.0;
            matches!(other.kind, EntityKind::Crystal) && !other.body.removed && near
        });
        let crystal = crystal.map(|crystal| crystal.body.id);
        self.mob_of(id).leash = None;
        self.mob_of(id).phase = crystal.unwrap_or(0);
        if crystal.is_some() && age % 10 == 0 {
            self.heal(id, 1.0, "REGEN");
        }

        let goal = self.dragon_goal(id, pos);
        let (entity, _) = self.entity_and_world(id);
        let wish = (goal - pos).normalized() * DRAGON_SPEED;
        let motion = entity.body.motion + (wish - entity.body.motion) * 0.06;
        entity.body.motion = motion;
        entity.body.pos += motion;
        entity.body.yaw = yaw_of(motion) + 180.0;
        entity.body.head = entity.body.yaw;
        if self.random.below(160) == 0 {
            self.world_event(dimension, BlockPos::containing(pos), 1018, 0, None);
            let body = &self.entities[&id].body;
            self.sound(dimension, body.pos, "mob.enderdragon.growl", 5.0, 0.9);
        }

        if age % 4 == 0 {
            self.dragon_strikes(id);
            self.dragon_breaks(id);
        }
    }

    fn dragon_goal(&mut self, id: i32, pos: Vec3) -> Vec3 {
        let dimension = self.entities[&id].body.dimension;
        let target = self.mob_of(id).target.and_then(|target| self.players.get(&target));
        let chased = target.filter(|player| player.is_alive() && player.body.dimension == dimension);
        if let Some(player) = chased.filter(|player| player.mode.is_vulnerable()) {
            let goal = player.body.pos.raised(1.0);
            if goal.distance_squared(pos) > 100.0 {
                return goal;
            }

            self.mob_of(id).target = None;
        }

        let wander = self.mob_of(id).wander;
        if let Some(goal) = wander.filter(|goal| goal.distance_squared(pos) > 100.0) {
            return goal;
        }

        let players: Vec<i32> = self
            .players
            .values()
            .filter(|player| player.body.dimension == dimension)
            .map(|player| player.id())
            .collect();
        let pick = self.random.below(players.len() as i32) as usize;
        self.mob_of(id).target = players.get(pick).copied().filter(|_| wander.is_some() && pick.is_multiple_of(2));
        let angle = self.random.double() * std::f64::consts::TAU;
        let reach = 20.0 + self.random.double() * 40.0;
        let goal = Vec3::new(angle.cos() * reach, 70.0 + self.random.double() * 20.0, angle.sin() * reach);
        self.mob_of(id).wander = Some(goal);

        goal
    }

    fn dragon_strikes(&mut self, id: i32) {
        let body = &self.entities[&id].body;
        let (area, from) = (body.aabb().grown(-1.0, -1.0, -1.0), body.pos);
        let hit = self.living_in(body.dimension, |other| other.id != id && other.aabb().intersects(&area));
        for target in hit {
            self.hurt(
                target,
                Damage {
                    cause: Cause::Attack,
                    amount: 10.0,
                    attacker: Some(id),
                    by: None,
                    from: Some(from),
                },
            );
        }
    }

    fn dragon_breaks(&mut self, id: i32) {
        if !self.level.rule("mobGriefing") {
            return;
        }

        let body = &self.entities[&id].body;
        let (dimension, area) = (body.dimension, body.aabb().grown(-2.0, -1.0, -2.0));
        let world = self.world(dimension);
        let hit: Vec<BlockPos> = area.blocks().filter(|pos| !is_boss_proof(world.block(*pos))).collect();
        hit.into_iter().for_each(|pos| {
            self.change_block(dimension, pos, BlockState::AIR);
        });
    }

    fn dragon_falls(&mut self, id: i32) {
        let living = self.living_mut(id).unwrap();
        living.death_ticks += 1;
        let ticks = living.death_ticks;
        let body = &mut self.entities.get_mut(&id).unwrap().body;
        body.pos.y += 0.1;
        body.yaw += 20.0;
        let (dimension, pos) = (body.dimension, body.pos);
        if ticks == 1 {
            self.send_all(wire().world_event(1018, BlockPos::containing(pos), 0));
        }

        if ticks > 150 && ticks % 5 == 0 {
            self.drop_experience(dimension, pos, 1000);
        }

        if ticks < DRAGON_FALL {
            return;
        }

        self.drop_experience(dimension, pos, 2000);
        self.entities.get_mut(&id).unwrap().body.removed = true;
        self.level.dragon_spawned = true;
        self.build_exit(dimension);
    }

    fn build_exit(&mut self, dimension: Dimension) {
        self.load_now(dimension, BlockPos::new(0, 0, 0).chunk(), 1);
        let world = self.world(dimension);
        let ground = (0..100).rev().find(|y| world.block(BlockPos::new(0, *y, 0)).id() == blocks::END_STONE);
        let base = BlockPos::new(0, ground.unwrap_or(60) + 1, 0);
        let bedrock = BlockState::new(blocks::BEDROCK, 0);
        for idx in 0..9 * 9 * 6 {
            let (x, up, z) = (idx % 9 - 4, idx / 81 - 1, idx / 9 % 9 - 4);
            let distance = (x as f64).hypot(z as f64);
            let state = match up {
                -1 if distance <= 2.5 => bedrock,
                0 if distance <= 2.5 => BlockState::new(blocks::END_PORTAL, 0),
                0 if distance <= 3.5 => bedrock,
                1.. if distance <= 3.5 => BlockState::AIR,
                _ => continue,
            };
            self.set_quietly(dimension, base.offset(x, up, z), state);
        }

        (0..4).for_each(|up| {
            self.set_quietly(dimension, base.offset(0, up, 0), bedrock);
        });
        for (x, z, meta) in [(1, 0, 1), (-1, 0, 2), (0, 1, 3), (0, -1, 4)] {
            self.set_quietly(dimension, base.offset(x, 2, z), BlockState::new(blocks::TORCH, meta));
        }

        self.set_quietly(dimension, base.offset(0, 4, 0), BlockState::new(blocks::DRAGON_EGG, 0));
    }

    pub fn shatter_crystal(&mut self, id: i32, attacker: Option<i32>) {
        let body = &mut self.entities.get_mut(&id).unwrap().body;
        if std::mem::replace(&mut body.removed, true) {
            return;
        }

        let (dimension, spot) = (body.dimension, body.pos);
        self.explode(Blast {
            dimension,
            spot,
            power: 6.0,
            fire: false,
            breaks: true,
            source: attacker,
            by: Some(id),
        });
        let healed = self
            .entities
            .values()
            .find(|entity| entity.mob().is_some_and(|mob| mob.kind == MobKind::Dragon && mob.phase == id));
        if let Some(dragon) = healed.map(|entity| entity.body.id) {
            self.hurt(
                dragon,
                Damage {
                    cause: Cause::Explosion,
                    amount: 10.0,
                    attacker,
                    by: None,
                    from: None,
                },
            );
        }
    }

    pub fn wake_dragon(&mut self) {
        let end = Dimension::End;
        let ready = self.players.values().any(|player| player.body.dimension == end);
        if self.tick % 40 != 0 || !ready {
            return;
        }

        let world = self.world_mut(end);
        ISLAND.around(ISLAND_RADIUS).for_each(|pos| world.request(pos));
        if self.level.dragon_spawned || !self.world(end).is_ready(ISLAND) {
            return;
        }

        let world = self.world(end);
        let beaten = (0..128).any(|y| world.block(BlockPos::new(1, y, 0)).id() == blocks::END_PORTAL);
        let alive = self.entities.values().any(|entity| entity.mob().is_some_and(|mob| mob.kind == MobKind::Dragon));
        self.level.dragon_spawned = true;
        if !alive && !beaten {
            self.spawn_mob(end, Vec3::new(0.0, 90.0, 0.0), MobKind::Dragon);
        }
    }

    pub fn part_owner(&self, target: i32) -> i32 {
        let dragon = self.entities.range(..=target).next_back().map(|(id, entity)| (*id, entity));
        let is_part = dragon.is_some_and(|(id, entity)| {
            target - id <= 7 && entity.mob().is_some_and(|mob| mob.kind == MobKind::Dragon)
        });

        match is_part {
            true => dragon.unwrap().0,
            false => target,
        }
    }
}
