use super::fort::{Kind, Room};
use super::loot::Loot;
use super::paint::{Painter, Part};
use crate::data::blocks::{self, BlockState};
use crate::random::JavaRandom;

const BRICK: BlockState = BlockState::new(blocks::NETHER_BRICK, 0);
const FENCE: BlockState = BlockState::new(blocks::NETHER_BRICK_FENCE, 0);
const STAIRS: BlockState = BlockState::new(blocks::NETHER_BRICK_STAIRS, 0);
const SOUL_SAND: BlockState = BlockState::new(blocks::SOUL_SAND, 0);
const TOWARDS_DOOR: u8 = 3;

fn bridge(painter: &mut Painter) {
    painter.fill([0, 3, 0], [4, 4, 18], BRICK);
    painter.clear([1, 5, 0], [3, 7, 18]);
    for x in [0, 4] {
        painter.fill([x, 5, 0], [x, 5, 18], BRICK);
    }

    painter.fill([0, 2, 0], [4, 2, 5], BRICK);
    painter.fill([0, 2, 13], [4, 2, 18], BRICK);
    painter.fill([0, 0, 0], [4, 1, 3], BRICK);
    painter.fill([0, 0, 15], [4, 1, 18], BRICK);
    for z in 0..=2 {
        painter.pillars([0, z], [4, z], BRICK);
        painter.pillars([0, 18 - z], [4, 18 - z], BRICK);
    }

    for x in [0, 4] {
        painter.fill([x, 1, 1], [x, 4, 1], FENCE);
        painter.fill([x, 3, 4], [x, 4, 4], FENCE);
        painter.fill([x, 3, 14], [x, 4, 14], FENCE);
        painter.fill([x, 1, 17], [x, 4, 17], FENCE);
    }
}

fn bridge_crossing(painter: &mut Painter) {
    painter.fill([7, 3, 0], [11, 4, 18], BRICK);
    painter.fill([0, 3, 7], [18, 4, 11], BRICK);
    painter.clear([8, 5, 0], [10, 7, 18]);
    painter.clear([0, 5, 8], [18, 7, 10]);
    for side in [7, 11] {
        painter.fill([side, 5, 0], [side, 5, 7], BRICK);
        painter.fill([side, 5, 11], [side, 5, 18], BRICK);
        painter.fill([0, 5, side], [7, 5, side], BRICK);
        painter.fill([11, 5, side], [18, 5, side], BRICK);
    }

    for (near, far) in [(0, 5), (13, 18)] {
        painter.fill([7, 2, near], [11, 2, far], BRICK);
        painter.fill([near, 2, 7], [far, 2, 11], BRICK);
    }

    for (near, far) in [(0, 3), (15, 18)] {
        painter.fill([7, 0, near], [11, 1, far], BRICK);
        painter.fill([near, 0, 7], [far, 1, 11], BRICK);
    }

    for (near, far) in [(0, 2), (16, 18)] {
        painter.pillars([7, near], [11, far], BRICK);
        painter.pillars([near, 7], [far, 11], BRICK);
    }
}

fn gate(painter: &mut Painter) {
    painter.fill([0, 0, 0], [6, 1, 6], BRICK);
    painter.clear([0, 2, 0], [6, 7, 6]);
    for (x, z) in [(0, 0), (5, 0), (0, 6), (5, 6)] {
        painter.fill([x, 2, z], [x + 1, 6, z], BRICK);
    }

    for (x, z) in [(0, 0), (6, 0), (0, 5), (6, 5)] {
        painter.fill([x, 2, z], [x, 6, z + 1], BRICK);
    }

    for side in [0, 6] {
        painter.fill([2, 6, side], [4, 6, side], BRICK);
        painter.fill([2, 5, side], [4, 5, side], FENCE);
        painter.fill([side, 6, 2], [side, 6, 4], BRICK);
        painter.fill([side, 5, 2], [side, 5, 4], FENCE);
    }

    painter.pillars([0, 0], [6, 6], BRICK);
}

fn stairwell(painter: &mut Painter) {
    painter.fill([0, 0, 0], [6, 1, 6], BRICK);
    painter.clear([0, 2, 0], [6, 10, 6]);
    painter.fill([0, 2, 0], [1, 8, 0], BRICK);
    painter.fill([5, 2, 0], [6, 8, 0], BRICK);
    painter.fill([0, 2, 1], [0, 8, 6], BRICK);
    painter.fill([6, 2, 1], [6, 8, 6], BRICK);
    painter.fill([1, 2, 6], [5, 8, 6], BRICK);
    painter.fill([0, 3, 2], [0, 5, 4], FENCE);
    painter.fill([6, 3, 2], [6, 5, 2], FENCE);
    painter.fill([6, 3, 4], [6, 5, 4], FENCE);
    painter.set([5, 2, 5], BRICK);
    for (x, top) in [(4, 3), (3, 4), (2, 5), (1, 6)] {
        painter.fill([x, 2, 5], [x, top, 5], BRICK);
    }

    painter.fill([1, 7, 1], [5, 7, 4], BRICK);
    painter.clear([6, 8, 2], [6, 8, 4]);
    painter.fill([2, 6, 0], [4, 8, 0], BRICK);
    painter.fill([2, 5, 0], [4, 5, 0], FENCE);
    painter.pillars([0, 0], [6, 6], BRICK);
}

fn throne(painter: &mut Painter) {
    painter.clear([0, 2, 0], [6, 7, 7]);
    for (y, z) in [(0, 0), (1, 0), (2, 1), (3, 2), (4, 3)] {
        painter.fill([1, y, z], [5, y, 7], BRICK);
    }

    for x in [1, 5] {
        painter.fill([x, 2, 0], [x, 4, 2], BRICK);
        painter.fill([x, 5, 2], [x, 5, 3], BRICK);
    }

    painter.fill([0, 5, 3], [0, 5, 8], BRICK);
    painter.fill([6, 5, 3], [6, 5, 8], BRICK);
    painter.fill([1, 5, 8], [5, 5, 8], BRICK);
    painter.sets(&[[1, 6, 3], [5, 6, 3]], FENCE);
    painter.fill([0, 6, 3], [0, 6, 8], FENCE);
    painter.fill([6, 6, 3], [6, 6, 8], FENCE);
    painter.fill([1, 6, 8], [5, 6, 8], FENCE);
    painter.fill([1, 7, 8], [5, 7, 8], FENCE);
    painter.fill([2, 8, 8], [4, 8, 8], FENCE);
    painter.spawner([3, 5, 5], "Blaze");
    painter.pillars([0, 0], [6, 6], BRICK);
}

fn keep_walls(painter: &mut Painter) {
    painter.fill([0, 3, 0], [12, 4, 12], BRICK);
    painter.clear([0, 5, 0], [12, 13, 12]);
    painter.fill([0, 5, 0], [1, 12, 12], BRICK);
    painter.fill([11, 5, 0], [12, 12, 12], BRICK);
    for (low, high) in [(2, 4), (8, 10)] {
        painter.fill([low, 5, 11], [high, 12, 12], BRICK);
        painter.fill([low, 5, 0], [high, 12, 1], BRICK);
    }

    for z in [0, 11] {
        painter.fill([5, 9, z], [7, 12, z + 1], BRICK);
    }

    painter.fill([2, 11, 2], [10, 12, 10], BRICK);
}

fn battlements(painter: &mut Painter) {
    for along in (1..=11).step_by(2) {
        for side in [0, 12] {
            painter.fill([along, 10, side], [along, 11, side], FENCE);
            painter.fill([side, 10, along], [side, 11, along], FENCE);
            painter.set([along, 13, side], BRICK);
            painter.set([side, 13, along], BRICK);
            painter.set([along + 1, 13, side], FENCE);
            painter.set([side, 13, along + 1], FENCE);
        }
    }

    painter.sets(&[[0, 13, 0], [0, 13, 12], [12, 13, 12], [12, 13, 0]], FENCE);
    for along in (3..=9).step_by(2) {
        painter.fill([1, 7, along], [1, 8, along], FENCE);
        painter.fill([11, 7, along], [11, 8, along], FENCE);
    }
}

fn keep_base(painter: &mut Painter) {
    painter.fill([4, 2, 0], [8, 2, 12], BRICK);
    painter.fill([0, 2, 4], [12, 2, 8], BRICK);
    for (near, far) in [(0, 3), (9, 12)] {
        painter.fill([4, 0, near], [8, 1, far], BRICK);
        painter.fill([near, 0, 4], [far, 1, 8], BRICK);
    }

    for (near, far) in [(0, 2), (10, 12)] {
        painter.pillars([4, near], [8, far], BRICK);
        painter.pillars([near, 4], [far, 8], BRICK);
    }
}

fn entrance(painter: &mut Painter) {
    keep_walls(painter);
    painter.fill([5, 8, 0], [7, 8, 0], FENCE);
    battlements(painter);
    keep_base(painter);
    painter.fill([5, 5, 5], [7, 5, 7], BRICK);
    painter.clear([6, 1, 6], [6, 4, 6]);
    painter.set([6, 0, 6], BRICK);
    painter.set([6, 5, 6], BlockState::new(blocks::FLOWING_LAVA, 0));
}

fn garden(painter: &mut Painter) {
    keep_walls(painter);
    battlements(painter);
    let stairs = STAIRS.with_meta(TOWARDS_DOOR ^ 1);
    for step in 0..=6 {
        let z = step + 4;
        painter.fill([5, 5 + step, z], [7, 5 + step, z], stairs);
        if (5..=8).contains(&z) {
            painter.fill([5, 5, z], [7, step + 4, z], BRICK);
        }

        if (9..=10).contains(&z) {
            painter.fill([5, 8, z], [7, step + 4, z], BRICK);
        }

        if step >= 1 {
            painter.clear([5, 6 + step, z], [7, 9 + step, z]);
        }
    }

    painter.fill([5, 12, 11], [7, 12, 11], stairs);
    painter.fill([5, 6, 7], [5, 7, 7], FENCE);
    painter.fill([7, 6, 7], [7, 7, 7], FENCE);
    painter.clear([5, 13, 12], [7, 13, 12]);
    for z in [2, 9] {
        painter.fill([2, 5, z], [3, 5, z + 1], BRICK);
        painter.fill([9, 5, z], [10, 5, z + 1], BRICK);
        painter.fill([4, 5, z], [4, 5, z + 1], STAIRS.with_meta(1));
        painter.fill([8, 5, z], [8, 5, z + 1], STAIRS);
    }

    painter.fill([2, 5, 4], [2, 5, 8], BRICK);
    painter.fill([10, 5, 4], [10, 5, 8], BRICK);
    for x in [3, 8] {
        painter.fill([x, 4, 4], [x + 1, 4, 8], SOUL_SAND);
        painter.fill([x, 5, 4], [x + 1, 5, 8], BlockState::new(blocks::NETHER_WART, 0));
    }

    keep_base(painter);
}

fn walls(painter: &mut Painter) {
    painter.fill([0, 0, 0], [4, 1, 4], BRICK);
    painter.clear([0, 2, 0], [4, 5, 4]);
}

fn roof(painter: &mut Painter) {
    painter.fill([0, 6, 0], [4, 6, 4], BRICK);
    painter.pillars([0, 0], [4, 4], BRICK);
}

fn windows(painter: &mut Painter, x: i32) {
    painter.fill([x, 2, 0], [x, 5, 4], BRICK);
    painter.fill([x, 3, 1], [x, 4, 1], FENCE);
    painter.fill([x, 3, 3], [x, 4, 3], FENCE);
}

fn hall(painter: &mut Painter) {
    walls(painter);
    windows(painter, 0);
    windows(painter, 4);
    roof(painter);
}

fn hall_crossing(painter: &mut Painter) {
    walls(painter);
    for (x, z) in [(0, 0), (4, 0), (0, 4), (4, 4)] {
        painter.fill([x, 2, z], [x, 5, z], BRICK);
    }

    roof(painter);
}

fn hall_turn(painter: &mut Painter, side: i32, chest: bool) {
    walls(painter);
    windows(painter, side);
    let open = 4 - side;
    painter.fill([open, 2, 0], [open, 5, 0], BRICK);
    painter.fill([0, 2, 4], [4, 5, 4], BRICK);
    painter.fill([1, 3, 4], [1, 4, 4], FENCE);
    painter.fill([3, 3, 4], [3, 4, 4], FENCE);
    if chest {
        painter.chest([[1, 3][(side == 4) as usize], 2, 3], Loot::Fortress, 2, 4);
    }

    roof(painter);
}

fn hall_stairs(painter: &mut Painter) {
    let stairs = STAIRS.with_meta(TOWARDS_DOOR);
    for z in 0..=9 {
        let floor = 1.max(7 - z);
        let roof = (floor + 5).max(14 - z).min(13);
        painter.fill([0, 0, z], [4, floor, z], BRICK);
        painter.clear([1, floor + 1, z], [3, roof - 1, z]);
        if z <= 6 {
            painter.fill([1, floor + 1, z], [3, floor + 1, z], stairs);
        }

        painter.fill([0, roof, z], [4, roof, z], BRICK);
        for x in [0, 4] {
            painter.fill([x, floor + 1, z], [x, roof - 1, z], BRICK);
            if z % 2 == 0 {
                painter.fill([x, floor + 2, z], [x, floor + 3, z], FENCE);
            }
        }

        painter.pillars([0, z], [4, z], BRICK);
    }
}

fn balcony(painter: &mut Painter) {
    painter.fill([0, 0, 0], [8, 1, 8], BRICK);
    painter.clear([0, 2, 0], [8, 5, 8]);
    painter.fill([0, 6, 0], [8, 6, 5], BRICK);
    for x in [0, 6] {
        painter.fill([x, 2, 0], [x + 2, 5, 0], BRICK);
        painter.fill([x + 1, 3, 0], [x + 1, 4, 0], FENCE);
    }

    painter.fill([0, 2, 4], [8, 2, 8], BRICK);
    painter.clear([1, 1, 4], [2, 2, 4]);
    painter.clear([6, 1, 4], [7, 2, 4]);
    painter.fill([0, 3, 8], [8, 3, 8], FENCE);
    for x in [0, 8] {
        painter.fill([x, 3, 6], [x, 3, 7], FENCE);
        painter.fill([x, 3, 4], [x, 5, 5], BRICK);
    }

    for x in [1, 6] {
        painter.fill([x, 3, 5], [x + 1, 5, 5], BRICK);
    }

    for x in [1, 7] {
        painter.fill([x, 4, 5], [x, 5, 5], FENCE);
    }

    painter.pillars([0, 0], [8, 5], BRICK);
}

fn end(painter: &mut Painter, seed: i32) {
    let mut random = JavaRandom::new(seed as i64);
    for x in 0..=4 {
        for y in 3..=4 {
            let far = random.below(8);
            painter.fill([x, y, 0], [x, y, far], BRICK);
        }
    }

    for x in [0, 4] {
        let far = random.below(8);
        painter.fill([x, 5, 0], [x, 5, far], BRICK);
    }

    for x in 0..=4 {
        let far = random.below(5);
        painter.fill([x, 2, 0], [x, 2, far], BRICK);
    }

    for x in 0..=4 {
        for y in 0..=1 {
            let far = random.below(3);
            painter.fill([x, y, 0], [x, y, far], BRICK);
        }
    }
}

pub fn part(room: Room) -> Part {
    let Room { kind, roll, .. } = room;

    Part::new(room.bounds, room.facing, false, move |painter| match kind {
        Kind::Bridge => bridge(painter),
        Kind::Crossing => bridge_crossing(painter),
        Kind::Gate => gate(painter),
        Kind::Stairwell => stairwell(painter),
        Kind::Throne => throne(painter),
        Kind::Entrance => entrance(painter),
        Kind::Garden => garden(painter),
        Kind::Hall => hall(painter),
        Kind::HallCrossing => hall_crossing(painter),
        Kind::RightTurn => hall_turn(painter, 0, roll == 0),
        Kind::LeftTurn => hall_turn(painter, 4, roll == 0),
        Kind::HallStairs => hall_stairs(painter),
        Kind::Balcony => balcony(painter),
        Kind::End => end(painter, roll),
    })
}
