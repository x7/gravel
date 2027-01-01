use super::Game;
use super::plugins::wire::Spot;
use crate::data::blocks::{self, BlockState};
use crate::refused;
use crate::version::rules;
use crate::world::position::{BlockPos, FACES, Face, SIDES};
use crate::world::{Dimension, World};

const FALLING: u8 = 8;
const SEARCH: i32 = 4;

fn is_same(state: BlockState, water: bool) -> bool {
    match water {
        true => state.is_water(),
        false => state.is_lava(),
    }
}

fn still(water: bool) -> u16 {
    [blocks::LAVA, blocks::WATER][water as usize]
}

fn flowing(water: bool) -> u16 {
    [blocks::FLOWING_LAVA, blocks::FLOWING_WATER][water as usize]
}

fn stops_liquid(state: BlockState) -> bool {
    let special = matches!(
        state.id(),
        blocks::STANDING_SIGN
            | blocks::WALL_SIGN
            | blocks::LADDER
            | blocks::REEDS
            | blocks::PORTAL
            | blocks::END_PORTAL
    );
    let frail = matches!(
        state.id(),
        blocks::SNOW_LAYER
            | blocks::CARPET
            | blocks::UNPOWERED_REPEATER
            | blocks::POWERED_REPEATER
            | blocks::UNPOWERED_COMPARATOR
            | blocks::POWERED_COMPARATOR
            | blocks::SKULL
            | blocks::FLOWER_POT
            | blocks::COCOA
            | blocks::WATERLILY
    );

    special || state.is_door() || state.blocks_movement() && !frail
}

impl World {
    fn liquid_level(&self, pos: BlockPos, water: bool) -> Option<u8> {
        let state = self.block(pos);

        is_same(state, water).then(|| state.meta())
    }

    fn can_enter(&self, pos: BlockPos, water: bool) -> bool {
        let state = self.block(pos);

        self.is_loaded(pos) && !state.is_liquid() && !stops_liquid(state) || is_same(state, water) && state.meta() != 0
    }

    fn drop_distance(&self, pos: BlockPos, water: bool, depth: i32, from: Face) -> i32 {
        let mut best = 1000;
        for side in SIDES.into_iter().filter(|side| *side != from) {
            let next = pos.side(side);
            if !self.can_enter(next, water) {
                continue;
            }

            if !stops_liquid(self.block(next.down())) {
                return depth;
            }

            if depth < SEARCH {
                best = best.min(self.drop_distance(next, water, depth + 1, side.opposite()));
            }
        }

        best
    }

    fn best_sides(&self, pos: BlockPos, water: bool) -> Vec<Face> {
        let costs = SIDES.map(|side| {
            let next = pos.side(side);
            if !self.can_enter(next, water) {
                return i32::MAX;
            }

            match stops_liquid(self.block(next.down())) {
                true => self.drop_distance(next, water, 1, side.opposite()),
                false => 0,
            }
        });
        let best = *costs.iter().min().unwrap();
        let chosen = SIDES.into_iter().zip(costs).filter(|(_, cost)| *cost == best && best != i32::MAX);

        chosen.map(|(side, _)| side).collect()
    }
}

impl Game {
    fn flow_delay(&self, dimension: Dimension, water: bool) -> i64 {
        match (water, dimension) {
            (true, _) => 5,
            (false, Dimension::Nether) => 10,
            _ => 30,
        }
    }

    pub fn schedule_flow(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        if self.harden(dimension, pos, state) {
            return;
        }

        let delay = self.flow_delay(dimension, state.is_water());
        self.world_mut(dimension).schedule(pos, state.id(), delay);
    }

    pub fn liquid_changed(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        if self.harden(dimension, pos, state) {
            return;
        }

        let water = state.is_water();
        let awake = BlockState::new(flowing(water), state.meta());
        self.set_quietly(dimension, pos, awake);
        let delay = self.flow_delay(dimension, water);
        self.world_mut(dimension).schedule(pos, awake.id(), delay);
    }

    fn harden(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) -> bool {
        let touches = |face: &Face| self.world(dimension).block(pos.side(*face)).is_water();
        if !state.is_lava() || !FACES.iter().filter(|face| **face != Face::Down).any(touches) {
            return false;
        }

        let result = match state.meta() {
            0 => blocks::OBSIDIAN,
            1..=4 => blocks::COBBLESTONE,
            _ => return false,
        };
        self.change_block(dimension, pos, BlockState::new(result, 0));
        self.fizz(dimension, pos);

        true
    }

    pub fn fizz(&self, dimension: Dimension, pos: BlockPos) {
        self.sound(dimension, pos.center(), "random.fizz", 0.5, 2.4);
    }

    pub fn flow(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        let water = state.is_water();
        let step = match water || dimension == Dimension::Nether {
            true => 1,
            false => 2,
        };
        let mut level = state.meta();
        if level > 0 {
            let next = self.next_level(dimension, pos, water, step);
            let Some(next) = next else {
                self.change_block(dimension, pos, BlockState::AIR);
                return;
            };

            if next != level {
                level = next;
                self.change_block(dimension, pos, BlockState::new(flowing(water), level));
            }
        }

        let settled = BlockState::new(still(water), level);
        if self.world(dimension).block(pos).meta() == state.meta() {
            self.set_quietly(dimension, pos, settled);
        }

        self.spread_liquid(dimension, pos, water, level, step);
    }

    fn next_level(&self, dimension: Dimension, pos: BlockPos, water: bool, step: u8) -> Option<u8> {
        let world = self.world(dimension);
        let around: Vec<u8> = SIDES.iter().filter_map(|side| world.liquid_level(pos.side(*side), water)).collect();
        let sources = around.iter().filter(|level| **level == 0).count();
        let below = world.block(pos.down());
        let spring = below.is_water() && below.meta() == 0 && rules().handling.springs_stack;
        if water && sources >= 2 && (below.is_cube() || spring) {
            return Some(0);
        }

        if let Some(above) = world.liquid_level(pos.up(), water) {
            return Some(above | FALLING);
        }

        let lowest = around.into_iter().map(|level| [level, 0][(level >= FALLING) as usize]).min()?;
        let next = lowest + step;

        (next < FALLING).then_some(next)
    }

    fn spread_liquid(&mut self, dimension: Dimension, pos: BlockPos, water: bool, level: u8, step: u8) {
        let world = self.world(dimension);
        let below = world.block(pos.down());
        if !water && below.is_water() {
            self.change_block(dimension, pos.down(), BlockState::new(blocks::STONE, 0));
            return self.fizz(dimension, pos.down());
        }

        if world.can_enter(pos.down(), water) && pos.y > 0 {
            return self.pour(dimension, pos, pos.down(), water, level | FALLING);
        }

        if level != 0 && is_same(below, water) || !stops_liquid(below) && !below.is_liquid() {
            return;
        }

        let next = match level >= FALLING {
            true => step,
            false => level + step,
        };
        if next >= FALLING {
            return;
        }

        for side in world.best_sides(pos, water) {
            self.pour(dimension, pos, pos.side(side), water, next);
        }
    }

    fn pour(&mut self, dimension: Dimension, from: BlockPos, pos: BlockPos, water: bool, level: u8) {
        let current = self.world(dimension).block(pos);
        if is_same(current, water) && (current.meta() <= level || current.meta() >= FALLING) {
            return;
        }

        if refused!(self, "flow", Spot(dimension, from), Spot(dimension, pos)) {
            return;
        }

        if !current.is_air() && !current.is_liquid() {
            self.break_naturally(dimension, pos);
        }

        self.change_block(dimension, pos, BlockState::new(flowing(water), level));
    }
}
