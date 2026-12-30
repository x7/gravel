use super::loot::Loot;
use super::paint::{Painter, Part};
use super::pieces::{Exit, any_facing};
use super::plan::{Bounds, Spot};
use crate::data::blocks::{self, BlockState};
use crate::nbt::Compound;
use crate::random::JavaRandom;
use crate::version::rules;
use crate::world::generator::biome;
use crate::world::position::{BlockPos, ChunkPos, Face};

const SAND: BlockState = BlockState::new(blocks::SANDSTONE, 0);
const CARVED: BlockState = BlockState::new(blocks::SANDSTONE, 1);
const SMOOTH: BlockState = BlockState::new(blocks::SANDSTONE, 2);
const ORANGE: u8 = 1;
const BLUE: u8 = 11;
const COBBLE: BlockState = BlockState::new(blocks::COBBLESTONE, 0);
const MOSSY: BlockState = BlockState::new(blocks::MOSSY_COBBLESTONE, 0);
const ENGRAVED: BlockState = BlockState::new(blocks::STONE_BRICK, 3);
const WIRE: BlockState = BlockState::new(blocks::REDSTONE_WIRE, 0);
const VINES: BlockState = BlockState::new(blocks::VINE, 15);
const SPRUCE: BlockState = BlockState::new(blocks::PLANKS, 1);
const LOG: BlockState = BlockState::new(blocks::LOG, 0);
const FENCE: BlockState = BlockState::new(blocks::FENCE, 0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Pyramid,
    Jungle,
    Hut,
}

pub struct Temple {
    pub shape: Shape,
    pub bounds: Bounds,
    pub facing: Face,
}

fn trim(color: u8) -> BlockState {
    BlockState::new(rules().rooms.temple_trim, color)
}

fn stairs(id: u16, meta: u8) -> BlockState {
    BlockState::new(id, meta)
}

fn sand_steps(meta: u8) -> BlockState {
    stairs(blocks::SANDSTONE_STAIRS, meta)
}

fn steps(meta: u8) -> BlockState {
    stairs(blocks::STONE_STAIRS, meta)
}

fn treasure(painter: &mut Painter, spot: Spot, open: Spot) {
    painter.recall(open, BlockState::AIR);
    if !painter.has_passed(spot, spot) {
        painter.always_chest(spot, Loot::Temple, 2, 5);
    }
}

fn pyramid(painter: &mut Painter) {
    painter.fill([0, -4, 0], [20, 0, 20], SAND);
    for y in 1..=9 {
        painter.fill([y, y, y], [20 - y, y, 20 - y], SAND);
        painter.clear([y + 1, y, y + 1], [19 - y, y, 19 - y]);
    }

    painter.pillars_from(-5, [0, 0], [20, 20], SAND);
    front(painter);
    hall(painter);
    tower(painter, 0);
    tower(painter, 16);
    painter.clear([3, 1, 2], [17, 2, 2]);

    floor_mark(painter);
    vault(painter);
}

fn front(painter: &mut Painter) {
    painter.fill([4, 1, 1], [16, 3, 3], SAND);
    painter.fill([8, 1, 0], [12, 4, 4], SAND);
    painter.clear([9, 1, 0], [11, 3, 4]);
    painter.fill([9, 1, 1], [9, 3, 1], SMOOTH);
    painter.fill([11, 1, 1], [11, 3, 1], SMOOTH);
    painter.set([10, 3, 1], SMOOTH);
    painter.fill([8, 4, 0], [12, 6, 0], SMOOTH);
    painter.sets(&[[8, 6, 0], [12, 6, 0]], BlockState::AIR);
    painter.sets(&[[9, 5, 0], [11, 5, 0]], trim(ORANGE));
    painter.set([10, 5, 0], CARVED);
}

fn hall(painter: &mut Painter) {
    painter.fill([5, 4, 5], [15, 4, 15], SAND);
    painter.clear([9, 4, 9], [11, 4, 11]);
    for (x, z) in [(8, 8), (12, 8), (8, 12), (12, 12)] {
        painter.fill([x, 1, z], [x, 3, z], SMOOTH);
    }

    painter.fill([1, 1, 5], [2, 4, 11], SAND);
    painter.fill([18, 1, 5], [19, 4, 11], SAND);
    painter.fill([17, 1, 5], [17, 2, 11], SAND);
    painter.fill([3, 3, 5], [4, 4, 11], SAND);
    painter.fill([16, 3, 5], [17, 4, 11], SAND);
    painter.fill([4, 3, 12], [4, 3, 18], SAND);
    painter.fill([16, 3, 12], [16, 3, 16], SAND);
    for (x, z) in [4, 16].into_iter().flat_map(|x| (5..=17).step_by(2).map(move |z| (x, z))) {
        painter.set([x, 1, z], SMOOTH);
        painter.set([x, 2, z], CARVED);
    }

    for (edge, inner) in [(5, 6), (15, 14)] {
        for y in 5..=7 {
            painter.sets(&[[edge, y, 9], [edge, y, 11]], SMOOTH);
        }

        painter.fill([inner, 7, 9], [inner, 7, 11], SAND);
        painter.set([edge, 7, 10], SMOOTH);
        painter.sets(&[[edge, 5, 10], [edge, 6, 10], [inner, 6, 10]], BlockState::AIR);
    }
}

fn tower(painter: &mut Painter, left: i32) {
    let middle = left + 2;
    let inner = [left + 3, left + 1][(left > 0) as usize];
    let outer = [left, left + 4][(left > 0) as usize];
    painter.fill([left, 0, 0], [left + 4, 9, 4], SAND);
    painter.fill([left + 1, 10, 1], [left + 3, 10, 3], SAND);
    painter.set([middle, 10, 0], sand_steps(2));
    painter.set([middle, 10, 4], sand_steps(3));
    painter.set([left, 10, 2], sand_steps(0));
    painter.set([left + 4, 10, 2], sand_steps(1));

    painter.clear([left + 1, 1, 1], [left + 3, 8, 3]);
    painter.fill([left + 1, 1, 3], [left + 3, 2, 3], SAND);
    painter.clear([inner, 1, 3], [inner, 2, 3]);
    painter.clear([middle, 4, 4], [middle, 6, 4]);
    painter.set([middle, 1, 2], sand_steps([1, 0][(left > 0) as usize]));
    let corner = middle * 2 - inner;
    painter.lay([corner, 1, 2], sand_steps(rules().rooms.unturned));
    painter.set([corner, 2, 2], BlockState::new(blocks::STONE_SLAB, 1));
    painter.sets(&[[middle, 3, 4], [middle, 4, 5]], sand_steps(2));

    for (idx, row) in ["aea", "aea", "ege", "aea", "ege", "eee", "aaa"].iter().enumerate() {
        for (along, kind) in (1..).zip(row.chars()) {
            let state = match kind {
                'a' => SMOOTH,
                'e' => trim(ORANGE),
                _ => CARVED,
            };
            let y = idx as i32 + 2;
            painter.set([left + along, y, 0], state);
            painter.set([outer, y, along], state);
        }
    }
}

fn floor_mark(painter: &mut Painter) {
    let arms = [
        (10, 7),
        (10, 8),
        (7, 10),
        (8, 10),
        (12, 10),
        (13, 10),
        (10, 12),
        (10, 13),
    ];
    let corners = [(9, 9), (11, 9), (9, 11), (11, 11)];
    for (x, z) in arms.into_iter().chain(corners) {
        painter.set([x, 0, z], trim(ORANGE));
    }

    painter.set([10, 0, 10], trim(BLUE));
}

fn vault(painter: &mut Painter) {
    painter.fill([8, -14, 8], [12, -9, 12], SMOOTH);
    painter.fill([8, -10, 8], [12, -10, 12], CARVED);
    painter.fill([8, -8, 8], [12, -5, 12], SAND);
    painter.clear([9, -11, 9], [11, -1, 11]);
    painter.fill([9, -13, 9], [11, -13, 11], BlockState::new(blocks::TNT, 0));
    painter.set([10, -11, 10], BlockState::new(blocks::STONE_PRESSURE_PLATE, 0));
    for [dx, dz] in [[-1, 0], [1, 0], [0, -1], [0, 1]] {
        painter.clear([10 + dx * 2, -11, 10 + dz * 2], [10 + dx * 2, -10, 10 + dz * 2]);
        painter.set([10 + dx * 3, -11, 10 + dz * 3], SMOOTH);
        painter.set([10 + dx * 3, -10, 10 + dz * 3], CARVED);
    }

    for (dx, _, dz) in rules().ground.compass.map(Face::offset) {
        painter.recall([10 + dx * 3, -11, 10 + dz * 3], SMOOTH);
        treasure(painter, [10 + dx * 2, -11, 10 + dz * 2], [10 + dx, -11, 10 + dz]);
    }
}

fn rubble(painter: &mut Painter, from: Spot, to: Spot) {
    painter.wall(from, to, |random| match random.float() < 0.4 {
        true => COBBLE,
        false => MOSSY,
    });
}

fn jungle(painter: &mut Painter) {
    rubble(painter, [0, -4, 0], [11, 0, 14]);
    rubble(painter, [2, 1, 2], [9, 2, 2]);
    rubble(painter, [2, 1, 12], [9, 2, 12]);
    rubble(painter, [2, 1, 3], [2, 2, 11]);
    rubble(painter, [9, 1, 3], [9, 2, 11]);
    rubble(painter, [1, 3, 1], [10, 6, 1]);
    rubble(painter, [1, 3, 13], [10, 6, 13]);
    rubble(painter, [1, 3, 2], [1, 6, 12]);
    rubble(painter, [10, 3, 2], [10, 6, 12]);
    rubble(painter, [2, 3, 2], [9, 3, 12]);
    rubble(painter, [2, 6, 2], [9, 6, 12]);
    rubble(painter, [3, 7, 3], [8, 7, 11]);
    rubble(painter, [4, 8, 4], [7, 8, 10]);
    hollow(painter);
    trimmings(painter);
    stairways(painter);
    cellar(painter);
    cellar_walls(painter);
    arrow_traps(painter);
    lever_puzzle(painter);
}

fn hollow(painter: &mut Painter) {
    let rooms = [
        ([3, 1, 3], [8, 2, 11]),
        ([4, 3, 6], [7, 3, 9]),
        ([2, 4, 2], [9, 5, 12]),
        ([4, 6, 5], [7, 6, 9]),
        ([5, 7, 6], [6, 7, 8]),
        ([5, 1, 2], [6, 2, 2]),
        ([5, 2, 12], [6, 2, 12]),
        ([5, 5, 1], [6, 5, 1]),
        ([5, 5, 13], [6, 5, 13]),
    ];
    rooms.into_iter().for_each(|(from, to)| painter.clear(from, to));
    painter.sets(&[[1, 5, 5], [10, 5, 5], [1, 5, 9], [10, 5, 9]], BlockState::AIR);
}

fn trimmings(painter: &mut Painter) {
    for (z, x) in [0, 14].into_iter().flat_map(|z| [2, 4, 7, 9].map(|x| (z, x))) {
        rubble(painter, [x, 4, z], [x, 5, z]);
    }

    rubble(painter, [5, 6, 0], [6, 6, 0]);
    for x in [0, 11] {
        for z in (2..=12).step_by(2) {
            rubble(painter, [x, 4, z], [x, 5, z]);
        }

        rubble(painter, [x, 6, 5], [x, 6, 5]);
        rubble(painter, [x, 6, 9], [x, 6, 9]);
    }

    for (z, x) in [2, 12].into_iter().flat_map(|z| [2, 9].map(|x| (z, x))) {
        rubble(painter, [x, 7, z], [x, 9, z]);
    }

    for (z, x) in [4, 10].into_iter().flat_map(|z| [4, 7].map(|x| (z, x))) {
        rubble(painter, [x, 9, z], [x, 9, z]);
    }

    rubble(painter, [5, 9, 7], [6, 9, 7]);
}

fn stairways(painter: &mut Painter) {
    painter.fill([5, 9, 6], [6, 9, 6], steps(2));
    painter.fill([5, 9, 8], [6, 9, 8], steps(3));
    painter.fill([4, 0, 0], [7, 0, 0], steps(2));
    for x in [4, 7] {
        painter.sets(&[[x, 1, 8], [x, 2, 9], [x, 3, 10]], steps(2));
    }

    rubble(painter, [4, 1, 9], [4, 1, 9]);
    rubble(painter, [7, 1, 9], [7, 1, 9]);
    rubble(painter, [4, 1, 10], [7, 2, 10]);
    rubble(painter, [5, 4, 5], [6, 4, 5]);
    painter.set([4, 4, 5], steps(0));
    painter.set([7, 4, 5], steps(1));
    for step in 0..4 {
        painter.fill([5, -step, 6 + step], [6, -step, 6 + step], steps(3));
        painter.clear([5, -step, 7 + step], [6, -step, 9 + step]);
    }
}

fn cellar(painter: &mut Painter) {
    painter.clear([1, -3, 12], [10, -1, 13]);
    painter.clear([1, -3, 1], [3, -1, 13]);
    painter.clear([1, -3, 1], [9, -1, 5]);
}

fn cellar_walls(painter: &mut Painter) {
    for z in (1..=13).step_by(2) {
        rubble(painter, [1, -3, z], [1, -2, z]);
    }

    for z in (2..=12).step_by(2) {
        rubble(painter, [1, -1, z], [3, -1, z]);
    }

    rubble(painter, [2, -2, 1], [5, -2, 1]);
    rubble(painter, [7, -2, 1], [9, -2, 1]);
    rubble(painter, [6, -3, 1], [6, -3, 1]);
    rubble(painter, [6, -1, 1], [6, -1, 1]);
}

fn tripwire(painter: &mut Painter, from: Spot, to: Spot, metas: [u8; 2]) {
    painter.fill(from, to, BlockState::new(blocks::TRIPWIRE, 4));
    painter.set(from, BlockState::new(blocks::TRIPWIRE_HOOK, metas[0] | 4));
    painter.set(to, BlockState::new(blocks::TRIPWIRE_HOOK, metas[1] | 4));
}

fn arrow_traps(painter: &mut Painter) {
    tripwire(painter, [1, -3, 8], [4, -3, 8], [3, 1]);
    painter.fill([5, -3, 1], [5, -3, 7], WIRE);
    painter.set([4, -3, 1], WIRE);
    painter.set([3, -3, 1], MOSSY);
    painter.dispenser([3, -2, 1], 3);
    painter.set([3, -2, 2], VINES);

    tripwire(painter, [7, -3, 1], [7, -3, 5], [0, 2]);
    painter.fill([8, -3, 6], [9, -3, 6], WIRE);
    painter.sets(&[[9, -3, 5], [9, -2, 4]], WIRE);
    painter.set([9, -3, 4], MOSSY);
    painter.dispenser([9, -2, 3], 4);
    painter.sets(&[[8, -1, 3], [8, -2, 3]], VINES);
    treasure(painter, [8, -3, 3], [8, -3, 4]);
    let patches = [
        [9, -3, 2],
        [8, -3, 1],
        [4, -3, 5],
        [5, -2, 5],
        [5, -1, 5],
        [6, -3, 5],
        [7, -2, 5],
        [7, -1, 5],
        [8, -3, 5],
    ];
    painter.sets(&patches, MOSSY);
    rubble(painter, [9, -1, 1], [9, -1, 5]);
}

fn lever_puzzle(painter: &mut Painter) {
    painter.clear([8, -3, 8], [10, -1, 10]);
    painter.fill([8, -2, 11], [10, -2, 11], ENGRAVED);
    painter.fill([8, -2, 12], [10, -2, 12], BlockState::new(blocks::LEVER, 3));
    rubble(painter, [8, -3, 8], [8, -3, 10]);
    rubble(painter, [10, -3, 8], [10, -3, 10]);
    painter.set([10, -2, 9], MOSSY);
    painter.sets(&[[8, -2, 9], [8, -2, 10], [10, -1, 9]], WIRE);
    let piston = |facing: u8| BlockState::new(blocks::STICKY_PISTON, facing);
    painter.lay([9, -2, 8], piston(1));
    painter.sets(&[[10, -2, 8], [10, -1, 8]], piston(4));
    painter.set([10, -2, 10], BlockState::new(blocks::UNPOWERED_REPEATER, 0));
    treasure(painter, [9, -3, 10], [9, -3, 9]);
}

fn hut(painter: &mut Painter) {
    painter.fill([1, 1, 1], [5, 1, 7], SPRUCE);
    painter.fill([1, 4, 2], [5, 4, 7], SPRUCE);
    painter.fill([2, 1, 0], [4, 1, 0], SPRUCE);
    painter.fill([2, 2, 2], [3, 3, 2], SPRUCE);
    painter.fill([1, 2, 3], [1, 3, 6], SPRUCE);
    painter.fill([5, 2, 3], [5, 3, 6], SPRUCE);
    painter.fill([2, 2, 7], [4, 3, 7], SPRUCE);
    for (x, z) in [(1, 2), (5, 2), (1, 7), (5, 7)] {
        painter.fill([x, 0, z], [x, 3, z], LOG);
    }

    painter.sets(&[[2, 3, 2], [3, 3, 7], [1, 2, 1], [5, 2, 1]], FENCE);
    painter.sets(&[[1, 3, 4], [5, 3, 4], [5, 3, 5]], BlockState::AIR);
    painter.set([1, 3, 5], BlockState::new(blocks::FLOWER_POT, rules().rooms.hut_pot));
    painter.set([3, 2, 6], BlockState::new(blocks::CRAFTING_TABLE, 0));
    painter.set([4, 2, 6], BlockState::new(blocks::CAULDRON, 0));
    painter.fill([0, 4, 1], [6, 4, 1], stairs(blocks::SPRUCE_STAIRS, 2));
    painter.fill([0, 4, 2], [0, 4, 7], stairs(blocks::SPRUCE_STAIRS, 0));
    painter.fill([6, 4, 2], [6, 4, 7], stairs(blocks::SPRUCE_STAIRS, 1));
    painter.fill([0, 4, 8], [6, 4, 8], stairs(blocks::SPRUCE_STAIRS, 3));
    for (x, z) in [(1, 2), (5, 2), (1, 7), (5, 7)] {
        painter.pillar([x, -1, z], LOG);
    }

    painter.being([2, 2, 5], "Witch", Compound::new());
}

pub fn suits(biome: u8) -> bool {
    use biome::*;

    matches!(biome, DESERT | DESERT_HILLS | JUNGLE | JUNGLE_HILLS | SWAMP)
}

pub fn place(seed: i64, pos: ChunkPos, biome: u8) -> Temple {
    let mut random = JavaRandom::for_chunk(seed, pos.x, pos.z);
    random.int();
    let facing = any_facing(&mut random);
    let (shape, size) = match biome {
        biome::DESERT | biome::DESERT_HILLS => (Shape::Pyramid, [21, 15, 21]),
        biome::JUNGLE | biome::JUNGLE_HILLS => (Shape::Jungle, [12, 10, 15]),
        _ => (Shape::Hut, [7, 7, 9]),
    };
    let corner = Exit {
        pos: BlockPos::new(pos.x * 16, 64, pos.z * 16),
        facing,
    };
    let mut bounds = corner.room([0, 0, 0], size);
    let (dx, dz) = (corner.pos.x - bounds.low.x, corner.pos.z - bounds.low.z);
    bounds.low = bounds.low.offset(dx, 0, dz);
    bounds.high = bounds.high.offset(dx, 0, dz);

    Temple { shape, bounds, facing }
}

pub fn part(temple: Temple) -> Part {
    let draw = match temple.shape {
        Shape::Pyramid => pyramid,
        Shape::Jungle => jungle,
        Shape::Hut => hut,
    };

    Part::new(temple.bounds, temple.facing, false, draw)
}
