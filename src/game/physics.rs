use super::Game;
use super::blocks::can_fall_through;
use super::combat::{Cause, Damage};
use super::entity::{Entity, EntityKind};
use super::explosion::Blast;
use super::movement::in_lava;
use super::plugins::hooks::Action;
use super::plugins::wire::Spot;
use crate::data::blocks::{self, BlockState};
use crate::item::ItemStack;
use crate::version::rules;
use crate::world::aabb::Aabb;
use crate::world::position::{BlockPos, ChunkPos, Vec3};
use crate::world::{Dimension, World};
use crate::{fire, refused};

const ITEM_LIFE: i64 = 6000;

pub fn slide(world: &World, entity: &mut Entity, step: f64) {
    let body = &mut entity.body;
    let wanted = body.motion;
    let step = match body.on_ground {
        true => step,
        false => 0.0,
    };
    let moved = world.slide_with_steps(body.aabb(), wanted, step);
    body.pos += moved;
    body.on_ground = wanted.y < 0.0 && moved.y > wanted.y;
    if moved.x != wanted.x {
        body.motion.x = 0.0;
    }

    if moved.z != wanted.z {
        body.motion.z = 0.0;
    }

    if (moved.y - wanted.y).abs() > 1.0e-9 {
        body.motion.y = 0.0;
    }

    if moved.y < 0.0 && !body.on_ground {
        body.fall_distance -= moved.y as f32;
    }
}

pub fn current(world: &World, pos: BlockPos) -> Vec3 {
    let state = world.block(pos);
    if !state.is_liquid() {
        return Vec3::ZERO;
    }

    let depth = |state: BlockState| [state.meta(), 0][(state.meta() >= 8) as usize] as f64;
    let mut ret = Vec3::ZERO;
    for side in crate::world::position::SIDES {
        let next = world.block(pos.side(side));
        if next.is_water() != state.is_water() || !next.is_liquid() {
            continue;
        }

        let (x, _, z) = side.offset();
        ret += Vec3::new(x as f64, 0.0, z as f64) * (depth(next) - depth(state));
    }

    ret.normalized()
}

impl Game {
    pub fn tick_entities(&mut self) {
        self.show_newcomers();
        let ids: Vec<i32> = self.entities.keys().copied().collect();
        for id in ids {
            let entity = &self.entities[&id];
            let world = self.world(entity.body.dimension);
            if entity.body.removed || !world.is_ready(ChunkPos::containing(entity.body.pos)) {
                continue;
            }

            self.tick_entity(id);
        }

        if self.tick % 20 == 0 && !rules().olden.items_lie_apart {
            self.merge_items();
        }
    }

    fn tick_entity(&mut self, id: i32) {
        let entity = self.entities.get_mut(&id).unwrap();
        entity.body.age += 1;
        if entity.body.pos.y < -64.0 && entity.living.is_none() {
            entity.body.removed = true;
            return;
        }

        let (motion, lives) = (entity.body.motion, entity.living.is_some());
        if !lives && !entity.is_hung() {
            self.splash_down(id, motion);
        }

        match &self.entities[&id].kind {
            EntityKind::Item { .. } => self.tick_item(id),
            EntityKind::Orb { .. } => self.tick_orb(id),
            EntityKind::Tnt { .. } => self.tick_tnt(id),
            EntityKind::Falling { .. } => self.tick_falling(id),
            EntityKind::Mob(_) => self.tick_mob(id),
            EntityKind::Boat { .. } => self.tick_vehicle(id, Game::tick_boat),
            EntityKind::Cart(_) => self.tick_vehicle(id, Game::tick_cart),
            EntityKind::Stand(_) => self.tick_stand(id),
            EntityKind::Frame { .. } | EntityKind::Painting { .. } | EntityKind::Knot { .. } => self.tick_hung(id),
            EntityKind::Crystal => {}
            EntityKind::Rocket { .. } => self.tick_rocket(id),
            EntityKind::Eye { .. } => self.tick_eye(id),
            _ => self.tick_projectile(id),
        }

        self.carry_rider(id);
        let travels = |entity: &Entity| {
            let fixed = entity.is_projectile() || entity.is_hung() || entity.mob().is_some_and(|mob| mob.is_boss());
            let alone = entity.body.vehicle.is_none() && entity.body.rider.is_none();
            !entity.body.removed && !fixed && alone
        };
        if self.entities.get(&id).is_some_and(travels) {
            self.tick_portal(id);
        }
    }

    pub fn entity_and_world(&mut self, id: i32) -> (&mut Entity, &World) {
        let entity = self.entities.get_mut(&id).unwrap();
        let world = &self.worlds[entity.body.dimension as usize];

        (entity, world)
    }

    fn drift(&mut self, id: i32, gravity: f64) {
        let (entity, world) = self.entity_and_world(id);
        let pos = entity.body.block();
        entity.body.motion.y -= gravity;
        entity.body.motion += current(world, pos) * rules().bare.current_push;
        if in_lava(world, &entity.body) {
            entity.body.motion.y = 0.2;
        }

        slide(world, entity, 0.0);
        let friction = match entity.body.on_ground {
            true => world.block(entity.body.block().down()).slipperiness() * 0.98,
            false => 0.98,
        };
        let motion = &mut entity.body.motion;
        *motion = Vec3::new(motion.x * friction, motion.y * 0.98, motion.z * friction);
        if entity.body.on_ground && motion.y.abs() > 0.05 {
            motion.y *= -0.5;
        }
    }

    fn tick_vehicle(&mut self, id: i32, tick: fn(&mut Game, i32)) {
        let from = self.entities[&id].body.place();
        tick(self, id);
        let to = self.entities[&id].body.place();
        if from != to {
            fire!(self, "vehicle_move", id, from, to);
        }
    }

    fn tick_item(&mut self, id: i32) {
        self.drift(id, 0.04);
        let (entity, world) = self.entity_and_world(id);
        let burns = in_lava(world, &entity.body) || world.block(entity.body.block()).id() == blocks::FIRE;
        let expired = entity.body.age >= ITEM_LIFE;
        if let EntityKind::Item { pickup_delay, .. } = &mut entity.kind {
            *pickup_delay -= 1;
        }

        let (dimension, pos) = (entity.body.dimension, entity.body.block());
        entity.body.removed |= burns;
        if burns {
            self.fizz(dimension, pos);
        }

        if expired {
            let stays = refused!(self, "item_despawn", id);
            let body = &mut self.entities.get_mut(&id).unwrap().body;
            body.age = 0;
            body.removed |= !stays;
        }

        self.press_plates_under(id);
    }

    fn tick_orb(&mut self, id: i32) {
        let entity = &self.entities[&id];
        let (dimension, pos) = (entity.body.dimension, entity.body.pos);
        let closest = self
            .players
            .values()
            .filter(|player| player.body.dimension == dimension && player.is_alive() && !player.is_spectator())
            .map(|player| (player.body.pos.raised(0.8) - pos) * (1.0 / 8.0))
            .min_by(|first, second| first.length_squared().total_cmp(&second.length_squared()));
        if let Some(pull) = closest.filter(|pull| pull.length_squared() < 1.0) {
            let distance = pull.length();
            let strength = (1.0 - distance) * (1.0 - distance);
            self.entities.get_mut(&id).unwrap().body.motion += pull.normalized() * (strength * 0.1);
        }

        self.drift(id, 0.03);
        let entity = self.entities.get_mut(&id).unwrap();
        entity.body.removed |= entity.body.age >= ITEM_LIFE;
    }

    fn merge_items(&mut self) {
        let items: Vec<(i32, Dimension, Vec3)> = self
            .entities
            .values()
            .filter(|entity| matches!(entity.kind, EntityKind::Item { .. }) && !entity.body.removed)
            .map(|entity| (entity.body.id, entity.body.dimension, entity.body.pos))
            .collect();
        for (index, (first, dimension, pos)) in items.iter().enumerate() {
            let near = items[index + 1..].iter().filter(|(_, other, spot)| {
                let gap = *spot - *pos;
                other == dimension && gap.x.abs() < 0.75 && gap.z.abs() < 0.75 && gap.y.abs() < 0.25
            });
            near.for_each(|(second, ..)| self.merge_pair(*first, *second));
        }
    }

    fn merge_pair(&mut self, first: i32, second: i32) {
        let stack_of = |id: i32| match &self.entities[&id].kind {
            EntityKind::Item { stack, .. } if !self.entities[&id].body.removed => Some(stack.clone()),
            _ => None,
        };
        let (Some(kept), Some(added)) = (stack_of(first), stack_of(second)) else {
            return;
        };

        let total = kept.count as u32 + added.count as u32;
        if !kept.stacks_with(&added) || total > kept.max_stack() as u32 {
            return;
        }

        if refused!(self, "item_merge", second, first) {
            return;
        }

        self.entities.get_mut(&second).unwrap().body.removed = true;
        if let EntityKind::Item { stack, .. } = &mut self.entities.get_mut(&first).unwrap().kind {
            stack.count = total as u8;
        }
    }

    fn tick_tnt(&mut self, id: i32) {
        self.drift(id, 0.04);
        let entity = self.entities.get_mut(&id).unwrap();
        if entity.body.on_ground {
            entity.body.motion.x *= 0.7;
            entity.body.motion.z *= 0.7;
        }

        let EntityKind::Tnt { fuse } = &mut entity.kind else {
            return;
        };

        *fuse -= 1;
        if *fuse > 0 {
            return;
        }

        entity.body.removed = true;
        let blast = Blast {
            dimension: entity.body.dimension,
            spot: entity.body.pos.raised(rules().tnt_blast_height),
            power: 4.0,
            fire: false,
            breaks: true,
            source: entity.owner,
            by: Some(id),
        };
        self.explode(blast);
    }

    fn tick_falling(&mut self, id: i32) {
        let (entity, world) = self.entity_and_world(id);
        let EntityKind::Falling { state } = entity.kind else {
            return;
        };

        entity.body.motion.y -= 0.04;
        slide(world, entity, 0.0);
        entity.body.motion = entity.body.motion * 0.98;
        let (dimension, pos) = (entity.body.dimension, entity.body.block());
        if !entity.body.on_ground {
            entity.body.removed |= entity.body.age > 600;
            return;
        }

        entity.body.removed = true;
        let distance = entity.body.fall_distance;
        if state.id() == blocks::ANVIL {
            self.crush(id, distance);
            self.world_event(dimension, pos, 1022, 0, None);
        }

        let current = self.world(dimension).block(pos);
        let free = current.is_replaceable() && !can_fall_through(self.world(dimension).block(pos.down()));
        if free {
            if self.may_alter(id, pos, state) {
                self.change_block(dimension, pos, state);
            }

            return;
        }

        self.scatter_item(dimension, pos, ItemStack::new(state.id() as i16, 1, (state.meta() & 3) as i16));
    }

    fn crush(&mut self, id: i32, distance: f32) {
        let body = &self.entities[&id].body;
        let area = body.aabb();
        let amount = ((distance - 1.0).ceil() * 2.0).min(40.0);
        let hit = self.living_in(body.dimension, |other| other.aabb().intersects(&area));
        for target in hit.into_iter().filter(|_| amount > 0.0) {
            self.hurt(target, Damage::plain(Cause::Squashed, amount));
        }
    }

    pub fn living_in(&self, dimension: Dimension, inside: impl Fn(&super::entity::Body) -> bool) -> Vec<i32> {
        let players = self.players.values().filter(|player| player.is_alive() && !player.is_spectator());
        let mobs = self
            .entities
            .values()
            .filter(|entity| entity.living.as_ref().is_some_and(|living| !living.is_dead()) && !entity.body.removed);
        let bodies = players.map(|player| &player.body).chain(mobs.map(|entity| &entity.body));

        bodies.filter(|body| body.dimension == dimension && inside(body)).map(|body| body.id).collect()
    }

    pub fn may_press(&mut self, id: i32, dimension: Dimension, pos: BlockPos) -> bool {
        if self.players.contains_key(&id) {
            return !self.interact(id, Action::Step, Some(pos), None).block;
        }

        !refused!(self, "press", id, Spot(dimension, pos))
    }

    pub fn press_plates_under(&mut self, id: i32) {
        let body = self.body(id).unwrap();
        let (dimension, area) = (body.dimension, body.aabb());
        let world = self.world(dimension);
        let is_trigger = |state: BlockState| state.is_pressure_plate() || state.id() == blocks::TRIPWIRE;
        let feet = area.blocks().filter(|pos| Aabb::in_block(*pos, &[0.0, 0.0, 0.0, 1.0, 0.25, 1.0]).intersects(&area));
        let found = feet.map(|pos| (pos, world.block(pos))).filter(|(_, state)| is_trigger(*state));
        for (pos, state) in found.collect::<Vec<_>>() {
            let pressed = match state.id() {
                blocks::TRIPWIRE => state.meta() & 1 != 0,
                _ => state.meta() != 0,
            };
            if pressed || !self.may_press(id, dimension, pos) {
                continue;
            }

            match state.id() {
                blocks::TRIPWIRE if state.meta() & 1 == 0 => self.trip_wire(dimension, pos, state),
                blocks::TRIPWIRE => {}
                _ if state.meta() == 0 => self.press_plate(dimension, pos, state),
                _ => {}
            }
        }
    }
}
