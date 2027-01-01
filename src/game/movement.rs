use super::Game;
use super::entity::Body;
use super::player::Player;
use super::plugins::hooks::Step;
use super::plugins::wire::Place;
use crate::data::blocks;
use crate::data::effects;
use crate::fire;
use crate::log;
use crate::nbt::Tag;
use crate::version::{rules, wire};
use crate::world::aabb::Aabb;
use crate::world::position::{BlockPos, Vec3};
use crate::world::{Dimension, World};

const MAX_STEP_SQUARED: f64 = 100.0;
const WRONG_STEP_SQUARED: f64 = 0.0625;
const LIMIT: f64 = 3.0e7;
const FLOATING_LIMIT: i32 = 80;
const STEP: f64 = 0.6;

pub fn on_ladder(world: &World, body: &Body) -> bool {
    let (pos, skips) = (body.block(), rules().bare.ladders_skip_gaps);

    world.block(pos).is_climbable() || skips && world.block(pos.up()).is_climbable()
}

pub fn in_water(world: &World, body: &Body) -> bool {
    touches_water(world, body.aabb())
}

fn touches_water(world: &World, area: Aabb) -> bool {
    area.grown(-0.001, -0.4, -0.001).blocks().any(|pos| world.block(pos).is_water())
}

pub fn in_lava(world: &World, body: &Body) -> bool {
    body.aabb().grown(-0.1, -0.4, -0.1).blocks().any(|pos| world.block(pos).is_lava())
}

fn tight(body: &Body) -> Aabb {
    body.aabb().grown(-0.0625, -0.0625, -0.0625)
}

fn simulate_drag(player: &mut Player, slipperiness: f64) {
    let motion = &mut player.body.motion;
    let settle = |value: f64| match value.abs() < 0.005 {
        true => 0.0,
        false => value,
    };
    let friction = match player.body.on_ground {
        true => slipperiness * 0.91,
        false => 0.91,
    };
    let vertical = match player.body.on_ground && motion.y < 0.0 {
        true => 0.0,
        false => settle(motion.y),
    };
    motion.x = settle(motion.x) * friction;
    motion.z = settle(motion.z) * friction;
    motion.y = (vertical - 0.08) * 0.98;
}

fn uneven(pos: Vec3) -> Vec3 {
    let nudge = |at: f64, by: f64| match (at * 4.0).fract() == 0.0 {
        true => at + by,
        false => at,
    };

    Vec3::new(nudge(pos.x, 0.0137), pos.y, nudge(pos.z, 0.0291))
}

impl Game {
    pub fn handle_move(&mut self, id: i32, pos: Option<Vec3>, look: Option<(f32, f32)>, on_ground: bool) {
        let player = self.players.get_mut(&id).unwrap();
        if !player.is_alive() {
            return;
        }

        if let Some(target) = player.teleporting {
            let arrived = pos.is_some_and(|pos| pos.distance_squared(target) < WRONG_STEP_SQUARED);
            if !arrived {
                return;
            }

            player.teleporting = None;
        }

        let before = player.body.place();
        if let Some((yaw, pitch)) = look {
            player.body.yaw = yaw % 360.0;
            player.body.pitch = pitch.clamp(-90.0, 90.0);
            player.body.head = player.body.yaw;
        }

        if player.sleeping.is_some() || player.body.vehicle.is_some() {
            return;
        }

        let from = player.body.pos;
        let to = pos.unwrap_or(from);
        if to.x.abs() > LIMIT || to.z.abs() > LIMIT || to.y.abs() > LIMIT {
            return self.kick(id, "Illegal position");
        }

        if !self.is_step_fine(id, to) {
            let (yaw, pitch) = (self.players[&id].body.yaw, self.players[&id].body.pitch);
            return self.teleport(id, from, yaw, pitch);
        }

        let place = Place {
            pos: to,
            ..self.players[&id].body.place()
        };
        match self.may_step(id, place) {
            Step::Go if self.players[&id].body.pos == before.pos => self.apply_step(id, from, to, on_ground),
            Step::Go => {}
            Step::Stay(last) => self.teleport(id, last.pos, last.yaw, last.pitch),
            Step::Elsewhere(goal) => {
                self.travel(id, goal, "PLUGIN");
            }
        }
    }

    fn is_step_fine(&self, id: i32, to: Vec3) -> bool {
        let player = &self.players[&id];
        let step = to - player.body.pos;
        if player.is_spectator() || step == Vec3::ZERO {
            return true;
        }

        let hasty = step.length_squared() - player.body.motion.length_squared() > MAX_STEP_SQUARED;
        if hasty && !player.can_fly() && !rules().bare.nobody_times_flight {
            log::warn(&format!("{} moved too quickly! {:.2} blocks", player.name(), step.length()));
            return false;
        }

        let world = self.world(player.body.dimension);
        if !world.is_loaded(BlockPos::containing(to)) {
            return false;
        }

        let was_free = world.is_free(&tight(&player.body));
        let left = step - world.slide_with_steps(player.body.aabb(), step, STEP);
        let vertical = match left.y.abs() < 0.5 {
            true => 0.0,
            false => left.y,
        };
        let wrong = Vec3::new(left.x, vertical, left.z).length_squared() > WRONG_STEP_SQUARED;
        let is_free = world.is_free(&tight(&player.body).moved(step));

        !was_free || is_free && (!wrong || player.can_fly())
    }

    fn apply_step(&mut self, id: i32, from: Vec3, to: Vec3, on_ground: bool) {
        let player = &self.players[&id];
        let world = self.world(player.body.dimension);
        let (wet, climbing) = (in_water(world, &player.body), on_ladder(world, &player.body));
        let slipperiness = world.block(BlockPos::containing(from).down()).slipperiness();
        let jump_boost = player.living.level(effects::JUMP_BOOST);
        let step = to - from;
        let splashes =
            rules().handling.shallow_water_breaks_falls && touches_water(world, player.body.aabb().moved(step));
        let player = self.players.get_mut(&id).unwrap();
        simulate_drag(player, slipperiness);
        if player.body.on_ground && !on_ground && step.y > 0.0 {
            player.body.motion.y = 0.42 + jump_boost as f64 * 0.1;
            let push = [0.0, 0.2][player.sprinting as usize];
            let yaw = (player.body.yaw as f64).to_radians();
            player.body.motion += Vec3::new(-yaw.sin() * push, 0.0, yaw.cos() * push);
            player.exhaust([0.2, 0.8][player.sprinting as usize]);
        }

        let distance = step.horizontal() as f32;
        let effort = match (wet, player.sprinting) {
            (true, _) => 0.015,
            (_, true) => 0.1,
            _ => 0.01,
        };
        if wet || on_ground {
            player.exhaust(effort * distance);
        }

        let jumped = player.body.on_ground && !on_ground && step.y > 0.0;
        player.body.pos = to;
        player.body.on_ground = on_ground;
        if step.y < 0.0 && !on_ground {
            player.body.fall_distance -= step.y as f32;
        }

        if wet || splashes || climbing || player.flying || player.is_spectator() {
            player.body.fall_distance = 0.0;
        }

        self.count_steps(id, from);
        if !self.players[&id].can_fly() || !self.players[&id].flying {
            self.footsteps(id, step);
        }

        self.count_stat(id, "stat.jump", jumped as i32);
        if on_ground {
            self.land(id);
        }

        self.check_floating(id, step.y);
    }

    fn land(&mut self, id: i32) {
        let player = self.players.get_mut(&id).unwrap();
        let distance = std::mem::take(&mut player.body.fall_distance);
        let ground = player.body.pos.raised(-0.2);
        if distance <= 0.0 || player.can_fly() {
            return;
        }

        let dimension = player.body.dimension;
        let below = self.world(dimension).block_at(ground);
        self.trample_landing(id, distance);
        if below.id() == blocks::SLIME && !self.players[&id].sneaking {
            return;
        }

        self.landing_dust(id, distance);
        self.fall_damage(id, distance);
    }

    fn check_floating(&mut self, id: i32, rise: f64) {
        let player = &self.players[&id];
        let world = self.world(player.body.dimension);
        let around = player.body.aabb().grown(0.0625, 0.0625, 0.0625).stretched(Vec3::new(0.0, -0.55, 0.0));
        let hovering = !self.config.allow_flight
            && !rules().bare.nobody_times_flight
            && !player.can_fly()
            && rise >= -0.03125
            && around.blocks().all(|pos| world.block(pos).is_air());
        let player = self.players.get_mut(&id).unwrap();
        player.floating = [0, player.floating + 1][hovering as usize];
        if player.floating > FLOATING_LIMIT {
            log::warn(&format!("{} was kicked for floating too long", player.name()));
            self.kick(id, "Flying is not enabled on this server");
        }
    }

    pub fn teleport(&mut self, id: i32, pos: Vec3, yaw: f32, pitch: f32) {
        let Some(player) = self.players.get_mut(&id) else {
            let Some(entity) = self.entities.get_mut(&id) else {
                return;
            };
            entity.body.pos = pos;
            (entity.body.yaw, entity.body.head, entity.body.pitch) = (yaw, yaw, pitch);
            entity.body.fall_distance = 0.0;
            entity.body.tracker.since_teleport = i32::MAX / 2;
            return;
        };

        let pos = match rules().early.even_spots_crash_games {
            true => uneven(pos),
            false => pos,
        };
        player.body.pos = pos;
        player.body.yaw = yaw;
        player.body.pitch = pitch;
        player.body.head = yaw;
        player.body.tracker.since_teleport = i32::MAX / 2;
        player.custom.stepped = Some(player.body.place());
        player.teleporting = Some(pos);
        player.floating = 0;
        player.send(wire().position(pos, yaw, pitch));
    }

    pub fn repeat_teleports(&mut self) {
        if self.tick % 20 != 0 {
            return;
        }

        for player in self.players.values().filter(|player| player.is_alive()) {
            if let Some(pos) = player.teleporting {
                player.send(wire().position(pos, player.body.yaw, player.body.pitch));
            }
        }
    }

    pub fn travel(&mut self, id: i32, to: Place, cause: &str) -> bool {
        let Some(from) = self.body(id).map(Body::place) else {
            return false;
        };

        if rules().early.one_world && from.dimension != to.dimension {
            return false;
        }

        let is_player = self.players.contains_key(&id);
        let passage = match is_player && cause.ends_with("PORTAL") {
            true => fire!(self, "portal", id, from, to, cause),
            false => None,
        };
        if passage.as_ref().is_some_and(Tag::is_refusal) {
            return false;
        }

        let to = passage.and_then(|reply| reply.as_place()).unwrap_or(to);
        let reply = match is_player {
            true => fire!(self, "teleport", id, from, to, cause),
            false => fire!(self, "entity_teleport", id, from, to),
        };
        if reply.as_ref().is_some_and(Tag::is_refusal) {
            return false;
        }

        self.relocate(id, reply.and_then(|reply| reply.as_place()).unwrap_or(to));

        true
    }

    pub fn go_to(&mut self, id: i32, dimension: Dimension, pos: Vec3, cause: &str) -> bool {
        let Some(body) = self.body(id) else {
            return false;
        };

        let to = Place {
            dimension,
            pos,
            ..body.place()
        };

        self.travel(id, to, cause)
    }

    fn relocate(&mut self, id: i32, to: Place) {
        let (dimension, pos) = (to.dimension, to.pos);
        self.release_riders(id);
        let body = self.body_mut(id).unwrap();
        let from = body.dimension;
        if from == dimension || !self.players.contains_key(&id) {
            self.forget_dimension(id, dimension);
            return self.teleport(id, pos, to.yaw, to.pitch);
        }

        self.close_window(id, true);
        self.forget_viewers(id);
        let (difficulty, level_type, seed) = (self.difficulty, self.level_type(), self.level.seed);
        let player = self.players.get_mut(&id).unwrap();
        for pos in player.chunks.drain() {
            player.outgoing.send(wire().unload_chunk(pos));
        }

        player.body.dimension = dimension;
        (player.body.pos, player.body.yaw, player.body.pitch) = (pos, to.yaw, to.pitch);
        player.send(wire().respawn(dimension.id(), difficulty, player.mode.id(), level_type, seed));
        player.send_abilities();
        player.send(wire().held_slot(player.inventory.held));
        self.settle(id);
        fire!(self, "changed_world", id, from.id());
    }

    fn forget_dimension(&mut self, id: i32, dimension: Dimension) {
        if self.body(id).unwrap().dimension != dimension {
            self.forget_viewers(id);
        }

        let body = self.body_mut(id).unwrap();
        body.dimension = dimension;
        body.tracker.since_teleport = i32::MAX / 2;
    }
}
