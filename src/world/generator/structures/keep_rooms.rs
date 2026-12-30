use super::keep::{Door, Kind, Room};
use super::loot::Loot;
use super::paint::{Painter, Part, cells, is_edge};
use super::plan::Spot;
use crate::data::blocks::{self, BlockState};
use crate::random::JavaRandom;
use crate::version::rules;
use crate::world::position::Face;

const AIR: BlockState = BlockState::AIR;
const BRICK: BlockState = BlockState::new(blocks::STONE_BRICK, 0);
const SLAB: BlockState = BlockState::new(blocks::STONE_SLAB, 0);
const BRICK_SLAB: BlockState = BlockState::new(blocks::STONE_SLAB, 5);
const BARS: BlockState = BlockState::new(blocks::IRON_BARS, 0);
const TORCH: BlockState = BlockState::new(blocks::TORCH, 5);
const PLANKS: BlockState = BlockState::new(blocks::PLANKS, 0);
const SHELF: BlockState = BlockState::new(blocks::BOOKSHELF, 0);
const FENCE: BlockState = BlockState::new(blocks::FENCE, 0);
const COBBLE: BlockState = BlockState::new(blocks::COBBLESTONE, 0);
const LAVA: BlockState = BlockState::new(blocks::FLOWING_LAVA, 0);
const TOWARDS_DOOR: u8 = 3;

fn mixed(random: &mut JavaRandom, edge: bool) -> BlockState {
    if !edge {
        return AIR;
    }

    let roll = random.float();

    match roll {
        _ if roll < 0.2 => BRICK.with_meta(2),
        _ if roll < 0.5 => BRICK.with_meta(1),
        _ if roll < 0.55 => BlockState::new(blocks::MONSTER_EGG, 2),
        _ => BRICK,
    }
}

fn bricks(painter: &mut Painter, from: Spot, to: Spot) {
    painter.replace(from, to, mixed);
}

fn wall(painter: &mut Painter, from: Spot, to: Spot) {
    for spot in cells(from, to) {
        let edge = is_edge(spot, from, to);
        let state = mixed(painter.random, edge);
        painter.set(spot, state);
    }
}

fn opening(painter: &mut Painter, [x, y, z]: Spot) {
    painter.clear([x, y, z], [x + 2, y + 2, z]);
}

fn doorway(painter: &mut Painter, [x, y, z]: Spot, door: Door) {
    let frame = [
        [x, y, z],
        [x, y + 1, z],
        [x, y + 2, z],
        [x + 1, y + 2, z],
        [x + 2, y + 2, z],
        [x + 2, y + 1, z],
        [x + 2, y, z],
    ];
    let button = |side: u8| BlockState::new(blocks::STONE_BUTTON, side);
    match door {
        Door::Opening => opening(painter, [x, y, z]),
        Door::Wood => {
            painter.sets(&frame, BRICK);
            painter.door([x + 1, y, z], blocks::WOODEN_DOOR, [rules().rooms.unturned, 8]);
        }
        Door::Grates => {
            painter.clear([x + 1, y, z], [x + 1, y + 1, z]);
            painter.sets(&frame, BARS);
        }
        Door::Iron => {
            painter.sets(&frame, BRICK);
            painter.door([x + 1, y, z], blocks::IRON_DOOR, [rules().rooms.unturned, 8]);
            painter.set([x + 2, y + 1, z + 1], button(3));
            painter.set([x + 2, y + 1, z - 1], button(4));
        }
    }
}

fn stairwell(painter: &mut Painter, door: Door) {
    bricks(painter, [0, 0, 0], [4, 10, 4]);
    doorway(painter, [1, 7, 0], door);
    opening(painter, [1, 1, 4]);
    let steps = [
        [2, 6, 1],
        [1, 5, 1],
        [1, 5, 2],
        [1, 4, 3],
        [2, 4, 3],
        [3, 3, 3],
        [3, 3, 2],
        [3, 2, 1],
        [2, 2, 1],
    ];
    painter.sets(&steps, BRICK);
    painter.sets(&[[1, 1, 1], [1, 1, 2]], BRICK);
    let edges = [[1, 6, 1], [1, 5, 3], [3, 4, 3], [3, 3, 1], [1, 2, 1], [1, 1, 3]];
    painter.sets(&edges, SLAB);
}

fn straight(painter: &mut Painter, door: Door, left: bool, right: bool) {
    bricks(painter, [0, 0, 0], [4, 4, 6]);
    doorway(painter, [1, 1, 0], door);
    opening(painter, [1, 1, 6]);
    painter.maybe_torches(0.1, &[[1, 2, 1], [3, 2, 1], [1, 2, 5], [3, 2, 5]]);

    for (x, _) in [(0, left), (4, right)].into_iter().filter(|(_, open)| *open) {
        painter.clear([x, 1, 2], [x, 3, 4]);
    }
}

fn chest_hall(painter: &mut Painter, door: Door) {
    bricks(painter, [0, 0, 0], [4, 4, 6]);
    doorway(painter, [1, 1, 0], door);
    opening(painter, [1, 1, 6]);
    painter.fill([3, 1, 2], [3, 1, 4], BRICK);
    painter.sets(&[[3, 1, 1], [3, 1, 5], [3, 2, 2], [3, 2, 4]], BRICK_SLAB);
    painter.fill([2, 1, 2], [2, 1, 4], BRICK_SLAB);
    painter.chest([3, 2, 3], Loot::Corridor, 2, 2);
}

fn steps(painter: &mut Painter, door: Door) {
    bricks(painter, [0, 0, 0], [4, 10, 7]);
    doorway(painter, [1, 7, 0], door);
    opening(painter, [1, 1, 7]);
    let stair = BlockState::new(blocks::STONE_STAIRS, TOWARDS_DOOR);
    for step in 0..6 {
        painter.fill([1, 6 - step, 1 + step], [3, 6 - step, 1 + step], stair);
        if step < 5 {
            painter.fill([1, 5 - step, 1 + step], [3, 5 - step, 1 + step], BRICK);
        }
    }
}

fn turn(painter: &mut Painter, door: Door) {
    bricks(painter, [0, 0, 0], [4, 4, 4]);
    doorway(painter, [1, 1, 0], door);
    let side = [4, 0][matches!(painter.facing, Face::North | Face::East) as usize];
    painter.clear([side, 1, 1], [side, 3, 3]);
}

fn crossroads(painter: &mut Painter, door: Door, exits: [bool; 4]) {
    bricks(painter, [0, 0, 0], [9, 8, 10]);
    doorway(painter, [4, 3, 0], door);
    let [left_low, left_high, right_low, right_high] = exits;
    let sides = [
        (left_low, 0, 3, 1),
        (right_low, 9, 3, 1),
        (left_high, 0, 5, 7),
        (right_high, 9, 5, 7),
    ];
    for (_, x, y, z) in sides.into_iter().filter(|side| side.0) {
        painter.clear([x, y, z], [x, y + 2, z + 2]);
    }

    painter.clear([5, 1, 10], [7, 3, 10]);
    wall(painter, [1, 2, 1], [8, 2, 6]);
    wall(painter, [4, 1, 5], [4, 4, 9]);
    wall(painter, [8, 1, 5], [8, 4, 9]);
    wall(painter, [1, 4, 7], [3, 4, 9]);
    wall(painter, [1, 3, 5], [3, 3, 6]);
    painter.fill([1, 3, 4], [3, 3, 4], SLAB);
    painter.fill([1, 4, 6], [3, 4, 6], SLAB);
    wall(painter, [5, 1, 7], [7, 1, 8]);
    painter.fill([5, 1, 9], [7, 1, 9], SLAB);
    painter.fill([5, 2, 7], [7, 2, 7], SLAB);
    painter.fill([4, 5, 7], [4, 5, 9], SLAB);
    painter.fill([8, 5, 7], [8, 5, 9], SLAB);
    painter.fill([5, 5, 7], [7, 5, 9], BlockState::new(blocks::DOUBLE_STONE_SLAB, 0));
    painter.loose_torches(&[[6, 5, 6]]);
}

fn prison(painter: &mut Painter, door: Door) {
    bricks(painter, [0, 0, 0], [8, 4, 10]);
    doorway(painter, [1, 1, 0], door);
    painter.clear([1, 1, 10], [3, 3, 10]);
    for z in [1, 3, 7, 9] {
        wall(painter, [4, 1, z], [4, 3, z]);
    }

    painter.fill([4, 1, 4], [4, 3, 6], BARS);
    painter.fill([5, 1, 5], [7, 3, 5], BARS);
    let hinge = match painter.facing {
        Face::West => 0,
        Face::East => 2,
        _ => 3,
    };
    for z in [2, 8] {
        painter.set([4, 3, z], BARS);
        painter.door([4, 1, z], blocks::IRON_DOOR, [hinge, hinge | 8]);
    }
}

fn filler(painter: &mut Painter, length: i32) {
    painter.fill([0, 0, 0], [4, 4, length - 1], BRICK);
    painter.clear([1, 1, 0], [3, 3, length - 1]);
}

fn junction(painter: &mut Painter, door: Door, style: i32) {
    bricks(painter, [0, 0, 0], [10, 6, 10]);
    doorway(painter, [4, 1, 0], door);
    painter.clear([4, 1, 10], [6, 3, 10]);
    painter.clear([0, 1, 4], [0, 3, 6]);
    painter.clear([10, 1, 4], [10, 3, 6]);
    match style {
        0 => {
            painter.fill([5, 1, 5], [5, 3, 5], BRICK);
            let ring = [
                [4, 1, 4],
                [4, 1, 5],
                [4, 1, 6],
                [6, 1, 4],
                [6, 1, 5],
                [6, 1, 6],
                [5, 1, 4],
                [5, 1, 6],
            ];
            painter.sets(&ring, SLAB);
            painter.loose_torches(&[[4, 3, 5], [6, 3, 5], [5, 3, 4], [5, 3, 6]]);
        }
        1 => {
            for step in 3..=7 {
                painter.sets(&[[3, 1, step], [7, 1, step], [step, 1, 3], [step, 1, 7]], BRICK);
            }

            painter.fill([5, 1, 5], [5, 3, 5], BRICK);
            painter.set([5, 4, 5], BlockState::new(blocks::FLOWING_WATER, 0));
        }
        2 => loft(painter),
        _ => {}
    }
}

fn loft(painter: &mut Painter) {
    for step in 1..=9 {
        painter.sets(&[[1, 3, step], [9, 3, step], [step, 3, 1], [step, 3, 9]], COBBLE);
    }

    painter.sets(&[[5, 1, 4], [5, 1, 6], [5, 3, 4], [5, 3, 6]], COBBLE);
    painter.sets(&[[4, 1, 5], [6, 1, 5], [4, 3, 5], [6, 3, 5]], COBBLE);
    for (x, z) in [(4, 4), (6, 4), (4, 6), (6, 6)] {
        painter.fill([x, 1, z], [x, 3, z], COBBLE);
    }

    painter.loose_torches(&[[5, 3, 5]]);
    painter.fill([2, 3, 2], [3, 3, 8], PLANKS);
    painter.fill([7, 3, 2], [8, 3, 8], PLANKS);
    painter.fill([4, 3, 2], [6, 3, 3], PLANKS);
    painter.fill([4, 3, 7], [6, 3, 8], PLANKS);
    painter.fill([9, 1, 3], [9, 3, 3], BlockState::new(blocks::LADDER, 4));
    painter.always_chest([3, 4, 8], Loot::Crossing, 1, 4);
}

fn library(painter: &mut Painter, door: Door, tall: bool) {
    let height = [6, 11][tall as usize];
    bricks(painter, [0, 0, 0], [13, height - 1, 14]);
    doorway(painter, [4, 1, 0], door);
    painter.sprinkle(0.07, [2, 1, 1], [11, 4, 13], BlockState::new(blocks::WEB, 0));
    for z in 1..=13 {
        let post = (z - 1) % 4 == 0;
        for x in [1, 12] {
            let wall = [SHELF, PLANKS][post as usize];
            painter.fill([x, 1, z], [x, 4, z], wall);
            if tall {
                painter.fill([x, 6, z], [x, 9, z], wall);
            }
        }
    }

    for z in (3..12).step_by(2) {
        for (left, right) in [(3, 4), (6, 7), (9, 10)] {
            painter.fill([left, 1, z], [right, 3, z], SHELF);
        }
    }

    for z in [1, 5, 9, 13] {
        painter.loose_torches(&[[2, 3, z], [11, 3, z]]);
    }

    if tall {
        gallery(painter);
    }

    painter.always_chest([3, 3, 5], Loot::Library, 1, 4);
    if tall {
        painter.set([12, 9, 1], AIR);
        painter.always_chest([12, 8, 1], Loot::Library, 1, 4);
    }
}

fn gallery(painter: &mut Painter) {
    painter.fill([1, 5, 1], [3, 5, 13], PLANKS);
    painter.fill([10, 5, 1], [12, 5, 13], PLANKS);
    painter.fill([4, 5, 1], [9, 5, 2], PLANKS);
    painter.fill([4, 5, 12], [9, 5, 13], PLANKS);
    painter.sets(&[[9, 5, 11], [8, 5, 11], [9, 5, 10]], PLANKS);
    painter.fill([3, 6, 2], [3, 6, 12], FENCE);
    painter.fill([10, 6, 2], [10, 6, 10], FENCE);
    painter.fill([4, 6, 2], [9, 6, 2], FENCE);
    painter.fill([4, 6, 12], [8, 6, 12], FENCE);
    painter.sets(&[[9, 6, 11], [8, 6, 11], [9, 6, 10]], FENCE);
    painter.fill([10, 1, 13], [10, 7, 13], BlockState::new(blocks::LADDER, 2));
    painter.fill([6, 8, 7], [7, 9, 7], FENCE);
    let arms = [
        [5, 7, 7],
        [6, 7, 6],
        [6, 7, 7],
        [6, 7, 8],
        [7, 7, 6],
        [7, 7, 7],
        [7, 7, 8],
        [8, 7, 7],
    ];
    painter.sets(&arms, FENCE);
    painter.sets(&[[5, 8, 7], [8, 8, 7], [6, 8, 6], [6, 8, 8], [7, 8, 6], [7, 8, 8]], TORCH);
}

fn portal(painter: &mut Painter) {
    wall(painter, [0, 0, 0], [10, 7, 15]);
    doorway(painter, [4, 1, 0], Door::Grates);
    wall(painter, [1, 6, 1], [1, 6, 14]);
    wall(painter, [9, 6, 1], [9, 6, 14]);
    wall(painter, [2, 6, 1], [8, 6, 2]);
    wall(painter, [2, 6, 14], [8, 6, 14]);
    wall(painter, [1, 1, 1], [2, 1, 4]);
    wall(painter, [8, 1, 1], [9, 1, 4]);
    painter.fill([1, 1, 1], [1, 1, 3], LAVA);
    painter.fill([9, 1, 1], [9, 1, 3], LAVA);
    wall(painter, [3, 1, 8], [7, 1, 12]);
    painter.fill([4, 1, 9], [6, 1, 11], LAVA);
    for along in (3..14).step_by(2) {
        painter.fill([0, 3, along], [0, 4, along], BARS);
        painter.fill([10, 3, along], [10, 4, along], BARS);
    }

    for along in (2..9).step_by(2) {
        painter.fill([along, 3, 15], [along, 4, 15], BARS);
    }

    wall(painter, [4, 1, 5], [6, 1, 7]);
    wall(painter, [4, 2, 6], [6, 2, 7]);
    wall(painter, [4, 3, 7], [6, 3, 7]);
    for step in 0..3 {
        let stair = BlockState::new(blocks::STONE_BRICK_STAIRS, TOWARDS_DOOR ^ 1);
        painter.fill([4, 1 + step, 4 + step], [6, 1 + step, 4 + step], stair);
    }

    let row = |z: i32, meta: u8| (4..=6).map(move |x| ([x, 3, z], meta));
    let side = |x: i32, meta: u8| (9..=11).map(move |z| ([x, 3, z], meta));
    for (spot, meta) in row(8, 0).chain(row(12, 2)).chain(side(3, 3)).chain(side(7, 1)) {
        let eye = 4 * (painter.random.float() > 0.9) as u8;
        painter.set(spot, BlockState::new(blocks::END_PORTAL_FRAME, meta | eye));
    }

    painter.spawner([5, 3, 6], "Silverfish");
}

pub fn part(room: Room) -> Part {
    let Room { kind, door, .. } = room;

    Part::new(room.bounds, room.facing, kind != Kind::Portal, move |painter| match kind {
        Kind::Stairwell { .. } => stairwell(painter, door),
        Kind::Straight { left, right } => straight(painter, door, left, right),
        Kind::Chest => chest_hall(painter, door),
        Kind::Steps => steps(painter, door),
        Kind::Turn => turn(painter, door),
        Kind::Crossroads { exits } => crossroads(painter, door, exits),
        Kind::Prison => prison(painter, door),
        Kind::Filler { length } => filler(painter, length),
        Kind::Junction { style } => junction(painter, door, style),
        Kind::Library { tall } => library(painter, door, tall),
        Kind::Portal => portal(painter),
    })
}
