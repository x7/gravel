use super::Game;
use super::mob::MobKind;
use crate::data::blocks;
use crate::version::rules;
use crate::world::Dimension;
use crate::world::aabb::Aabb;
use crate::world::position::{BlockPos, Vec3};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Cats {
    Restless,
    Hesitant,
    Eager,
}

#[derive(Clone, Copy)]
pub struct Perch {
    pos: BlockPos,
    left: i32,
    reached: bool,
}

const PATIENCE: i32 = 1200;
const REACH: i32 = 8;
const BED_HEAD: u8 = 8;

impl Game {
    fn is_seat(&self, dimension: Dimension, pos: BlockPos) -> bool {
        let world = self.world(dimension);
        let state = world.block(pos);
        let inviting = match state.id() {
            blocks::CHEST => !self.is_container_open(dimension, pos),
            blocks::LIT_FURNACE => true,
            blocks::BED => state.meta() & BED_HEAD == 0,
            _ => false,
        };

        inviting && world.block(pos.up()).is_air()
    }

    fn seek_perch(&mut self, id: i32) -> Option<Perch> {
        let eager = rules().wild.cats == Cats::Eager;
        let mob = self.mob_of(id);
        mob.perch_pause -= 1;
        let bored = match eager {
            true => mob.perch_pause < 0,
            false => self.random.below(1000) < 7,
        };
        if !bored {
            return None;
        }

        let pause = self.random.between(200, 400);
        self.mob_of(id).perch_pause = pause;
        let body = &self.entities[&id].body;
        let (dimension, spot) = (body.dimension, body.pos);
        let middle = BlockPos::containing(spot);
        let around = (0..2).flat_map(|dy| {
            let row = move |dx| (-REACH..=REACH).map(move |dz| middle.offset(dx, dy, dz));
            (-REACH..=REACH).flat_map(row)
        });
        let distance = |pos: &BlockPos| pos.middle().distance_squared(spot);
        let pos = around
            .filter(|pos| self.is_seat(dimension, *pos))
            .min_by(|first, second| distance(first).total_cmp(&distance(second)))?;

        Some(Perch {
            pos,
            left: PATIENCE,
            reached: false,
        })
    }

    pub fn leave_perch(&mut self, id: i32) {
        let mob = self.mob_of(id);
        mob.perch = None;
        mob.perched = false;
    }

    pub fn perch_goal(&mut self, id: i32) -> Option<(Vec3, f64)> {
        const STEP: f64 = 0.7;

        let entity = &self.entities[&id];
        let (dimension, spot, mob) = (entity.body.dimension, entity.body.pos, entity.mob().unwrap());
        if mob.kind != MobKind::Ocelot || mob.owner.is_none() || rules().wild.cats == Cats::Restless {
            return None;
        }

        let mut perch = mob.perch.or_else(|| self.seek_perch(id))?;
        perch.left -= 1;
        if perch.left <= 0 || !self.is_seat(dimension, perch.pos) {
            self.leave_perch(id);
            return None;
        }

        let seat = perch.pos.up().middle();
        let there = (seat - spot).horizontal() < STEP && spot.y > perch.pos.y as f64 + 0.5;
        if there && !perch.reached {
            let longest = self.random.below(1200) + 1200;
            perch.left = 1200 + self.random.below(longest);
            perch.reached = true;
        }

        let near = spot.distance_squared(perch.pos.up().center()) < 1.0;
        let settled = near || rules().wild.cats != Cats::Eager;
        let mob = self.mob_of(id);
        mob.perch = Some(perch);
        mob.perched = there && settled;
        mob.wander = None;

        (!there).then_some((seat, mob.stroll_pace()))
    }

    pub fn is_sat_upon(&self, dimension: Dimension, pos: BlockPos) -> bool {
        let seat = Aabb::block(pos.up());

        rules().wild.cats != Cats::Restless
            && self.entities.values().any(|entity| {
                let cat = entity.mob().is_some_and(|mob| mob.kind == MobKind::Ocelot && (mob.sitting || mob.perched));
                cat && entity.body.dimension == dimension && entity.body.aabb().intersects(&seat)
            })
    }
}
