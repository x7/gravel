use super::loot::Loot;
use super::paint::{Painter, Part, away_from_walls, is_full};
use super::plan::{Bounds, Spot};
use super::town::{Building, Kind};
use crate::data::blocks::{self, BlockState};
use crate::nbt::Compound;
use crate::version::rules;
use crate::world::generator::trees::Ground;
use crate::world::position::Face;
use crate::world::shapes::door_halves;

const AIR: BlockState = BlockState::AIR;
const COBBLE: BlockState = BlockState::new(blocks::COBBLESTONE, 0);
const PLANKS: BlockState = BlockState::new(blocks::PLANKS, 0);
const LOG: BlockState = BlockState::new(blocks::LOG, 0);
const FENCE: BlockState = BlockState::new(blocks::FENCE, 0);
const PANE: BlockState = BlockState::new(blocks::GLASS_PANE, 0);
const PLATE: BlockState = BlockState::new(blocks::WOODEN_PRESSURE_PLATE, 0);
const DIRT: BlockState = BlockState::new(blocks::DIRT, 0);
const WATER: BlockState = BlockState::new(blocks::FLOWING_WATER, 0);
const LAVA: BlockState = BlockState::new(blocks::FLOWING_LAVA, 0);
const DOUBLE_SLAB: BlockState = BlockState::new(blocks::DOUBLE_STONE_SLAB, 0);

const PRIEST: i32 = 2;
const LIBRARIAN: i32 = 1;
const SMITH: i32 = 3;
const BUTCHER: i32 = 4;

fn stairs(meta: u8) -> BlockState {
    BlockState::new(blocks::OAK_STAIRS, meta)
}

fn steps(meta: u8) -> BlockState {
    BlockState::new(blocks::STONE_STAIRS, meta)
}

fn door(painter: &mut Painter, [x, y, z]: Spot) {
    let pos = painter.at([x, y, z]);
    if !painter.reaches(pos) {
        return;
    }

    let (meta, facing) = match painter.facing {
        Face::East => (0, Face::East),
        Face::West => (2, Face::West),
        _ => (1, Face::South),
    };
    let right = facing.clockwise();
    let solid = |side: Face| {
        let beside = pos.side(side);
        [beside, beside.up()].into_iter().filter(|pos| is_full(painter.canvas.block(*pos))).count()
    };
    let hinge = solid(right) > solid(right.opposite());
    painter.door([x, y, z], blocks::WOODEN_DOOR, door_halves(meta, hinge));
}

fn doorstep(painter: &mut Painter, x: i32) {
    if painter.block([x, 0, -1]).is_air() && !painter.block([x, -1, -1]).is_air() {
        painter.set([x, 0, -1], steps(3));
    }
}

fn entrance(painter: &mut Painter, x: i32) {
    painter.clear([x, 1, 0], [x, 2, 0]);
    door(painter, [x, 1, 0]);
    doorstep(painter, x);
}

fn ground(painter: &mut Painter, [width, depth]: [i32; 2], height: i32, state: BlockState) {
    for idx in 0..width * depth {
        let (x, z) = (idx % width, idx / width);
        painter.clear_above([x, height, z]);
        painter.pillar([x, -1, z], state);
    }
}

fn columns(painter: &mut Painter, spots: &[[i32; 2]], low: i32, high: i32, state: BlockState) {
    for [x, z] in spots {
        painter.fill([*x, low, *z], [*x, high, *z], state);
    }
}

fn villager(painter: &mut Painter, spot: Spot, job: Option<i32>) {
    let job = job.unwrap_or_else(|| {
        let pos = painter.at(spot);
        (pos.x ^ pos.z).rem_euclid(5)
    });
    painter.being(spot, "Villager", Compound::new().with("Profession", job));
}

fn well(painter: &mut Painter) {
    painter.fill([1, 0, 1], [4, 12, 4], COBBLE);
    painter.fill([2, 1, 2], [3, 11, 3], WATER);
    painter.clear([2, 12, 2], [3, 12, 3]);
    columns(painter, &[[1, 1], [4, 1], [1, 4], [4, 4]], 13, 14, FENCE);
    painter.fill([1, 15, 1], [4, 15, 4], COBBLE);
    for idx in 0..36 {
        let (x, z) = (idx % 6, idx / 6);
        if x == 0 || x == 5 || z == 0 || z == 5 {
            painter.set([x, 11, z], BlockState::new(blocks::GRAVEL, 0));
            painter.clear_above([x, 12, z]);
        }
    }
}

fn road(painter: &mut Painter) {
    let (low, high) = (painter.room.low, painter.room.high);
    for (x, z) in (low.x..=high.x).flat_map(|x| (low.z..=high.z).map(move |z| (x, z))) {
        painter.pave(x, z);
    }
}

fn cottage(painter: &mut Painter, terrace: bool) {
    painter.fill([0, 0, 0], [4, 0, 4], COBBLE);
    painter.fill([0, 4, 0], [4, 4, 4], LOG);
    painter.fill([1, 4, 1], [3, 4, 3], PLANKS);
    columns(painter, &[[0, 0], [4, 0], [0, 4], [4, 4]], 1, 3, COBBLE);
    painter.fill([0, 1, 1], [0, 3, 3], PLANKS);
    painter.fill([4, 1, 1], [4, 3, 3], PLANKS);
    painter.fill([1, 1, 4], [3, 3, 4], PLANKS);
    painter.sets(&[[0, 2, 2], [2, 2, 4], [4, 2, 2]], PANE);
    columns(painter, &[[1, 0], [3, 0]], 1, 3, PLANKS);
    painter.set([2, 3, 0], PLANKS);
    doorstep(painter, 2);
    painter.clear([1, 1, 1], [3, 3, 3]);
    if terrace {
        for step in 0..=4 {
            painter.sets(&[[0, 5, step], [4, 5, step], [step, 5, 0], [step, 5, 4]], FENCE);
        }

        painter.fill([3, 1, 3], [3, 4, 3], BlockState::new(blocks::LADDER, 2));
    }

    painter.torch([2, 3, 1], painter.facing);
    ground(painter, [5, 5], 6, COBBLE);
    villager(painter, [1, 1, 2], None);
}

fn church(painter: &mut Painter) {
    painter.clear([1, 1, 1], [3, 3, 7]);
    painter.clear([1, 5, 1], [3, 9, 3]);
    painter.fill([1, 0, 0], [3, 0, 8], COBBLE);
    painter.fill([1, 1, 0], [3, 10, 0], COBBLE);
    painter.fill([0, 1, 1], [0, 10, 3], COBBLE);
    painter.fill([4, 1, 1], [4, 10, 3], COBBLE);
    painter.fill([0, 0, 4], [0, 4, 7], COBBLE);
    painter.fill([4, 0, 4], [4, 4, 7], COBBLE);
    painter.fill([1, 1, 8], [3, 4, 8], COBBLE);
    painter.fill([1, 5, 4], [3, 10, 4], COBBLE);
    painter.fill([1, 5, 5], [3, 5, 7], COBBLE);
    painter.fill([0, 9, 0], [4, 9, 4], COBBLE);
    painter.fill([0, 4, 0], [4, 4, 4], COBBLE);
    painter.sets(&[[0, 11, 2], [4, 11, 2], [2, 11, 0], [2, 11, 4]], COBBLE);
    painter.sets(&[[1, 1, 6], [1, 1, 7], [2, 1, 7], [3, 1, 6], [3, 1, 7]], COBBLE);
    painter.sets(&[[1, 1, 5], [2, 1, 6], [3, 1, 5]], steps(2));
    painter.set([1, 2, 7], steps(1));
    painter.set([3, 2, 7], steps(0));
    columns(painter, &[[0, 2], [4, 2]], 2, 3, PANE);
    columns(painter, &[[0, 2], [4, 2], [2, 0], [2, 4]], 6, 7, PANE);
    painter.sets(&[[0, 3, 6], [4, 3, 6], [2, 3, 8]], PANE);
    let side = painter.facing.clockwise();
    painter.torch([2, 4, 7], painter.facing.opposite());
    painter.torch([1, 4, 6], side);
    painter.torch([3, 4, 6], side.opposite());
    painter.torch([2, 4, 5], painter.facing);
    painter.fill([3, 1, 3], [3, 9, 3], BlockState::new(blocks::LADDER, 4));
    entrance(painter, 2);
    ground(painter, [5, 9], 12, COBBLE);
    villager(painter, [2, 1, 2], Some(PRIEST));
}

fn library(painter: &mut Painter) {
    painter.clear([1, 1, 1], [7, 5, 4]);
    painter.fill([0, 0, 0], [8, 0, 5], COBBLE);
    painter.fill([0, 5, 0], [8, 5, 5], COBBLE);
    painter.fill([0, 6, 1], [8, 6, 4], COBBLE);
    painter.fill([0, 7, 2], [8, 7, 3], COBBLE);
    for z in -1..=2 {
        painter.fill([0, 6 + z, z], [8, 6 + z, z], stairs(2));
        painter.fill([0, 6 + z, 5 - z], [8, 6 + z, 5 - z], stairs(3));
    }

    painter.fill([0, 1, 0], [0, 1, 5], COBBLE);
    painter.fill([1, 1, 5], [8, 1, 5], COBBLE);
    painter.fill([8, 1, 0], [8, 1, 4], COBBLE);
    painter.fill([2, 1, 0], [7, 1, 0], COBBLE);
    columns(painter, &[[0, 0], [0, 5], [8, 5], [8, 0]], 2, 4, COBBLE);
    painter.fill([0, 2, 1], [0, 4, 4], PLANKS);
    painter.fill([1, 2, 5], [7, 4, 5], PLANKS);
    painter.fill([8, 2, 1], [8, 4, 4], PLANKS);
    painter.fill([1, 2, 0], [7, 4, 0], PLANKS);
    painter.fill([4, 2, 0], [6, 3, 0], PANE);
    painter.fill([0, 2, 2], [0, 3, 3], PANE);
    painter.fill([8, 2, 2], [8, 3, 3], PANE);
    painter.sets(&[[2, 2, 5], [3, 2, 5], [5, 2, 5], [6, 2, 5]], PANE);
    painter.fill([1, 4, 1], [7, 4, 1], PLANKS);
    painter.fill([1, 4, 4], [7, 4, 4], PLANKS);
    painter.fill([1, 3, 4], [7, 3, 4], BlockState::new(blocks::BOOKSHELF, 0));
    painter.set([7, 1, 4], PLANKS);
    painter.set([7, 1, 3], stairs(0));
    painter.fill([3, 1, 4], [6, 1, 4], stairs(2));
    for x in [4, 6] {
        painter.set([x, 1, 3], FENCE);
        painter.set([x, 2, 3], PLATE);
    }

    painter.set([7, 1, 1], BlockState::new(blocks::CRAFTING_TABLE, 0));
    entrance(painter, 1);
    ground(painter, [9, 6], 9, COBBLE);
    villager(painter, [2, 1, 2], Some(LIBRARIAN));
}

fn hut(painter: &mut Painter, tall: bool, table: i32) {
    painter.clear([1, 1, 1], [3, 5, 4]);
    painter.fill([0, 0, 0], [3, 0, 4], COBBLE);
    painter.fill([1, 0, 1], [2, 0, 3], DIRT);
    let roof = [5, 4][tall as usize];
    painter.fill([1, roof, 1], [2, roof, 3], LOG);
    painter.fill([1, 4, 0], [2, 4, 0], LOG);
    painter.fill([1, 4, 4], [2, 4, 4], LOG);
    painter.fill([0, 4, 1], [0, 4, 3], LOG);
    painter.fill([3, 4, 1], [3, 4, 3], LOG);
    columns(painter, &[[0, 0], [3, 0], [0, 4], [3, 4]], 1, 3, LOG);
    painter.fill([0, 1, 1], [0, 3, 3], PLANKS);
    painter.fill([3, 1, 1], [3, 3, 3], PLANKS);
    painter.fill([1, 1, 0], [2, 3, 0], PLANKS);
    painter.fill([1, 1, 4], [2, 3, 4], PLANKS);
    painter.sets(&[[0, 2, 2], [3, 2, 2]], PANE);
    if table > 0 {
        painter.set([table, 1, 3], FENCE);
        painter.set([table, 2, 3], PLATE);
    }

    entrance(painter, 1);
    ground(painter, [4, 5], 6, COBBLE);
    villager(painter, [1, 1, 2], None);
}

fn butcher(painter: &mut Painter) {
    painter.clear([1, 1, 1], [7, 4, 4]);
    painter.clear([2, 1, 6], [8, 4, 10]);
    painter.fill([2, 0, 6], [8, 0, 10], DIRT);
    painter.set([6, 0, 6], COBBLE);
    painter.fill([2, 1, 6], [2, 1, 10], FENCE);
    painter.fill([8, 1, 6], [8, 1, 10], FENCE);
    painter.fill([3, 1, 10], [7, 1, 10], FENCE);
    painter.fill([1, 0, 1], [7, 0, 4], PLANKS);
    painter.fill([0, 0, 0], [0, 3, 5], COBBLE);
    painter.fill([8, 0, 0], [8, 3, 5], COBBLE);
    painter.fill([1, 0, 0], [7, 1, 0], COBBLE);
    painter.fill([1, 0, 5], [7, 1, 5], COBBLE);
    painter.fill([1, 2, 0], [7, 3, 0], PLANKS);
    painter.fill([1, 2, 5], [7, 3, 5], PLANKS);
    gable(painter, |_| 8);
    painter.sets(&[[0, 2, 1], [0, 2, 4], [8, 2, 1], [8, 2, 4]], LOG);
    painter.fill([0, 2, 2], [0, 2, 3], PANE);
    painter.fill([8, 2, 2], [8, 2, 3], PANE);
    painter.sets(&[[2, 2, 5], [3, 2, 5], [5, 2, 0], [6, 2, 5]], PANE);
    painter.set([2, 1, 3], FENCE);
    painter.set([2, 2, 3], PLATE);
    painter.set([1, 1, 4], PLANKS);
    painter.set([2, 1, 4], stairs(2));
    painter.set([1, 1, 3], stairs(1));
    painter.fill([5, 0, 1], [7, 0, 3], DOUBLE_SLAB);
    painter.sets(&[[6, 1, 1], [6, 1, 2]], DOUBLE_SLAB);
    painter.torch([2, 3, 1], painter.facing);
    entrance(painter, 2);
    painter.clear([6, 1, 5], [6, 2, 5]);
    painter.torch([6, 3, 4], painter.facing.opposite());
    door(painter, [6, 1, 5]);
    ground(painter, [9, 5], 7, COBBLE);
    villager(painter, [4, 1, 2], Some(BUTCHER));
    villager(painter, [5, 1, 2], None);
}

fn gable(painter: &mut Painter, back: impl Fn(i32) -> i32) {
    let low = 4;
    painter.fill([0, low, 1], [8, low, 1], PLANKS);
    painter.fill([0, low, 4], [8, low, 4], PLANKS);
    painter.fill([0, low + 1, 2], [8, low + 1, 3], PLANKS);
    for x in [0, 8] {
        painter.fill([x, low, 2], [x, low, 3], PLANKS);
    }

    for z in -1..=2 {
        painter.fill([0, low + z, z], [8, low + z, z], stairs(2));
        painter.fill([0, low + z, 5 - z], [back(z), low + z, 5 - z], stairs(3));
    }
}

fn longhouse(painter: &mut Painter) {
    painter.clear([1, 1, 1], [7, 4, 4]);
    painter.clear([2, 1, 6], [8, 4, 10]);
    painter.fill([2, 0, 5], [8, 0, 10], PLANKS);
    painter.fill([1, 0, 1], [7, 0, 4], PLANKS);
    painter.fill([0, 0, 0], [0, 3, 5], COBBLE);
    painter.fill([8, 0, 0], [8, 3, 10], COBBLE);
    painter.fill([1, 0, 0], [7, 2, 0], COBBLE);
    painter.fill([1, 0, 5], [2, 1, 5], COBBLE);
    painter.fill([2, 0, 6], [2, 3, 10], COBBLE);
    painter.fill([3, 0, 10], [7, 3, 10], COBBLE);
    painter.fill([1, 2, 0], [7, 3, 0], PLANKS);
    painter.fill([1, 2, 5], [2, 3, 5], PLANKS);
    gable(painter, |z| z + 1);
    painter.fill([7, 6, 3], [8, 6, 3], stairs(3));
    painter.set([8, 5, 4], stairs(3));
    painter.clear([4, 4, 4], [6, 4, 4]);
    painter.fill([3, 4, 5], [3, 4, 10], PLANKS);
    painter.fill([7, 4, 2], [7, 4, 10], PLANKS);
    painter.fill([4, 5, 4], [4, 5, 10], PLANKS);
    painter.fill([6, 5, 4], [6, 5, 10], PLANKS);
    painter.fill([5, 6, 3], [5, 6, 10], PLANKS);
    for x in (1..=4).rev() {
        painter.set([x, 2 + x, 7 - x], PLANKS);
        painter.fill([x, 2 + x, 8 - x], [x, 2 + x, 10], stairs(0));
    }

    painter.sets(&[[6, 6, 3], [7, 5, 4]], PLANKS);
    painter.set([6, 6, 4], stairs(1));
    for x in 6..=8 {
        painter.fill([x, 12 - x, 5], [x, 12 - x, 10], stairs(1));
    }

    painter.sets(&[[0, 2, 1], [0, 2, 4]], LOG);
    painter.fill([0, 2, 2], [0, 2, 3], PANE);
    painter.sets(&[[4, 2, 0], [6, 2, 0]], LOG);
    painter.set([5, 2, 0], PANE);
    painter.sets(&[[8, 2, 1], [8, 2, 4], [8, 2, 6], [8, 2, 9]], LOG);
    painter.sets(&[[8, 2, 2], [8, 2, 3], [8, 2, 7], [8, 2, 8]], PANE);
    painter.set([8, 2, 5], PLANKS);
    painter.sets(&[[2, 2, 6], [2, 2, 9]], LOG);
    painter.sets(&[[2, 2, 7], [2, 2, 8]], PANE);
    painter.sets(&[[4, 4, 10], [6, 4, 10]], LOG);
    painter.set([5, 4, 10], PANE);
    painter.set([5, 5, 10], PLANKS);
    painter.torch([2, 3, 1], painter.facing);
    entrance(painter, 2);
    ground(painter, [9, 5], 7, COBBLE);
    for idx in 0..42 {
        let (x, z) = (2 + idx % 7, 5 + idx / 7);
        painter.clear_above([x, 7, z]);
        painter.pillar([x, -1, z], COBBLE);
    }

    villager(painter, [4, 1, 2], None);
    villager(painter, [5, 1, 2], None);
}

fn smithy(painter: &mut Painter) {
    painter.clear([0, 1, 0], [9, 4, 6]);
    painter.fill([0, 0, 0], [9, 0, 6], COBBLE);
    painter.fill([0, 4, 0], [9, 4, 6], COBBLE);
    painter.fill([0, 5, 0], [9, 5, 6], BlockState::new(blocks::STONE_SLAB, 0));
    painter.clear([1, 5, 1], [8, 5, 5]);
    painter.fill([1, 1, 0], [2, 3, 0], PLANKS);
    columns(painter, &[[0, 0], [3, 0], [0, 6]], 1, 4, LOG);
    painter.fill([3, 1, 1], [3, 1, 1], AIR);
    painter.set([3, 3, 1], PLANKS);
    painter.fill([3, 1, 2], [3, 3, 2], PLANKS);
    painter.fill([4, 1, 3], [5, 3, 3], PLANKS);
    painter.fill([0, 1, 1], [0, 3, 5], PLANKS);
    painter.fill([1, 1, 6], [5, 3, 6], PLANKS);
    columns(painter, &[[5, 0], [9, 0]], 1, 3, FENCE);
    painter.fill([6, 1, 4], [9, 4, 6], COBBLE);
    painter.sets(&[[7, 1, 5], [8, 1, 5]], LAVA);
    painter.fill([9, 2, 4], [9, 2, 5], BlockState::new(blocks::IRON_BARS, 0));
    painter.clear([7, 2, 4], [8, 2, 5]);
    painter.set([6, 1, 3], COBBLE);
    for y in [2, 3] {
        let front = match rules().rooms.furnaces_face_the_room {
            true => away_from_walls(painter.canvas, painter.at([6, y, 3])),
            false => [Face::South, Face::North][(painter.facing == Face::South) as usize],
        };
        painter.lay([6, y, 3], BlockState::new(blocks::FURNACE, front as u8));
    }

    painter.set([8, 1, 1], DOUBLE_SLAB);
    painter.sets(&[[0, 2, 2], [0, 2, 4], [2, 2, 6], [4, 2, 6]], PANE);
    painter.set([2, 1, 4], FENCE);
    painter.set([2, 2, 4], PLATE);
    painter.set([1, 1, 5], PLANKS);
    painter.set([2, 1, 5], stairs(2));
    painter.set([1, 1, 4], stairs(1));
    if rules().rooms.smithy_chests {
        painter.chest([5, 1, 5], Loot::Smithy, 3, 6);
    }
    (6..=8).for_each(|x| doorstep(painter, x));
    ground(painter, [10, 7], 6, COBBLE);
    villager(painter, [7, 1, 1], Some(SMITH));
}

fn crop(roll: i32) -> u16 {
    match roll {
        0 => blocks::CARROTS,
        1 => blocks::POTATOES,
        _ => blocks::WHEAT,
    }
}

fn farm(painter: &mut Painter, rolls: &[i32]) {
    let width = rolls.len() as i32 * 3 + 1;
    painter.clear([0, 1, 0], [width - 1, 4, 8]);
    painter.fill([0, 0, 0], [width - 1, 0, 8], LOG);
    for bed in 0..rolls.len() as i32 {
        painter.fill([bed * 3 + 1, 0, 1], [bed * 3 + 2, 0, 7], BlockState::new(blocks::FARMLAND, 0));
    }

    for middle in (3..width).step_by(6) {
        painter.fill([middle, 0, 1], [middle, 0, 7], WATER);
    }

    for z in 1..=7 {
        for bed in 0..rolls.len() * 2 {
            let age = painter.random.below(6) as u8 + 2;
            let x = 1 + bed as i32 / 2 * 3 + bed as i32 % 2;
            painter.set([x, 1, z], BlockState::new(crop(rolls[bed / 2]), age));
        }
    }

    ground(painter, [width, 9], 4, DIRT);
}

fn lamp(painter: &mut Painter) {
    painter.clear([0, 0, 0], [2, 3, 1]);
    painter.fill([1, 0, 0], [1, 2, 0], FENCE);
    painter.set([1, 3, 0], BlockState::new(blocks::WOOL, 15));
    let facing = painter.facing;
    let side = [Face::South, Face::East][matches!(facing, Face::North | Face::South) as usize];
    painter.torch([0, 3, 0], side.opposite());
    painter.torch([1, 3, 1], facing);
    painter.torch([2, 3, 0], side);
    painter.torch([1, 3, -1], facing.opposite());
}

pub fn part(building: Building, desert: bool) -> Part {
    let Building { kind, rolls, .. } = building;
    let sandy = desert && !(kind == Kind::Well && rules().rooms.wells_never_sandy);

    Part::new(building.bounds, building.facing, false, move |painter| {
        painter.desert = sandy;
        match kind {
            Kind::Well => well(painter),
            Kind::Road => road(painter),
            Kind::Cottage => cottage(painter, rolls[0] > 0),
            Kind::Church => church(painter),
            Kind::Library => library(painter),
            Kind::Hut => hut(painter, rolls[0] > 0, rolls[1]),
            Kind::Butcher => butcher(painter),
            Kind::WideFarm | Kind::Farm => farm(painter, &rolls),
            Kind::Smithy => smithy(painter),
            Kind::Longhouse => longhouse(painter),
            Kind::Lamp => lamp(painter),
        }
    })
}

pub fn sit(building: &mut Building, height: i32) {
    let Bounds { low, high } = &mut building.bounds;
    let floor = match building.kind {
        Kind::Road => return,
        Kind::Well => height - 11,
        _ => height,
    };
    let tall = high.y - low.y;
    (low.y, high.y) = (floor, floor + tall);
}
