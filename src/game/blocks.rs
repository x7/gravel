use std::collections::VecDeque;

use super::Game;
use super::drops::{Tool, drops};
use super::entity::EntityKind;
use super::plugins::wire::Spot;
use super::redstone::is_component as is_redstone;
use crate::data::blocks::{self, BlockState};
use crate::item::ItemStack;
use crate::refused;
use crate::version::rules;
use crate::world::position::{BlockPos, FACES, Face, SIDES, Vec3};
use crate::world::{Dimension, World};

const MAX_UPDATES: usize = 65536;

fn attached_face(state: BlockState) -> Face {
    match state.meta() & 7 {
        1 => Face::West,
        2 => Face::East,
        3 => Face::North,
        4 => Face::South,
        _ => Face::Down,
    }
}

fn lever_face(state: BlockState) -> Face {
    match state.meta() & 7 {
        0 | 7 => Face::Up,
        5 | 6 => Face::Down,
        _ => attached_face(state),
    }
}

fn button_face(state: BlockState) -> Face {
    match state.meta() & 7 {
        0 => Face::Up,
        5 => Face::Down,
        _ => attached_face(state),
    }
}

fn wall_face(state: BlockState) -> Face {
    Face::from_index(state.meta() as i32 & 7).unwrap_or(Face::North).opposite()
}

fn is_fertile(state: BlockState) -> bool {
    matches!(state.id(), blocks::GRASS | blocks::DIRT | blocks::FARMLAND)
}

impl World {
    fn is_firm(&self, pos: BlockPos, face: Face) -> bool {
        match face {
            Face::Up => self.is_solid_top(pos),
            _ => self.block(pos).is_sturdy(),
        }
    }

    fn holds(&self, pos: BlockPos, towards: Face) -> bool {
        self.is_firm(pos.side(towards), towards.opposite())
    }

    pub fn is_supported(&self, pos: BlockPos, state: BlockState) -> bool {
        let below = self.block(pos.down());
        let bright = || self.light_at(pos, 0) >= 8 || self.sees_sky(pos);
        match state.id() {
            blocks::TORCH | blocks::REDSTONE_TORCH | blocks::UNLIT_REDSTONE_TORCH => {
                let face = attached_face(state);
                let flipped = below.is_stairs() && below.meta() & 4 != 0;
                let fence = below.is_fence() && !rules().basics.bare_fences;
                let post = fence || flipped || rules().handling.torch_posts.contains(&below.id());
                self.holds(pos, face) || face == Face::Down && post
            }
            blocks::LEVER if state.meta() & 7 == 0 && rules().early.switches_land_anyhow => {
                SIDES.iter().chain(&[Face::Down]).any(|side| self.holds(pos, *side))
            }
            blocks::LEVER => self.holds(pos, lever_face(state)),
            blocks::STONE_BUTTON | blocks::WOODEN_BUTTON => self.holds(pos, button_face(state)),
            blocks::LADDER => self.holds(pos, wall_face(state)),
            blocks::WALL_SIGN | blocks::WALL_BANNER => self.block(pos.side(wall_face(state))).is_solid(),
            blocks::TRAPDOOR | blocks::IRON_TRAPDOOR => {
                let behind = [Face::South, Face::North, Face::East, Face::West][state.meta() as usize & 3];
                let block = self.block(pos.side(behind));
                let shines = matches!(block.id(), blocks::GLOWSTONE | blocks::REDSTONE_BLOCK);
                let stepped = block.is_slab() || block.is_stairs();
                block.is_sturdy() || stepped && rules().handling.trapdoors_fit_slabs || shines
            }
            blocks::COCOA => {
                let log = self.block(pos.side(super::placing::horizontal(state.meta() & 3)));
                log.id() == blocks::LOG && log.meta() & 3 == 3
            }
            blocks::STANDING_SIGN | blocks::STANDING_BANNER | blocks::CAKE => below.is_solid(),
            blocks::FLOWER_POT => self.is_solid_top(pos.down()),
            blocks::SAPLING | blocks::TALL_GRASS | blocks::YELLOW_FLOWER | blocks::RED_FLOWER => is_fertile(below),
            blocks::DOUBLE_PLANT => match state.meta() & 8 {
                0 => is_fertile(below) && self.block(pos.up()).id() == blocks::DOUBLE_PLANT,
                _ => below.id() == blocks::DOUBLE_PLANT,
            },
            blocks::DEAD_BUSH => {
                matches!(below.id(), blocks::SAND | blocks::HARDENED_CLAY | blocks::STAINED_CLAY | blocks::DIRT)
            }
            blocks::BROWN_MUSHROOM | blocks::RED_MUSHROOM => {
                let dark = self.light_at(pos, 0) < [13, 14][rules().early.mushrooms_stay_put as usize];
                matches!(below.id(), blocks::MYCELIUM)
                    || below == BlockState::new(blocks::DIRT, 2)
                    || dark && below.is_cube()
            }
            blocks::WHEAT | blocks::CARROTS | blocks::POTATOES | blocks::PUMPKIN_STEM | blocks::MELON_STEM => {
                below.id() == blocks::FARMLAND && bright()
            }
            blocks::NETHER_WART => below.id() == blocks::SOUL_SAND,
            blocks::CACTUS => {
                let soil = matches!(below.id(), blocks::SAND | blocks::CACTUS);
                soil && SIDES.iter().all(|side| !self.block(pos.side(*side)).blocks_movement())
            }
            blocks::REEDS => {
                let soil = is_fertile(below) || below.id() == blocks::SAND;
                let wet = SIDES.iter().any(|side| self.block(pos.down().side(*side)).is_water());
                below.id() == blocks::REEDS || soil && wet
            }
            blocks::WATERLILY => below.is_water() && below.meta() == 0 || below.id() == blocks::ICE,
            blocks::VINE => self.vine_sides(pos, state.meta()) > 0,
            blocks::SNOW_LAYER => {
                let full = below == BlockState::new(blocks::SNOW_LAYER, 7);
                let firm = below.is_cube() && below.id() != blocks::PACKED_ICE;
                full || firm || below.is_leaves() || matches!(below.id(), blocks::SOUL_SAND | blocks::REDSTONE_BLOCK)
            }
            blocks::CARPET => !below.is_air(),
            blocks::FIRE => self.is_firm(pos.down(), Face::Up) || self.burnable_near(pos),
            blocks::REDSTONE_WIRE => self.is_firm(pos.down(), Face::Up) || below.id() == blocks::GLOWSTONE,
            _ if state.is_pressure_plate() => {
                let post = below.id() == blocks::FENCE || !rules().olden.plates_need_wooden_fences;
                below.is_fence() && post && rules().basics.fences_hold_plates || self.is_solid_top(pos.down())
            }
            _ if is_diode(state) || state.is_rail() => self.is_solid_top(pos.down()),
            _ if state.is_door() => match state.meta() & 8 {
                0 => self.is_firm(pos.down(), Face::Up) && self.block(pos.up()).id() == state.id(),
                _ => below.id() == state.id(),
            },
            blocks::BED => {
                let facing = super::placing::horizontal(state.meta() & 3);
                let other = match state.meta() & 8 {
                    0 => pos.side(facing),
                    _ => pos.side(facing.opposite()),
                };
                self.block(other).id() == blocks::BED
            }
            blocks::PISTON_HEAD => {
                let facing = Face::from_index(state.meta() as i32 & 7).unwrap_or(Face::Up);
                let base = self.block(pos.side(facing.opposite()));
                matches!(base.id(), blocks::PISTON | blocks::STICKY_PISTON)
            }
            blocks::TRIPWIRE_HOOK => self.holds(pos, super::placing::horizontal(state.meta() & 3).opposite()),
            _ => true,
        }
    }

    pub fn fits_on_ground(&self, pos: BlockPos, state: BlockState) -> bool {
        match state.id() {
            blocks::PUMPKIN | blocks::LIT_PUMPKIN => self.is_solid_top(pos.down()),
            _ => {
                let below = self.block(pos.down());
                let picky = state.is_fence_gate() || state.is_fence() && rules().olden.early_fences;

                let stacked = state.is_fence() && below.is_fence();
                let refused = stacked && rules().basics.bare_fences;

                !picky || !refused && (below.is_solid() || stacked)
            }
        }
    }

    fn vine_sides(&self, pos: BlockPos, meta: u8) -> u8 {
        let above = self.block(pos.up());
        let hangs = [0, above.meta()][(above.id() == blocks::VINE) as usize];

        meta & (hangs | self.vine_walls(pos))
    }

    pub fn vine_walls(&self, pos: BlockPos) -> u8 {
        let sides = [(1, Face::South), (2, Face::West), (4, Face::North), (8, Face::East)];
        let held = sides.into_iter().filter(|(_, face)| {
            let wall = self.block(pos.side(*face));
            wall.is_leaves()
                || wall.is_cube()
                || wall.is_sturdy()
                || matches!(wall.id(), blocks::ICE | blocks::REDSTONE_BLOCK | blocks::END_PORTAL_FRAME)
        });

        held.map(|(bit, _)| bit).sum()
    }
}

pub fn is_diode(state: BlockState) -> bool {
    matches!(state.id(), blocks::UNPOWERED_REPEATER..=blocks::POWERED_REPEATER)
        || matches!(state.id(), blocks::UNPOWERED_COMPARATOR | blocks::POWERED_COMPARATOR)
}

fn falls(state: BlockState) -> bool {
    matches!(state.id(), blocks::SAND | blocks::GRAVEL | blocks::ANVIL | blocks::DRAGON_EGG)
}

pub fn can_fall_through(state: BlockState) -> bool {
    state.is_air() || state.is_liquid() || state.id() == blocks::FIRE
}

impl Game {
    pub fn change_block(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) -> bool {
        let old = self.world(dimension).block(pos);
        if !self.set_quietly(dimension, pos, state) {
            return false;
        }

        if old.id() != state.id()
            && !same_machine(old, state)
            && let Some(entity) = self.world_mut(dimension).remove_block_entity(pos)
        {
            self.spill(dimension, pos, entity);
        }

        self.block_added(dimension, pos, state);
        self.notify_around(dimension, pos);
        if is_redstone(old) || is_redstone(state) {
            self.power_changed(dimension, pos);
        }

        true
    }

    pub fn set_quietly(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) -> bool {
        let old = self.world(dimension).block(pos);
        let changed = self.world_mut(dimension).set_block(pos, state);
        if changed && old.id() != state.id() {
            self.alert_leaves(dimension, pos, old);
        }

        changed
    }

    pub fn notify_around(&mut self, dimension: Dimension, pos: BlockPos) {
        let mut queue: VecDeque<BlockPos> = FACES.iter().map(|face| pos.side(*face)).collect();
        while let Some(next) = queue.pop_front() {
            self.block_updates += 1;
            if self.block_updates > MAX_UPDATES {
                return;
            }

            if !self.may_react(dimension, next, pos) {
                continue;
            }

            if self.neighbour_changed(dimension, next) {
                queue.extend(FACES.iter().map(|face| next.side(*face)));
            }
        }
    }

    fn may_react(&mut self, dimension: Dimension, pos: BlockPos, cause: BlockPos) -> bool {
        if !self.wants("physics") || self.world(dimension).block(pos).is_air() {
            return true;
        }

        let changed = self.world(dimension).block(cause).id() as i32;

        !refused!(self, "physics", Spot(dimension, pos), changed)
    }

    fn block_added(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        if falls(state) {
            self.world_mut(dimension).schedule(pos, state.id(), 2);
        }

        if state.is_liquid() {
            self.schedule_flow(dimension, pos, state);
        }

        if state.id() == blocks::FIRE {
            if self.light_portal(dimension, pos) {
                return;
            }

            let delay = self.fire_delay();
            self.world_mut(dimension).schedule(pos, blocks::FIRE, delay);
        }

        let dormant = state.id() == blocks::GOLDEN_RAIL && rules().olden.new_rails_stay_unpowered;
        if !dormant {
            self.redstone_changed(dimension, pos);
        }
    }

    pub fn drop_if_loose(&mut self, dimension: Dimension, pos: BlockPos) -> bool {
        let world = self.world(dimension);
        let falls_off = !world.is_supported(pos, world.block(pos));
        if falls_off {
            self.break_naturally(dimension, pos);
        }

        falls_off
    }

    fn neighbour_changed(&mut self, dimension: Dimension, pos: BlockPos) -> bool {
        let state = self.world(dimension).block(pos);
        if state.is_air() {
            return false;
        }

        if self.drop_if_loose(dimension, pos) {
            return true;
        }

        if falls(state) {
            self.world_mut(dimension).schedule(pos, state.id(), 2);
        }

        if state.is_liquid() {
            self.liquid_changed(dimension, pos, state);
        }

        if state.is_leaves() {
            self.leaf_lets_go(dimension, pos, state);
        }

        if state.id() == blocks::PORTAL && !self.portal_holds(dimension, pos) {
            self.set_quietly(dimension, pos, BlockState::AIR);
            return true;
        }

        self.redstone_changed(dimension, pos);

        false
    }

    pub fn break_naturally(&mut self, dimension: Dimension, pos: BlockPos) {
        let state = self.world(dimension).block(pos);
        let shears = ItemStack::new(crate::data::items::SHEARS, 1, 0);
        let tool = match state.id() {
            blocks::VINE | blocks::TALL_GRASS | blocks::DOUBLE_PLANT | blocks::DEAD_BUSH | blocks::SNOW_LAYER => {
                Tool::NONE
            }
            _ => Tool::held(Some(&shears)),
        };
        let loot = match state.info().needs_tool {
            true => vec![ItemStack::new(state.id() as i16, 1, 0)],
            false => drops(state, &tool, &mut self.random),
        };
        let left = match state.id() {
            blocks::SNOW_LAYER | blocks::FIRE | blocks::PISTON_HEAD => Vec::new(),
            _ => loot,
        };
        if !self.set_quietly(dimension, pos, BlockState::AIR) {
            return;
        }

        if let Some(entity) = self.world_mut(dimension).remove_block_entity(pos) {
            self.spill(dimension, pos, entity);
        }

        if self.level.rule("doTileDrops") {
            left.into_iter().for_each(|stack| self.scatter_item(dimension, pos, stack));
        }
    }

    pub fn destroy_block(&mut self, dimension: Dimension, pos: BlockPos) {
        let state = self.world(dimension).block(pos);
        if state.is_air() {
            return;
        }

        self.world_event(dimension, pos, 2001, state.id() as i32 | (state.meta() as i32) << 12, None);
        self.break_naturally(dimension, pos);
        self.notify_around(dimension, pos);
    }

    pub fn tick_blocks(&mut self) {
        for dimension in Dimension::ALL {
            if self.worlds.len() <= dimension as usize {
                continue;
            }

            for (pos, block) in self.world_mut(dimension).due_ticks(65536) {
                let state = self.world(dimension).block(pos);
                if state.id() == block {
                    self.scheduled_tick(dimension, pos, state);
                }
            }

            self.random_ticks(dimension);
        }
    }

    fn scheduled_tick(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        if falls(state) {
            return self.try_to_fall(dimension, pos, state);
        }

        if state.is_liquid() {
            return self.flow(dimension, pos, state);
        }

        if state.id() == blocks::FIRE {
            return self.tick_fire_block(dimension, pos, state);
        }

        self.redstone_tick(dimension, pos, state);
    }

    fn try_to_fall(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        if pos.y <= 0 || !can_fall_through(self.world(dimension).block(pos.down())) {
            return;
        }

        let id = self.spawn(dimension, pos.middle(), Vec3::ZERO, EntityKind::Falling { state });
        if !self.may_alter(id, pos, BlockState::AIR) {
            self.entities.get_mut(&id).unwrap().body.removed = true;
            return;
        }

        self.change_block(dimension, pos, BlockState::AIR);
    }

    pub fn move_dragon_egg(&mut self, dimension: Dimension, pos: BlockPos) {
        for _ in 0..1000 {
            let mut shift = |range: i32| self.random.below(range) - self.random.below(range);
            let target = pos.offset(shift(16), shift(8), shift(16));
            if self.world(dimension).block(target).is_air() && target.y > 0 {
                if refused!(self, "flow", Spot(dimension, pos), Spot(dimension, target)) {
                    return;
                }

                let egg = self.world(dimension).block(pos);
                self.change_block(dimension, pos, BlockState::AIR);
                self.change_block(dimension, target, egg);
                return;
            }
        }
    }
}

fn same_machine(old: BlockState, new: BlockState) -> bool {
    let furnace = |state: BlockState| matches!(state.id(), blocks::FURNACE | blocks::LIT_FURNACE);
    let comparator =
        |state: BlockState| matches!(state.id(), blocks::UNPOWERED_COMPARATOR | blocks::POWERED_COMPARATOR);

    furnace(old) && furnace(new) || comparator(old) && comparator(new)
}
