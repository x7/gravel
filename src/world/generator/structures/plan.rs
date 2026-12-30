use std::collections::HashMap;

use crate::data::blocks::{self, BlockState};
use crate::game::block_entity::{BlockEntity, ContainerKind};
use crate::item::Slot;
use crate::nbt::Compound;
use crate::world::chunk::Chunk;
use crate::world::position::{BlockPos, ChunkPos, Face};

pub type Spot = [i32; 3];

enum Step {
    Stocked(BlockPos, ContainerKind, Vec<Slot>),
    Spawner(BlockPos, &'static str),
    Being(Compound),
}

#[derive(Default)]
pub struct Plan {
    steps: HashMap<ChunkPos, Vec<Step>>,
}

#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub low: BlockPos,
    pub high: BlockPos,
}

impl Bounds {
    pub fn between(first: BlockPos, second: BlockPos) -> Self {
        Bounds {
            low: BlockPos::new(first.x.min(second.x), first.y.min(second.y), first.z.min(second.z)),
            high: BlockPos::new(first.x.max(second.x), first.y.max(second.y), first.z.max(second.z)),
        }
    }

    pub fn contains(&self, pos: BlockPos) -> bool {
        self.overlaps(&Bounds { low: pos, high: pos })
    }

    #[cfg(test)]
    pub fn cells(&self) -> impl Iterator<Item = BlockPos> + use<> {
        let (low, high) = (self.low, self.high);
        let level =
            move |y: i32| (low.x..=high.x).flat_map(move |x| (low.z..=high.z).map(move |z| BlockPos::new(x, y, z)));

        (low.y..=high.y).flat_map(level)
    }

    #[cfg(test)]
    pub fn local(&self, facing: Face, pos: BlockPos) -> Spot {
        let (low, high) = (self.low, self.high);
        let y = pos.y - low.y;
        match facing {
            Face::North => [pos.x - low.x, y, high.z - pos.z],
            Face::West => [pos.z - low.z, y, high.x - pos.x],
            Face::East => [pos.z - low.z, y, pos.x - low.x],
            _ => [pos.x - low.x, y, pos.z - low.z],
        }
    }

    pub fn overlaps(&self, other: &Bounds) -> bool {
        let axis = |low: i32, high: i32, other_low: i32, other_high: i32| low <= other_high && high >= other_low;

        axis(self.low.x, self.high.x, other.low.x, other.high.x)
            && axis(self.low.y, self.high.y, other.low.y, other.high.y)
            && axis(self.low.z, self.high.z, other.low.z, other.high.z)
    }
}

impl Plan {
    fn add(&mut self, pos: BlockPos, step: Step) {
        self.steps.entry(pos.chunk()).or_default().push(step);
    }

    pub fn being(&mut self, pos: BlockPos, being: Compound) {
        self.add(pos, Step::Being(being));
    }

    pub fn spawner(&mut self, pos: BlockPos, mob: &'static str) {
        self.add(pos, Step::Spawner(pos, mob));
    }

    pub fn container(&mut self, pos: BlockPos, kind: ContainerKind, slots: Vec<Slot>) {
        self.add(pos, Step::Stocked(pos, kind, slots));
    }

    pub fn draw(&self, chunk: &mut Chunk) {
        for step in self.steps.get(&chunk.pos).into_iter().flatten() {
            step.draw(chunk);
        }
    }
}

pub fn put(chunk: &mut Chunk, pos: BlockPos, state: BlockState) {
    if !(1..255).contains(&pos.y) {
        return;
    }

    chunk.block_entities.remove(&pos);
    chunk.set_block(pos.x as usize & 15, pos.y, pos.z as usize & 15, state);
    if let Some(entity) = BlockEntity::for_block(state.id(), None) {
        chunk.block_entities.insert(pos, entity);
    }
}

impl Step {
    fn draw(&self, chunk: &mut Chunk) {
        match self {
            Step::Stocked(pos, kind, slots) => {
                let mut entity = BlockEntity::container(*kind, None);
                entity.slots_mut().unwrap().clone_from_slice(slots);
                chunk.block_entities.insert(*pos, entity);
            }
            Step::Spawner(pos, mob) => {
                put(chunk, *pos, BlockState::new(blocks::MOB_SPAWNER, 0));
                let data = Compound::new().with("EntityId", *mob).with("Delay", 20i16);
                let entity = BlockEntity::Other {
                    id: "MobSpawner".into(),
                    data,
                };
                chunk.block_entities.insert(*pos, entity);
            }
            Step::Being(being) => chunk.saved_entities.push(being.clone()),
        }
    }
}

const EAST_FIRST: [Face; 4] = [Face::East, Face::West, Face::South, Face::North];
const DOORS: [Face; 4] = [Face::East, Face::South, Face::West, Face::North];
const LEVEL: [Face; 4] = [Face::South, Face::West, Face::North, Face::East];
const INDEXED: [Face; 4] = [Face::North, Face::South, Face::West, Face::East];
const FLAPS: [Face; 4] = [Face::South, Face::North, Face::East, Face::West];

fn faces_of(state: BlockState) -> Option<(&'static [Face; 4], u8, u8)> {
    let upper_door = state.is_door() && state.meta() & 8 != 0;
    let ret = match state.id() {
        _ if upper_door => return None,
        _ if state.is_stairs() => (&EAST_FIRST, 0, 3),
        _ if state.is_door() => (&DOORS, 0, 3),
        blocks::TRAPDOOR => (&FLAPS, 0, 3),
        blocks::TORCH | blocks::REDSTONE_TORCH | blocks::STONE_BUTTON | blocks::LEVER => {
            let wall = (1..=4).contains(&(state.meta() & 7));
            return wall.then_some((&EAST_FIRST, 1, 7));
        }
        blocks::CHEST
        | blocks::TRAPPED_CHEST
        | blocks::FURNACE
        | blocks::LADDER
        | blocks::DISPENSER
        | blocks::STICKY_PISTON
        | blocks::PISTON_HEAD
        | blocks::WALL_SIGN => (&INDEXED, 2, 7),
        blocks::BED
        | blocks::PUMPKIN
        | blocks::END_PORTAL_FRAME
        | blocks::TRIPWIRE_HOOK
        | blocks::ANVIL
        | blocks::UNPOWERED_REPEATER
        | blocks::FENCE_GATE
        | blocks::COCOA => (&LEVEL, 0, 3),
        _ => return None,
    };

    Some(ret)
}

fn aimed_face(face: Face, facing: Face) -> Face {
    let side = [Face::South, Face::East][matches!(facing, Face::North | Face::South) as usize];
    match face {
        Face::South => facing,
        Face::North => facing.opposite(),
        Face::East => side,
        Face::West => side.opposite(),
        _ => face,
    }
}

pub fn aimed(state: BlockState, facing: Face) -> BlockState {
    let sideways = matches!(facing, Face::East | Face::West);
    if sideways && matches!(state.id(), blocks::LOG | blocks::LOG2) && matches!(state.meta() & 12, 4 | 8) {
        return state.with_meta(state.meta() ^ 12);
    }

    if sideways && state.is_rail() && state.meta() < 2 {
        return state.with_meta(state.meta() ^ 1);
    }

    if state.id() == blocks::VINE {
        let sides = LEVEL.iter().enumerate().filter(|(idx, _)| state.meta() >> idx & 1 != 0);
        let sides = sides.map(|(_, face)| 1 << aimed_face(*face, facing).horizontal_index());
        return state.with_meta(sides.sum());
    }

    let Some((faces, first, mask)) = faces_of(state) else {
        return state;
    };

    let index = ((state.meta() & mask) - first.min(state.meta() & mask)) as usize & 3;
    let face = aimed_face(faces[index], facing);
    let next = faces.iter().position(|known| *known == face).unwrap() as u8 + first;

    state.with_meta(state.meta() & !mask | next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_follow_their_room() {
        let stairs = |facing: Face| aimed(BlockState::new(blocks::OAK_STAIRS, 2), facing).meta();
        assert_eq!([Face::South, Face::North, Face::East, Face::West].map(stairs), [2, 3, 0, 1]);

        let torch = BlockState::new(blocks::TORCH, 5);
        assert_eq!(aimed(torch, Face::East), torch);
        assert_eq!(aimed(BlockState::new(blocks::LOG, 4), Face::West).meta(), 8);
    }
}
