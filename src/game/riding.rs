use super::Game;
use super::entity::{EntityKind, Wobble};
use super::mob::MobKind;
use super::physics::slide;
use crate::data::blocks::{self, BlockState};
use crate::data::items;
use crate::item::{ItemStack, singles};
use crate::version::{rules, wire};
use crate::world::Dimension;
use crate::world::aabb::Aabb;
use crate::world::position::{BlockPos, Vec3};
use crate::{fire, refused};

const BOAT_SLOW: f64 = 0.07;
const FULL_PUSH: f64 = 0.05;
const BOAT_FAST: f64 = 0.35;
const CRASH_SPEED: f64 = 0.2975;

impl Game {
    pub fn spur_pig(&mut self, id: i32) {
        let pig = self.players[&id].body.vehicle;
        let mob = pig.and_then(|pig| self.entities.get_mut(&pig)).and_then(|pig| pig.mob_mut());
        let Some(mob) = mob.filter(|mob| mob.kind == MobKind::Pig && mob.panic == 0) else {
            return;
        };

        mob.panic = 140 + self.random.below(800);
        self.wear_held(id, 7);
        let slot = self.players.get_mut(&id).unwrap().inventory.held_mut();
        if slot.is_none() {
            *slot = Some(ItemStack::new(items::FISHING_ROD, 1, 0));
        }
    }

    pub fn mount(&mut self, rider: i32, vehicle: i32) {
        self.dismount(rider);
        let taken = self.body(vehicle).is_none_or(|body| body.rider.is_some() || body.removed);
        if taken || rider == vehicle || self.body(rider).is_none() {
            return;
        }

        let boards = self.entities.get(&vehicle).is_some_and(|entity| entity.is_vehicle());
        if boards && refused!(self, "vehicle_enter", vehicle, rider) || refused!(self, "mount", rider, vehicle) {
            return;
        }

        self.body_mut(vehicle).unwrap().rider = Some(rider);
        self.body_mut(rider).unwrap().vehicle = Some(vehicle);
        if let Some(player) = self.players.get_mut(&rider) {
            player.teleporting = None;
            player.steer = (0.0, 0.0);
        }

        self.send_viewers(rider, true, wire().attach(rider, Some(vehicle), false));
        self.carry_rider(vehicle);
    }

    pub fn step_off(&mut self, id: i32) {
        let vehicle = self.players[&id].body.vehicle;
        match vehicle.filter(|vehicle| !self.may_leave(id, *vehicle)) {
            Some(vehicle) => self.players[&id].send(wire().attach(id, Some(vehicle), false)),
            None => self.dismount(id),
        }
    }

    fn may_leave(&mut self, rider: i32, vehicle: i32) -> bool {
        let boarded = self.entities.get(&vehicle).is_some_and(|entity| entity.is_vehicle());
        let refused = boarded && self.living(rider).is_some() && refused!(self, "vehicle_exit", vehicle, rider);
        fire!(self, "dismount", rider, vehicle);

        !refused
    }

    pub fn dismount(&mut self, rider: i32) {
        let Some(vehicle) = self.body_mut(rider).and_then(|body| body.vehicle.take()) else {
            return;
        };

        self.send_viewers(rider, true, wire().attach(rider, None, false));
        let Some(body) = self.body_mut(vehicle) else {
            return;
        };

        body.rider = None;
        let (dimension, pos, height) = (body.dimension, body.pos, body.height);
        let size = self.body(rider).map(|body| (body.width, body.height)).unwrap();
        let spot = self.exit_spot(dimension, pos, size).unwrap_or(pos.raised(height));
        let body = self.body_mut(rider).unwrap();
        let (yaw, pitch) = (body.yaw, body.pitch);
        body.fall_distance = 0.0;
        self.teleport(rider, spot, yaw, pitch);
    }

    fn exit_spot(&self, dimension: Dimension, pos: Vec3, size: (f64, f64)) -> Option<Vec3> {
        let world = self.world(dimension);
        let around = [
            (1.0, 0.0),
            (-1.0, 0.0),
            (0.0, 1.0),
            (0.0, -1.0),
            (1.0, 1.0),
            (-1.0, -1.0),
            (1.0, -1.0),
            (-1.0, 1.0),
        ];
        let spots = [0.0, 1.0, -1.0].into_iter().flat_map(|up| {
            around.map(|(x, z)| Vec3::new((pos.x + x).floor() + 0.5, (pos.y + up).floor(), (pos.z + z).floor() + 0.5))
        });
        let fits = |spot: &Vec3| {
            let free = world.is_free(&Aabb::standing(*spot, size.0, size.1));
            free && world.is_solid_top(BlockPos::containing(*spot).down())
        };

        spots.into_iter().find(fits)
    }

    pub fn carry_rider(&mut self, vehicle: i32) {
        let Some(body) = self.body(vehicle) else {
            return;
        };

        let Some(rider) = body.rider else {
            return;
        };

        let is_player = self.players.contains_key(&rider);
        let seat = match self.entities.get(&vehicle).map(|entity| &entity.kind) {
            Some(EntityKind::Boat { .. }) => -0.3,
            Some(EntityKind::Cart(_)) => 0.0,
            _ => body.height * 0.75,
        };
        let spot = body.pos.raised(seat - [0.0, 0.35][is_player as usize]);
        let Some(body) = self.body_mut(rider) else {
            self.body_mut(vehicle).unwrap().rider = None;
            return;
        };

        body.pos = spot;
        body.motion = Vec3::ZERO;
        body.fall_distance = 0.0;
        body.on_ground = false;
    }

    pub fn release_riders(&mut self, id: i32) {
        self.dismount(id);
        if let Some(rider) = self.body(id).and_then(|body| body.rider) {
            self.dismount(rider);
        }
    }

    pub fn steer(&mut self, id: i32, sideways: f32, forward: f32, leave: bool) {
        let player = self.players.get_mut(&id).unwrap();
        player.steer = (sideways.clamp(-1.0, 1.0), forward.clamp(-1.0, 1.0));
        if leave {
            self.step_off(id);
        }
    }

    pub fn ride(&mut self, id: i32, push: [f64; 2], look: Option<(f32, f32)>) {
        self.handle_move(id, None, look, false);
        let yaw = self.players[&id].body.yaw;
        let push = Vec3::new(push[0], 0.0, push[1]);
        let part = |turn: f32| {
            let way = Vec3::looking(yaw + turn, 0.0);
            push.x * way.x + push.z * way.z
        };
        let (forward, left) = (part(0.0), part(-90.0));
        let sharpest = forward.abs().max(left.abs()).max(FULL_PUSH);

        self.steer(id, (left / sharpest) as f32, (forward / sharpest) as f32, false);
    }

    pub fn place_boat(&mut self, id: i32) {
        let player = &self.players[&id];
        let (dimension, yaw) = (player.body.dimension, player.body.yaw);
        let world = self.world(dimension);
        let Some(hit) = world.raycast_liquid(player.eyes(), player.eyes() + player.look() * 5.0) else {
            return;
        };

        let snow = world.block(hit.pos).id() == blocks::SNOW_LAYER;
        let drop = [0.0, 0.5][rules().early.boats_bob as usize];
        let spot = hit.pos.corner() + Vec3::new(0.5, [1.0, 0.0][snow as usize] + drop, 0.5);
        if !world.is_free(&Aabb::standing(spot, 1.5, 0.6).grown(-0.1, -0.1, -0.1)) {
            return;
        }

        let boat = EntityKind::Boat {
            wobble: Wobble::default(),
            power: BOAT_SLOW,
        };
        let boat = self.spawn(dimension, spot, Vec3::ZERO, boat);
        self.entities.get_mut(&boat).unwrap().body.yaw = ((yaw / 90.0 + 0.5).floor() - 1.0) * 90.0;
        fire!(self, "vehicle_create", boat);
        self.players.get_mut(&id).unwrap().use_up_held();
    }

    pub fn tick_boat(&mut self, id: i32) {
        let rider = self.entities[&id].body.rider.and_then(|rider| self.players.get(&rider));
        let steer = rider.map(|player| (player.steer, player.body.yaw));
        let (entity, world) = self.entity_and_world(id);
        let area = entity.body.aabb();
        let layers = 5;
        let wet = (0..layers).filter(|layer| {
            let low = area.min.y + *layer as f64 * 0.12 - 0.125;
            let slice =
                Aabb::new(Vec3::new(area.min.x, low, area.min.z), Vec3::new(area.max.x, low + 0.12, area.max.z));
            slice.blocks().any(|pos| {
                let state = world.block(pos);
                let depth = state.meta() & 7;
                state.is_water() && pos.y as f64 + 1.0 - (depth + 1) as f64 / 9.0 >= slice.min.y
            })
        });
        let share = wet.count() as f64 / layers as f64;
        let EntityKind::Boat { wobble, power } = &mut entity.kind else {
            return;
        };

        wobble.settle();
        let body = &mut entity.body;
        let bobs = rules().early.boats_bob;
        if share < 1.0 || bobs {
            body.motion.y += 0.04 * (share * 2.0 - 1.0);
        }

        if share >= 1.0 && !bobs {
            body.motion.y = body.motion.y / [1.0, 2.0][(body.motion.y < 0.0) as usize] + 0.007;
        }

        let before = body.motion.horizontal();
        if let Some(((sideways, forward), yaw)) = steer {
            let heading = Vec3::looking(yaw - sideways * 90.0, 0.0);
            body.motion += heading * (*power * forward as f64 * 0.05);
        }

        let speed = body.motion.horizontal();
        if speed > BOAT_FAST {
            body.motion.x *= BOAT_FAST / speed;
            body.motion.z *= BOAT_FAST / speed;
        }

        *power = match speed.min(BOAT_FAST) > before && *power < BOAT_FAST {
            true => (*power + (BOAT_FAST - *power) / 35.0).min(BOAT_FAST),
            false => (*power - (*power - BOAT_SLOW) / 35.0).max(BOAT_SLOW),
        };
        self.sail(id, speed.min(BOAT_FAST));
    }

    fn sail(&mut self, id: i32, speed: f64) {
        self.clear_boat_path(id);
        let (entity, world) = self.entity_and_world(id);
        if entity.body.on_ground {
            entity.body.motion = entity.body.motion * 0.5;
        }

        let before = entity.body.pos;
        let wanted = entity.body.motion;
        slide(world, entity, 0.0);
        let body = &mut entity.body;
        let wild = &rules().wild;
        let crashed = !wild.boats_survive_crashes
            && (body.motion.x != wanted.x || body.motion.z != wanted.z)
            && speed > CRASH_SPEED;
        let fell = body.on_ground && std::mem::take(&mut body.fall_distance) > 3.0;
        let dropped = fell && !wild.boats_survive_falls;
        if in_any_water(world, body.pos) {
            body.fall_distance = 0.0;
        }

        if crashed || dropped {
            return self.wreck_boat(id);
        }

        body.motion = Vec3::new(body.motion.x * 0.99, body.motion.y * 0.95, body.motion.z * 0.99);
        let step = before - body.pos;
        if step.x * step.x + step.z * step.z > 0.001 {
            let wanted = step.z.atan2(step.x).to_degrees() as f32;
            let gap = (wanted - body.yaw + 540.0).rem_euclid(360.0) - 180.0;
            body.yaw += gap.clamp(-20.0, 20.0);
        }

        let (dimension, rider) = (body.dimension, body.rider);
        let area = body.aabb().grown(0.2, 0.0, 0.2);
        let near = self.living_in(dimension, |other| Some(other.id) != rider && other.aabb().intersects(&area));
        near.into_iter().for_each(|other| self.shove_from(id, other, 0.05));
    }

    fn clear_boat_path(&mut self, id: i32) {
        let body = &self.entities[&id].body;
        let (dimension, area) = (body.dimension, body.aabb());
        let fragile = |state: BlockState| {
            state.id() == blocks::SNOW_LAYER && !rules().early.boats_bob
                || state.id() == blocks::WATERLILY && !rules().olden.boats_break_apart
        };
        let hit: Vec<BlockPos> = area.blocks().filter(|pos| fragile(self.world(dimension).block(*pos))).collect();
        for pos in hit {
            match self.world(dimension).block(pos).id() {
                blocks::WATERLILY => self.destroy_block(dimension, pos),
                _ => {
                    self.change_block(dimension, pos, BlockState::AIR);
                }
            }
        }
    }

    pub fn wreck_boat(&mut self, id: i32) {
        let body = &mut self.entities.get_mut(&id).unwrap().body;
        body.removed = true;
        let (dimension, pos) = (body.dimension, body.block());
        for (item, count) in [(blocks::PLANKS as i16, 3), (items::STICK, 2)] {
            singles(ItemStack::new(item, count, 0)).for_each(|stack| self.scatter_item(dimension, pos, stack));
        }
    }

    pub fn steers_mount(&self, vehicle: i32) -> Option<(f32, f32, f32)> {
        let entity = self.entities.get(&vehicle)?;
        let player = self.players.get(&entity.body.rider?)?;
        let mob = entity.mob()?;
        let allowed = match mob.kind {
            MobKind::Pig => mob.saddled && player.holds(items::CARROT_ON_A_STICK),
            MobKind::Horse => mob.horse.as_ref().is_some_and(|horse| horse.tame && horse.slots[0].is_some()),
            _ => false,
        };
        let forward = match mob.kind {
            MobKind::Pig => 1.0,
            _ => player.steer.1,
        };

        allowed.then_some((player.steer.0, forward, player.body.yaw))
    }
}

fn in_any_water(world: &crate::world::World, pos: Vec3) -> bool {
    world.block_at(pos).is_water() || world.block_at(pos.raised(-0.2)).is_water()
}
