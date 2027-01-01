use std::collections::BTreeMap;

use super::Game;
use super::block_entity::BlockEntity;
use super::blocks::is_diode;
use super::entity::{Entity, EntityKind};
use super::placing::horizontal;
use super::plugins::wire::Spot;
use crate::data::blocks::{self, BlockState};
use crate::fire;
use crate::item::{ItemStack, Slot};
use crate::nbt::Tag;
use crate::version::{rules, wire};
use crate::world::aabb::Aabb;
use crate::world::position::{BlockPos, FACES, Face, SIDES};
use crate::world::{Dimension, World};

const MAX_WIRES: usize = 4096;

fn attached(state: BlockState) -> Face {
    let index = state.meta() & 7;
    match state.id() {
        blocks::LEVER if matches!(index, 0 | 7) => Face::Up,
        blocks::STONE_BUTTON | blocks::WOODEN_BUTTON if index == 0 => Face::Up,
        _ => match index {
            1 => Face::West,
            2 => Face::East,
            3 => Face::North,
            4 => Face::South,
            _ => Face::Down,
        },
    }
}

fn is_torch(state: BlockState) -> bool {
    matches!(state.id(), blocks::REDSTONE_TORCH | blocks::UNLIT_REDSTONE_TORCH)
}

pub fn is_component(state: BlockState) -> bool {
    let named = matches!(
        state.id(),
        blocks::REDSTONE_WIRE
            | blocks::LEVER
            | blocks::REDSTONE_BLOCK
            | blocks::DETECTOR_RAIL
            | blocks::TRAPPED_CHEST
            | blocks::TRIPWIRE_HOOK
            | blocks::DAYLIGHT_DETECTOR
            | blocks::DAYLIGHT_DETECTOR_INVERTED
    );

    named || is_torch(state) || is_diode(state) || state.is_button() || state.is_pressure_plate()
}

fn diode_output(state: BlockState) -> Face {
    horizontal(state.meta() & 3).opposite()
}

pub fn instrument(below: BlockState) -> u8 {
    match below.id() {
        blocks::SAND | blocks::GRAVEL | blocks::SOUL_SAND => 2,
        blocks::GLASS | blocks::STAINED_GLASS | blocks::GLOWSTONE | blocks::SEA_LANTERN => 3,
        _ if below.info().speeds.contains_key(&274) => 1,
        _ if below.info().speeds.get(&271) == Some(&2.0) => 4,
        _ => 0,
    }
}

pub fn note_sound(instrument: u8, note: u8) -> (&'static str, f32) {
    const NAMES: [&str; 5] = ["note.harp", "note.bd", "note.snare", "note.hat", "note.bassattack"];

    (NAMES[instrument as usize % NAMES.len()], 2f32.powf((note as f32 - 12.0) / 12.0))
}

pub fn fullness(slots: &[Slot]) -> u8 {
    let filled = slots.iter().flatten();
    let total: f32 = filled.clone().map(|stack| stack.count as f32 / stack.max_stack() as f32).sum();

    (total / slots.len() as f32 * 14.0) as u8 + filled.count().min(1) as u8
}

impl World {
    fn wire_points(&self, pos: BlockPos, side: Face) -> bool {
        let joins = |side: Face| {
            let next = pos.side(side);
            let state = self.block(next);
            let climbs = !self.block(pos.up()).is_cube() && self.block(next.up()).id() == blocks::REDSTONE_WIRE;
            let drops = !state.is_cube() && self.block(next.down()).id() == blocks::REDSTONE_WIRE;
            let repeater = matches!(state.id(), blocks::UNPOWERED_REPEATER | blocks::POWERED_REPEATER);
            let in_line = [side, side.opposite()].contains(&diode_output(state));
            let bends = in_line && !rules().basics.dust_ignores_repeaters;
            is_component(state) && (!repeater || bends) || climbs || drops
        };
        let sides = SIDES.map(joins);
        let index = |side: Face| sides[side as usize - 2];
        if !sides.contains(&true) {
            return true;
        }

        let crossed = index(side.clockwise()) || index(side.clockwise().opposite());

        index(side) || !crossed && index(side.opposite())
    }

    fn weak_power(&self, pos: BlockPos, towards: Face, wires: bool) -> u8 {
        let state = self.block(pos);
        let on = state.meta() & 8 != 0;
        match state.id() {
            blocks::REDSTONE_BLOCK => 15,
            blocks::REDSTONE_TORCH => (attached(state) != towards) as u8 * 15,
            blocks::LEVER | blocks::STONE_BUTTON | blocks::WOODEN_BUTTON | blocks::DETECTOR_RAIL => on as u8 * 15,
            blocks::TRIPWIRE_HOOK => on as u8 * 15,
            blocks::TRAPPED_CHEST => match self.block_entity(pos) {
                Some(BlockEntity::Container(chest)) => chest.viewers,
                _ => 0,
            },
            blocks::STONE_PRESSURE_PLATE | blocks::WOODEN_PRESSURE_PLATE => (state.meta() > 0) as u8 * 15,
            blocks::LIGHT_PLATE | blocks::HEAVY_PLATE => state.meta(),
            blocks::DAYLIGHT_DETECTOR | blocks::DAYLIGHT_DETECTOR_INVERTED => state.meta(),
            blocks::REDSTONE_WIRE if !wires || towards == Face::Up => 0,
            blocks::REDSTONE_WIRE if towards == Face::Down || self.wire_points(pos, towards) => state.meta(),
            blocks::POWERED_REPEATER => (diode_output(state) == towards) as u8 * 15,
            blocks::POWERED_COMPARATOR | blocks::UNPOWERED_COMPARATOR if diode_output(state) == towards => {
                self.comparator_output(pos)
            }
            _ => 0,
        }
    }

    fn comparator_output(&self, pos: BlockPos) -> u8 {
        match self.block_entity(pos) {
            Some(BlockEntity::Other { data, .. }) => data.int_or("OutputSignal", 0) as u8,
            _ => 0,
        }
    }

    fn strong_power(&self, pos: BlockPos, towards: Face, wires: bool) -> u8 {
        let state = self.block(pos);
        let through = match state.id() {
            blocks::REDSTONE_TORCH => towards == Face::Up,
            blocks::LEVER | blocks::STONE_BUTTON | blocks::WOODEN_BUTTON => attached(state) == towards,
            blocks::DETECTOR_RAIL | blocks::TRAPPED_CHEST => towards == Face::Down,
            blocks::TRIPWIRE_HOOK => horizontal(state.meta() & 3).opposite() == towards,
            blocks::REDSTONE_WIRE => true,
            _ if state.is_pressure_plate() => towards == Face::Down,
            _ => is_diode(state),
        };

        through as u8 * self.weak_power(pos, towards, wires)
    }

    fn signal(&self, pos: BlockPos, towards: Face, wires: bool) -> u8 {
        if !self.block(pos).is_cube() {
            return self.weak_power(pos, towards, wires);
        }

        let into = FACES.iter().map(|face| self.strong_power(pos.side(*face), face.opposite(), wires));

        into.max().unwrap_or(0)
    }

    fn input(&self, pos: BlockPos, wires: bool) -> u8 {
        let around = FACES.iter().map(|face| self.signal(pos.side(*face), face.opposite(), wires));

        around.max().unwrap_or(0)
    }

    pub fn power_from(&self, pos: BlockPos, side: Option<Face>, direct: bool) -> u8 {
        let one = |face: Face| match direct {
            true => self.strong_power(pos.side(face), face.opposite(), true),
            false => self.signal(pos.side(face), face.opposite(), true),
        };

        side.map_or_else(|| FACES.into_iter().map(one).max().unwrap_or(0), one)
    }

    pub fn is_powered(&self, pos: BlockPos) -> bool {
        self.input(pos, true) > 0
    }

    fn runs_dispenser(&self, pos: BlockPos) -> bool {
        self.is_powered(pos) || self.is_powered(pos.up())
    }

    fn linked_wires(&self, pos: BlockPos) -> Vec<BlockPos> {
        let is_wire = |pos: BlockPos| self.block(pos).id() == blocks::REDSTONE_WIRE;
        let covered = self.block(pos.up()).is_cube();
        let mut ret = Vec::new();
        for side in SIDES {
            let next = pos.side(side);
            let solid = self.block(next).is_cube();
            ret.extend(is_wire(next).then_some(next));
            ret.extend((!covered && is_wire(next.up())).then_some(next.up()));
            ret.extend((!solid && is_wire(next.down())).then_some(next.down()));
        }

        ret
    }

    fn wire_levels(&self, start: BlockPos) -> BTreeMap<BlockPos, u8> {
        let mut levels = BTreeMap::from([(start, 0)]);
        let mut queue = vec![start];
        while let Some(pos) = queue.pop() {
            for next in self.linked_wires(pos) {
                if levels.len() < MAX_WIRES && !levels.contains_key(&next) {
                    levels.insert(next, 0);
                    queue.push(next);
                }
            }
        }

        let mut buckets: Vec<Vec<BlockPos>> = vec![Vec::new(); 16];
        for pos in levels.keys() {
            buckets[self.input(*pos, false) as usize].push(*pos);
        }

        for level in (1..16).rev() {
            for pos in std::mem::take(&mut buckets[level]) {
                if levels[&pos] >= level as u8 {
                    continue;
                }

                levels.insert(pos, level as u8);
                let weaker = self.linked_wires(pos).into_iter().filter(|next| levels.contains_key(next));
                buckets[level - 1].extend(weaker);
            }
        }

        levels
    }
}

fn gives_power(state: BlockState) -> bool {
    let wired = matches!(
        state.id(),
        blocks::REDSTONE_WIRE
            | blocks::REDSTONE_TORCH
            | blocks::UNLIT_REDSTONE_TORCH
            | blocks::LEVER
            | blocks::DETECTOR_RAIL
            | blocks::TRIPWIRE_HOOK
    );

    wired || is_diode(state) || state.is_button() || state.is_pressure_plate()
}

fn strength(state: BlockState) -> u8 {
    match state.id() {
        blocks::REDSTONE_TORCH | blocks::POWERED_REPEATER => 15,
        blocks::LEVER => (state.meta() >> 3) * 15,
        blocks::STONE_PRESSURE_PLATE | blocks::WOODEN_PRESSURE_PLATE => state.meta() * 15,
        _ if state.is_button() => (state.meta() >> 3) * 15,
        _ if state.is_pressure_plate() => state.meta(),
        _ => 0,
    }
}

impl Game {
    pub fn power_changed(&mut self, dimension: Dimension, pos: BlockPos) {
        let mut spots: Vec<BlockPos> = FACES
            .iter()
            .flat_map(|face| FACES.iter().map(|next| pos.side(*face).side(*next)).chain([pos.side(*face)]))
            .filter(|spot| *spot != pos)
            .collect();
        spots.sort();
        spots.dedup();
        spots.iter().for_each(|spot| self.redstone_changed(dimension, *spot));
        if rules().handling.simple_dispensers && gives_power(self.world(dimension).block(pos)) {
            spots.iter().for_each(|spot| self.nudge_dispenser(dimension, *spot));
        }

        if rules().olden.mirrored_doors_stand_open {
            spots.into_iter().for_each(|spot| self.power_olden_door(dimension, spot));
        }
    }

    pub fn switch(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        let (old, new) = (strength(self.world(dimension).block(pos)), strength(state));
        if (self.current(dimension, pos, old, new) > 0) != (new > 0) {
            return;
        }

        if self.world_mut(dimension).set_block(pos, state) {
            self.power_changed(dimension, pos);
        }
    }

    pub fn redstone_changed(&mut self, dimension: Dimension, pos: BlockPos) {
        let state = self.world(dimension).block(pos);
        match state.id() {
            blocks::REDSTONE_WIRE => self.update_wires(dimension, pos),
            blocks::REDSTONE_TORCH | blocks::UNLIT_REDSTONE_TORCH => {
                if self.torch_should_flip(dimension, pos, state) {
                    self.world_mut(dimension).schedule(pos, state.id(), 2);
                }
            }
            blocks::REDSTONE_LAMP if self.world(dimension).is_powered(pos) => {
                if self.current(dimension, pos, 0, 15) == 0 {
                    return;
                }

                self.set_quietly(dimension, pos, BlockState::new(blocks::LIT_REDSTONE_LAMP, 0));
            }
            blocks::LIT_REDSTONE_LAMP if !self.world(dimension).is_powered(pos) => {
                self.world_mut(dimension).schedule(pos, state.id(), 4);
            }
            blocks::TNT if self.world(dimension).is_powered(pos) => {
                self.change_block(dimension, pos, BlockState::AIR);
                self.prime_tnt(dimension, pos, 80, None);
            }
            blocks::PISTON | blocks::STICKY_PISTON => {
                let extended = state.meta() & 8 != 0;
                if self.world(dimension).is_powered(pos) != extended {
                    self.world_mut(dimension).schedule(pos, state.id(), 1);
                }
            }
            blocks::DISPENSER | blocks::DROPPER => self.trigger_dispenser(dimension, pos, state),
            blocks::HOPPER => {
                let off = self.world(dimension).is_powered(pos) as u8 * 8;
                self.set_quietly(dimension, pos, state.with_meta(state.meta() & 7 | off));
            }
            blocks::NOTEBLOCK => self.trigger_note(dimension, pos),
            blocks::RAIL | blocks::GOLDEN_RAIL | blocks::ACTIVATOR_RAIL => self.power_rail(dimension, pos, state),
            blocks::COMMAND_BLOCK => self.trigger_command(dimension, pos),
            blocks::TRIPWIRE | blocks::TRIPWIRE_HOOK => self.check_tripwire(dimension, pos),
            _ if is_diode(state) => self.check_diode(dimension, pos, state),
            _ if state.is_door() && !rules().olden.mirrored_doors_stand_open => self.power_door(dimension, pos, state),
            _ if state.is_fence_gate() && rules().olden.gates_ignore_redstone => {}
            _ if state.is_fence_gate() || matches!(state.id(), blocks::TRAPDOOR | blocks::IRON_TRAPDOOR) => {
                self.power_flap(dimension, pos, state);
            }
            _ => {}
        }
    }

    fn update_wires(&mut self, dimension: Dimension, pos: BlockPos) {
        let levels = self.world(dimension).wire_levels(pos);
        let mut changed = Vec::new();
        for (pos, level) in levels {
            let old = self.world(dimension).block(pos).meta();
            let level = match old == level {
                true => continue,
                false => self.current(dimension, pos, old, level),
            };
            if self.set_quietly(dimension, pos, BlockState::new(blocks::REDSTONE_WIRE, level)) {
                changed.push(pos);
            }
        }

        changed.into_iter().for_each(|pos| self.power_changed(dimension, pos));
    }

    fn torch_should_flip(&self, dimension: Dimension, pos: BlockPos, state: BlockState) -> bool {
        let base = attached(state);
        let powered = self.world(dimension).signal(pos.side(base), base.opposite(), true) > 0;

        powered == (state.id() == blocks::REDSTONE_TORCH)
    }

    fn check_diode(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        if matches!(state.id(), blocks::UNPOWERED_COMPARATOR | blocks::POWERED_COMPARATOR) {
            return self.world_mut(dimension).schedule(pos, state.id(), 2);
        }

        let powered = self.repeater_input(dimension, pos, state) > 0;
        let lit = state.id() == blocks::POWERED_REPEATER;
        if powered != lit && !self.repeater_locked(dimension, pos, state) {
            let delay = (state.meta() as i64 >> 2) * 2 + 2;
            self.world_mut(dimension).schedule(pos, state.id(), delay);
        }
    }

    fn repeater_input(&self, dimension: Dimension, pos: BlockPos, state: BlockState) -> u8 {
        let back = diode_output(state).opposite();
        let world = self.world(dimension);
        let behind = world.block(pos.side(back));
        let passing = behind.id() == blocks::REDSTONE_WIRE && !rules().basics.dust_ignores_repeaters;
        let wire = [0, behind.meta()][passing as usize];

        world.signal(pos.side(back), back.opposite(), true).max(wire)
    }

    fn repeater_locked(&self, dimension: Dimension, pos: BlockPos, state: BlockState) -> bool {
        if !rules().handling.repeaters_lock {
            return false;
        }

        let side = diode_output(state).clockwise();
        let world = self.world(dimension);
        let locks = |face: Face| {
            let beside = world.block(pos.side(face));
            is_diode(beside) && world.weak_power(pos.side(face), face.opposite(), true) > 0
        };

        locks(side) || locks(side.opposite())
    }

    pub fn redstone_tick(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        match state.id() {
            blocks::REDSTONE_TORCH | blocks::UNLIT_REDSTONE_TORCH => self.flip_torch(dimension, pos, state),
            blocks::LIT_REDSTONE_LAMP if !self.world(dimension).is_powered(pos) => {
                if self.current(dimension, pos, 15, 0) > 0 {
                    return;
                }

                self.set_quietly(dimension, pos, BlockState::new(blocks::REDSTONE_LAMP, 0));
            }
            blocks::UNPOWERED_REPEATER | blocks::POWERED_REPEATER => self.flip_repeater(dimension, pos, state),
            blocks::UNPOWERED_COMPARATOR | blocks::POWERED_COMPARATOR => self.compare(dimension, pos, state),
            blocks::PISTON | blocks::STICKY_PISTON => self.move_piston(dimension, pos, state),
            blocks::DISPENSER | blocks::DROPPER => self.dispense(dimension, pos, state),
            blocks::DETECTOR_RAIL => self.press_rail(dimension, pos, state),
            blocks::TRIPWIRE => self.relax_wire(dimension, pos, state),
            blocks::TRIPWIRE_HOOK => self.check_hook(dimension, pos),
            blocks::COMMAND_BLOCK => self.fire_command(dimension, pos),
            _ if state.is_button() && state.meta() & 8 != 0 => {
                self.sound(dimension, pos.center(), "random.click", 0.3, 0.5);
                self.switch(dimension, pos, state.with_meta(state.meta() & 7));
            }
            _ if state.is_pressure_plate() => self.press_plate(dimension, pos, state),
            _ => {}
        }
    }

    fn flip_torch(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        if !self.torch_should_flip(dimension, pos, state) {
            return;
        }

        let lit = state.id() == blocks::REDSTONE_TORCH;
        let now = self.tick;
        self.torches.retain(|(_, tick)| now - tick < 60);
        let flips = self.torches.iter().filter(|(torch, _)| *torch == pos).count();
        if lit {
            self.torches.push((pos, now));
        }

        if lit && flips >= 7 {
            self.fizz(dimension, pos);
            self.world_mut(dimension).schedule(pos, blocks::UNLIT_REDSTONE_TORCH, 160);
        }

        let next = [blocks::REDSTONE_TORCH, blocks::UNLIT_REDSTONE_TORCH][lit as usize];
        self.switch(dimension, pos, BlockState::new(next, state.meta()));
    }

    fn flip_repeater(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        if self.repeater_locked(dimension, pos, state) {
            return;
        }

        let powered = self.repeater_input(dimension, pos, state) > 0;
        let lit = state.id() == blocks::POWERED_REPEATER;
        if lit && powered {
            return;
        }

        let next = [blocks::POWERED_REPEATER, blocks::UNPOWERED_REPEATER][lit as usize];
        self.switch(dimension, pos, BlockState::new(next, state.meta()));
        if !lit && !powered {
            let delay = (state.meta() as i64 >> 2) * 2 + 2;
            self.world_mut(dimension).schedule(pos, next, delay);
        }
    }

    fn compare(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        let output = diode_output(state);
        let back = output.opposite();
        let world = self.world(dimension);
        let behind = pos.side(back);
        let through = world.block(behind).is_cube();
        let measured = self.measure(dimension, behind).or_else(|| {
            let framed = through.then(|| self.frame_signal(dimension, behind)).flatten();
            framed.or_else(|| through.then(|| self.measure(dimension, behind.side(back))).flatten())
        });
        let input = match measured {
            Some(level) => level,
            None => self.repeater_input(dimension, pos, state),
        };
        let beside = |face: Face| {
            let next = world.block(pos.side(face));
            match next.id() == blocks::REDSTONE_WIRE {
                true => next.meta(),
                false if is_component(next) => world.weak_power(pos.side(face), face.opposite(), true),
                false => 0,
            }
        };
        let side = beside(output.clockwise()).max(beside(output.clockwise().opposite()));
        let level = match state.meta() & 4 != 0 {
            true => input.saturating_sub(side),
            false => input * (input >= side) as u8,
        };
        if world.comparator_output(pos) == level {
            return;
        }

        let data = crate::nbt::Compound::new().with("OutputSignal", level as i32);
        self.world_mut(dimension).set_block_entity(
            pos,
            BlockEntity::Other {
                id: "Comparator".into(),
                data,
            },
        );
        let next = [blocks::UNPOWERED_COMPARATOR, blocks::POWERED_COMPARATOR][(level > 0) as usize];
        self.set_quietly(dimension, pos, BlockState::new(next, state.meta() & 7));
        self.power_changed(dimension, pos);
    }

    fn measure(&self, dimension: Dimension, pos: BlockPos) -> Option<u8> {
        let world = self.world(dimension);
        let state = world.block(pos);
        let entity = world.block_entity(pos);
        let number = |name: &str| match entity {
            Some(BlockEntity::Other { data, .. }) => data.int_or(name, 0),
            _ => 0,
        };
        match state.id() {
            blocks::CAKE => Some((7 - state.meta().min(6)) * 2),
            blocks::CAULDRON => Some(state.meta() & 3),
            blocks::END_PORTAL_FRAME => Some((state.meta() & 4 != 0) as u8 * 15),
            blocks::COMMAND_BLOCK => Some(number("SuccessCount").clamp(0, 15) as u8),
            blocks::JUKEBOX => {
                let record = match entity {
                    Some(BlockEntity::Other { data, .. }) => data.compound("RecordItem").and_then(ItemStack::from_nbt),
                    _ => None,
                };
                Some(record.map_or(0, |record| (record.id - 2255).clamp(1, 15) as u8))
            }
            blocks::DETECTOR_RAIL => {
                self.cart_at(dimension, pos).map(|cart| fullness(self.entities[&cart].slots().unwrap()))
            }
            _ => {
                let chests = self.chest_halves(dimension, pos);
                let slots = chests.iter().filter_map(|half| world.block_entity(*half)?.slots()).flatten();
                let slots: Vec<Slot> = slots.cloned().collect();
                (!slots.is_empty()).then(|| fullness(&slots))
            }
        }
    }

    pub fn containers_changed(&mut self, dimension: Dimension, pos: BlockPos) {
        for side in SIDES {
            for spot in [pos.side(side), pos.side(side).side(side)] {
                let state = self.world(dimension).block(spot);
                if matches!(state.id(), blocks::UNPOWERED_COMPARATOR | blocks::POWERED_COMPARATOR) {
                    self.world_mut(dimension).schedule(spot, state.id(), 2);
                }
            }
        }
    }

    fn obeys(&mut self, dimension: Dimension, pos: BlockPos, powered: bool) -> bool {
        let new = powered as u8 * 15;

        (self.current(dimension, pos, 15 - new, new) > 0) == powered
    }

    fn power_door(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        let lower = [pos, pos.down()][(state.meta() & 8 != 0) as usize];
        let world = self.world(dimension);
        let (bottom, top) = (world.block(lower), world.block(lower.up()));
        if bottom.id() != top.id() {
            return;
        }

        let powered = world.is_powered(lower) || world.is_powered(lower.up());
        if powered == (top.meta() & 2 != 0) || !self.obeys(dimension, lower, powered) {
            return;
        }

        self.set_quietly(dimension, lower.up(), top.with_meta(top.meta() & !2 | (powered as u8) << 1));
        if powered != (bottom.meta() & 4 != 0) {
            self.turn_door(dimension, lower, None);
        }
    }

    fn power_olden_door(&mut self, dimension: Dimension, pos: BlockPos) {
        let world = self.world(dimension);
        let state = world.block(pos);
        if !state.is_door() || state.meta() & 8 != 0 || world.block(pos.up()).id() != state.id() {
            return;
        }

        let powered = world.is_powered(pos) || world.is_powered(pos.up());
        if powered != (state.meta() & 4 != 0) && self.obeys(dimension, pos, powered) {
            self.turn_door(dimension, pos, None);
        }
    }

    pub fn turn_door(&mut self, dimension: Dimension, lower: BlockPos, by: Option<i32>) {
        let bottom = self.world(dimension).block(lower);
        let opened = bottom.meta() & 4 == 0;
        self.set_quietly(dimension, lower, bottom.with_meta(bottom.meta() ^ 4));
        if rules().olden.mirrored_doors_stand_open {
            self.set_quietly(dimension, lower.up(), bottom.with_meta(bottom.meta() ^ 4 | 8));
        }

        self.world_event(dimension, lower, [1006, 1003][opened as usize], 0, by);
    }

    fn power_flap(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        let powered = self.world(dimension).is_powered(pos);
        let near = FACES.iter().any(|face| is_component(self.world(dimension).block(pos.side(*face))));
        let open = state.meta() & 4 != 0;
        if powered == open || !powered && !near || !self.obeys(dimension, pos, powered) {
            return;
        }

        self.set_quietly(dimension, pos, state.with_meta(state.meta() ^ 4));
        self.world_event(dimension, pos, [1006, 1003][powered as usize], 0, None);
    }

    pub fn use_switch(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        if state.id() == blocks::LEVER {
            let pitch = [0.6, 0.5][(state.meta() >> 3) as usize];
            self.sound(dimension, pos.center(), "random.click", 0.3, pitch);
            return self.switch(dimension, pos, state.with_meta(state.meta() ^ 8));
        }

        if state.meta() & 8 != 0 {
            return;
        }

        self.sound(dimension, pos.center(), "random.click", 0.3, 0.6);
        self.switch(dimension, pos, state.with_meta(state.meta() | 8));
        let delay = [20, 30][(state.id() == blocks::WOODEN_BUTTON) as usize];
        self.world_mut(dimension).schedule(pos, state.id(), delay);
    }

    pub fn press_plate(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        let area = Aabb::in_block(pos, &[0.125, 0.0, 0.125, 0.875, 0.25, 0.875]);
        let living = self
            .players
            .values()
            .filter(|player| !player.is_spectator() && player.is_alive())
            .map(|player| &player.body)
            .chain(self.entities.values().filter(|entity| entity.living.is_some()).map(|entity| &entity.body));
        let on_top = |body: &&super::entity::Body| body.dimension == dimension && body.aabb().intersects(&area);
        let mobs = living.filter(on_top).count() as i32;
        let light = |entity: &&Entity| {
            rules().olden.arrows_miss_plates && matches!(entity.kind, EntityKind::Arrow(_)) || entity.living.is_some()
        };
        let things = self.entities.values().filter(|entity| !light(entity)).map(|entity| &entity.body);
        let total = mobs + things.filter(on_top).count() as i32;
        let level = match state.id() {
            blocks::STONE_PRESSURE_PLATE => mobs.min(1),
            blocks::WOODEN_PRESSURE_PLATE => total.min(1),
            blocks::LIGHT_PLATE => total.min(15),
            _ => (total + 9) / 10,
        };
        if level > 0 {
            self.world_mut(dimension).schedule(pos, state.id(), 20);
        }

        if level.min(15) as u8 == state.meta() {
            return;
        }

        if (level > 0) != (state.meta() > 0) {
            self.sound(dimension, pos.center(), "random.click", 0.3, [0.5, 0.6][(level > 0) as usize]);
        }

        self.switch(dimension, pos, state.with_meta(level.min(15) as u8));
    }

    fn nudge_dispenser(&mut self, dimension: Dimension, pos: BlockPos) {
        let world = self.world_mut(dimension);
        if world.block(pos).id() == blocks::DISPENSER && world.runs_dispenser(pos) {
            world.schedule(pos, blocks::DISPENSER, 4);
        }
    }

    fn trigger_dispenser(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        if rules().handling.simple_dispensers {
            return;
        }

        let powered = self.world(dimension).runs_dispenser(pos);
        let was = state.meta() & 8 != 0;
        if powered && !was {
            self.world_mut(dimension).schedule(pos, state.id(), 4);
        }

        if powered != was {
            self.set_quietly(dimension, pos, state.with_meta(state.meta() ^ 8));
        }
    }

    fn trigger_note(&mut self, dimension: Dimension, pos: BlockPos) {
        let powered = self.world(dimension).is_powered(pos);
        let Some(BlockEntity::Other { data, .. }) = self.world_mut(dimension).block_entity_mut(pos) else {
            return;
        };

        let was = data.int_or("powered", 0) != 0;
        data.set("powered", powered);
        if powered && !was {
            self.play_note(dimension, pos);
        }
    }

    pub fn play_note(&mut self, dimension: Dimension, pos: BlockPos) {
        let world = self.world(dimension);
        if !world.block(pos.up()).is_air() {
            return;
        }

        let note = match world.block_entity(pos) {
            Some(BlockEntity::Other { data, .. }) => data.int_or("note", 0),
            _ => 0,
        };
        let instrument = instrument(world.block(pos.down()));
        let reply = fire!(self, "note", Spot(dimension, pos), instrument, note as i32);
        if reply.as_ref().is_some_and(Tag::is_refusal) {
            return;
        }

        let (instrument, note) = match reply.as_ref().map(Tag::as_ints) {
            Some([instrument, note]) => (*instrument as u8, *note as u8),
            _ => (instrument, note as u8),
        };
        self.sound_note(dimension, pos, instrument, note);
    }

    pub fn sound_note(&mut self, dimension: Dimension, pos: BlockPos, instrument: u8, note: u8) {
        let (name, pitch) = note_sound(instrument, note);
        self.sound(dimension, pos.center(), name, 3.0, pitch);
        let packet = wire().block_action(pos, instrument, note, blocks::NOTEBLOCK);
        self.send_near(dimension, pos.center(), 64.0, None, packet);
    }
}
