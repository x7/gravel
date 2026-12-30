use super::monument::{DOWN, EAST, Kind, Monument, NORTH, Room, SOUTH, UP, WEST};
use super::paint::{Painter, Part, cells};
use super::plan::Spot;
use crate::data::blocks::{self, BlockState};
use crate::nbt::Compound;

const AIR: BlockState = BlockState::AIR;
const WATER: BlockState = BlockState::new(blocks::WATER, 0);
const ROUGH: BlockState = BlockState::new(blocks::PRISMARINE, 0);
const BRICK: BlockState = BlockState::new(blocks::PRISMARINE, 1);
const DARK: BlockState = BlockState::new(blocks::PRISMARINE, 2);
const LAMP: BlockState = BlockState::new(blocks::SEA_LANTERN, 0);
const SPONGE: BlockState = BlockState::new(blocks::SPONGE, 1);
const GOLD: BlockState = BlockState::new(blocks::GOLD_BLOCK, 0);
const LAST: i32 = 57;
const SURFACE: i32 = 24;

fn flood(painter: &mut Painter, from: Spot, to: Spot) {
    let [x, y, z] = to;
    painter.fill(from, [x, y.min(SURFACE - 1), z], WATER);
    painter.fill([from[0], from[1].max(SURFACE), from[2]], to, AIR);
}

fn cover(painter: &mut Painter, from: Spot, to: Spot) {
    for spot in cells(from, to) {
        if painter.block(spot).id() == WATER.id() {
            painter.set(spot, ROUGH);
        }
    }
}

fn mirror(painter: &mut Painter, from: Spot, to: Spot, state: BlockState) {
    painter.fill(from, to, state);
    painter.fill([LAST - to[0], from[1], from[2]], [LAST - from[0], to[1], to[2]], state);
}

fn frame(painter: &mut Painter, from: [i32; 2], to: [i32; 2], y: i32, state: BlockState) {
    let ([left, near], [right, far]) = (from, to);
    painter.fill([left, y, near], [right, y, near], state);
    painter.fill([left, y, far], [right, y, far], state);
    painter.fill([left, y, near], [left, y, far], state);
    painter.fill([right, y, near], [right, y, far], state);
}

fn outside(painter: &mut Painter) {
    flood(painter, [0, 0, 0], [LAST, SURFACE + 1, LAST]);
    mirror(painter, [0, 0, 0], [24, 0, 20], ROUGH);
    painter.fill([0, 0, 21], [LAST, 0, LAST], ROUGH);
    lower_walls(painter);
    facade(painter);
    gate(painter);
    terraces(painter);
    roof(painter);
    legs(painter);
    for idx in 1..=5 {
        let (y, far) = (idx * 2 - 2, LAST + idx);
        flood(painter, [-idx, y, -idx], [-idx, 23, far]);
        flood(painter, [far, y, -idx], [far, 23, far]);
        flood(painter, [1 - idx, y, -idx], [far - 1, 23, -idx]);
        flood(painter, [1 - idx, y, far], [far - 1, 23, far]);
    }
}

fn lower_walls(painter: &mut Painter) {
    for y in 1..=4 {
        let edge = y - 1;
        mirror(painter, [edge, y, edge], [edge, y, LAST - edge], BRICK);
        mirror(painter, [edge, y, edge], [25 - y, y, edge], BRICK);
        mirror(painter, [25 - y, y, edge], [25 - y, y, 20], BRICK);
        painter.fill([edge, y, LAST - edge], [LAST - edge, y, LAST - edge], BRICK);
    }

    mirror(painter, [4, 4, 4], [20, 4, 6], ROUGH);
    mirror(painter, [4, 4, 7], [6, 4, 53], ROUGH);
    mirror(painter, [18, 4, 7], [20, 4, 20], ROUGH);
    mirror(painter, [4, 1, 52], [6, 3, 52], ROUGH);
    mirror(painter, [5, 1, 51], [5, 3, 53], ROUGH);
    for x in [5, 8, 11, 14, 17, 19] {
        mirror(painter, [x, 5, 5], [x, 5, 5], BRICK);
    }

    for z in (8..=50).step_by(3).chain([52]) {
        mirror(painter, [5, 5, z], [5, 5, z], BRICK);
    }

    for z in (7..=19).step_by(3) {
        mirror(painter, [19, 5, z], [19, 5, z], BRICK);
    }
}

fn facade(painter: &mut Painter) {
    for y in 2..=4 {
        mirror(painter, [25 - y, y, 21], [23 + y, y, 21], ROUGH);
    }

    for y in 5..=7 {
        mirror(painter, [22 - y, y, 21], [28, y, 21], ROUGH);
    }

    mirror(painter, [15, 8, 21], [28, 9, 21], ROUGH);
    mirror(painter, [16, 10, 21], [28, 10, 21], ROUGH);
    mirror(painter, [17, 11, 21], [28, 11, 21], ROUGH);
    mirror(painter, [21, 12, 21], [28, 12, 21], ROUGH);
    for y in 1..=4 {
        mirror(painter, [24 + y, y, 21], [24 + y, y, 21], BRICK);
    }

    mirror(painter, [28, 4, 20], [28, 4, 20], BRICK);
    for (y, spots) in [
        (6, &[28][..]),
        (7, &[27]),
        (8, &[18, 20, 22, 26]),
        (9, &[18, 20, 22, 25, 28]),
        (10, &[24, 27]),
        (11, &[23, 26]),
        (12, &[22, 25, 28]),
    ] {
        spots.iter().for_each(|x| mirror(painter, [*x, y, 21], [*x, y, 21], DARK));
    }
}

fn gate(painter: &mut Painter) {
    for z in [5, 9, 13, 17] {
        mirror(painter, [24, 2, z], [24, 4, z], BRICK);
        mirror(painter, [22, 4, z], [23, 4, z], BRICK);
        mirror(painter, [25, 5, z], [25, 5, z], BRICK);
        mirror(painter, [26, 5, z], [26, 5, z], LAMP);
        mirror(painter, [26, 6, z], [26, 6, z], BRICK);
        painter.fill([27, 6, z], [30, 6, z], ROUGH);
    }
}

fn terraces(painter: &mut Painter) {
    for y in 5..=8 {
        let (left, near) = (y + 2, y + 2);
        mirror(painter, [left, y, near], [left, y, 54], BRICK);
        mirror(painter, [left, y, near], [22 - y, y, near], BRICK);
        mirror(painter, [22 - y, y, near], [22 - y, y, 20], BRICK);
    }

    for y in 5..=7 {
        painter.fill([y + 3, y, 54], [LAST - 3 - y, y, 54], ROUGH);
    }

    painter.fill([10, 8, 54], [47, 8, 54], BRICK);
    mirror(painter, [11, 8, 11], [13, 8, 53], ROUGH);
    painter.fill([14, 8, 44], [43, 8, 53], ROUGH);
    for (y, back) in [(9, 43), (10, 42), (11, 41), (12, 40)] {
        mirror(painter, [y + 5, y, 21], [y + 5, y, back], BRICK);
        painter.fill([y + 5, y, back], [LAST - 5 - y, y, back], BRICK);
    }

    for z in (12..=45).step_by(3) {
        mirror(painter, [12, 9, z], [12, 9, z], BRICK);
    }

    for x in (12..=45).step_by(3) {
        painter.sets(&[[x, 9, 45], [x, 9, 52]], BRICK);
    }

    for x in [12, 18, 24] {
        for (y, z) in [
            (9, 47),
            (9, 50),
            (10, 45),
            (10, 46),
            (10, 51),
            (10, 52),
            (11, 47),
            (11, 50),
            (12, 48),
            (12, 49),
        ] {
            mirror(painter, [x, y, z], [x, y, z], BRICK);
        }
    }
}

fn roof(painter: &mut Painter) {
    mirror(painter, [17, 12, 21], [20, 12, 21], BRICK);
    mirror(painter, [18, 12, 22], [20, 12, 39], ROUGH);
    painter.fill([21, 12, 37], [36, 12, 39], ROUGH);
    painter.fill([22, 12, 22], [35, 12, 35], ROUGH);
    frame(painter, [21, 21], [36, 36], 13, BRICK);
    for z in (23..=38).step_by(3) {
        mirror(painter, [19, 13, z], [19, 13, z], BRICK);
    }

    for x in (21..=36).step_by(3) {
        painter.set([x, 13, 38], BRICK);
    }

    for z in [25, 32] {
        mirror(painter, [25, 17, z], [25, 19, z], BRICK);
    }

    for (z, inner) in [(26, 27), (31, 30)] {
        mirror(painter, [26, 20, z], [26, 20, z], BRICK);
        mirror(painter, [27, 20, inner], [27, 20, inner], LAMP);
    }

    frame(painter, [27, 27], [30, 30], 21, ROUGH);
    for z in [27, 30] {
        mirror(painter, [27, 21, z], [27, 21, z], BRICK);
    }
}

fn legs(painter: &mut Painter) {
    for (column, row) in (0..7).flat_map(|column| (0..7).map(move |row| (column, row))) {
        let edge = column == 0 || column == 6 || row == 0 || row == 6;
        if !edge || (column, row) == (3, 0) {
            continue;
        }

        let (x, z) = (column * 9, row * 9);
        painter.fill([x, 0, z], [x + 3, 0, z + 3], BRICK);
        painter.pillars([x, z], [x + 3, z + 3], BRICK);
    }
}

fn floor(painter: &mut Painter, [x, y, z]: Spot, hole: bool) {
    painter.fill([x, y, z], [x + 7, y, z + 7], ROUGH);
    if hole {
        painter.fill([x + 3, y, z + 2], [x + 4, y, z + 5], BRICK);
        painter.fill([x + 2, y, z + 3], [x + 5, y, z + 4], BRICK);
        painter.fill([x + 3, y, z + 3], [x + 4, y, z + 4], WATER);
    }
}

fn walls(painter: &mut Painter, [width, depth]: [i32; 2], floors: i32) {
    for y in 1..floors * 4 {
        let state = [BRICK, ROUGH][(y % 4 == 2) as usize];
        frame(painter, [0, 0], [width - 1, depth - 1], y, state);
    }
}

fn shell(painter: &mut Painter, room: &Room, size: [i32; 2]) {
    let grid = [size[0] / 8, size[1] / 8];
    let across = (grid[0] * grid[1]) as usize;
    let floors = (room.doors.len() / across) as i32;
    for idx in 0..across {
        let (x, z) = (idx as i32 % grid[0] * 8, idx as i32 / grid[0] * 8);
        let hole = room.doors[idx][DOWN];
        if room.corner[1] > 0 {
            floor(painter, [x, 0, z], hole);
        }
    }

    ceiling(painter, room, size, floors * 4);
    walls(painter, size, floors);
    for (idx, doors) in room.doors.iter().enumerate() {
        let (cell, y) = ((idx % across) as i32, (idx / across) as i32 * 4);
        doorways(painter, [cell % grid[0] * 8, y, cell / grid[0] * 8], doors);
    }
}

fn doorways(painter: &mut Painter, [x, y, z]: Spot, doors: &[bool; 6]) {
    let sides = [
        (SOUTH, [3, 0], [4, 0]),
        (NORTH, [3, 7], [4, 7]),
        (WEST, [0, 3], [0, 4]),
        (EAST, [7, 3], [7, 4]),
    ];
    for (_, from, to) in sides.into_iter().filter(|(side, ..)| doors[*side]) {
        painter.fill([x + from[0], y + 1, z + from[1]], [x + to[0], y + 2, z + to[1]], WATER);
    }
}

fn ceiling(painter: &mut Painter, room: &Room, [width, depth]: [i32; 2], y: i32) {
    let across = (width * depth / 64) as usize;
    for (idx, linked) in room.linked_up[room.linked_up.len() - across..].iter().enumerate() {
        if *linked {
            continue;
        }

        let (x, z) = (idx as i32 % (width / 8) * 8, idx as i32 / (width / 8) * 8);
        let (right, back) = ((x + 7).min(width - 2), (z + 7).min(depth - 2));
        cover(painter, [x.max(1), y, z.max(1)], [right, y, back]);
    }
}

fn entry(painter: &mut Painter, room: &Room) {
    let doors = &room.doors[0];
    painter.fill([0, 3, 0], [2, 3, 7], BRICK);
    painter.fill([5, 3, 0], [7, 3, 7], BRICK);
    painter.fill([0, 2, 0], [1, 2, 7], BRICK);
    painter.fill([6, 2, 0], [7, 2, 7], BRICK);
    painter.fill([0, 1, 0], [0, 1, 7], BRICK);
    painter.fill([7, 1, 0], [7, 1, 7], BRICK);
    painter.fill([0, 1, 7], [7, 3, 7], BRICK);
    painter.fill([1, 1, 0], [2, 3, 0], BRICK);
    painter.fill([5, 1, 0], [6, 3, 0], BRICK);
    for (side, from, to) in [
        (NORTH, [3, 1, 7], [4, 2, 7]),
        (WEST, [0, 1, 3], [1, 2, 4]),
        (EAST, [6, 1, 3], [7, 2, 4]),
    ] {
        if doors[side] {
            painter.fill(from, to, WATER);
        }
    }
}

fn core(painter: &mut Painter) {
    cover(painter, [1, 8, 0], [14, 8, 14]);
    painter.fill([0, 7, 0], [15, 7, 15], BRICK);
    for (x, z) in [1, 6, 11].into_iter().flat_map(|x| [1, 6, 11].map(|z| (x, z))) {
        painter.fill([x, 7, z], [x + 3, 7, z + 3], WATER);
    }

    painter.fill([1, 7, 7], [14, 7, 8], WATER);
    painter.fill([7, 7, 5], [8, 7, 10], WATER);
    for y in 1..=6 {
        let state = [BRICK, ROUGH][(y == 2 || y == 6) as usize];
        frame(painter, [0, 0], [15, 15], y, state);
        painter.fill([2, y, 0], [5, y, 0], WATER);
        painter.fill([10, y, 0], [13, y, 0], WATER);
        for (x, z) in [0, 15].into_iter().flat_map(|x| [2, 10].map(|z| (x, z))) {
            painter.fill([x, y, z], [x, y, z + 3], WATER);
        }
    }

    core_pillars(painter);
    painter.fill([6, 3, 6], [9, 6, 9], DARK);
    painter.fill([7, 4, 7], [8, 5, 8], GOLD);
    for (x, z) in [6, 9].into_iter().flat_map(|x| [6, 9].map(|z| (x, z))) {
        painter.sets(&[[x, 3, z], [x, 6, z]], LAMP);
    }
}

fn core_pillars(painter: &mut Painter) {
    for (x, z) in [5, 10].into_iter().flat_map(|x| [5, 10].map(|z| (x, z))) {
        let (right, back) = (x == 10, z == 10);
        let (inner_x, inner_z) = ([6, 9][right as usize], [6, 9][back as usize]);
        painter.fill([x, 1, inner_z], [x, 2, inner_z], BRICK);
        painter.fill([inner_x, 1, z], [inner_x, 2, z], BRICK);
        painter.fill([x, 2, z], [x, 6, z], BRICK);
        let (corner_x, corner_z) = ([2, 13][right as usize], [2, 13][back as usize]);
        let beside_x = [3, 12][right as usize];
        let beside_z = [3, 12][back as usize];
        painter.sets(
            &[
                [corner_x, 1, corner_z],
                [beside_x, 1, corner_z],
                [corner_x, 1, beside_z],
            ],
            BRICK,
        );
    }
}

fn wide_tall(painter: &mut Painter) {
    for x in [2, 13] {
        painter.fill([x, 1, 3], [x, 7, 4], BRICK);
    }

    for z in [2, 5] {
        for (from, to) in [(3, 4), (11, 12)] {
            painter.fill([from, 1, z], [to, 7, z], BRICK);
        }

        painter.sets(&[[5, 4, z], [10, 4, z]], LAMP);
        for (y, reach) in [(5, 5), (6, 6), (7, 7)] {
            painter.fill([3, y, z], [reach, y, z], BRICK);
            painter.fill([15 - reach, y, z], [12, y, z], BRICK);
        }
    }

    for x in [5, 10] {
        painter.fill([x, 1, 3], [x, 4, 4], BRICK);
    }

    painter.fill([6, 4, 3], [6, 4, 4], BRICK);
    painter.fill([9, 4, 3], [9, 4, 4], BRICK);
    painter.fill([5, 7, 3], [10, 7, 4], BRICK);
}

fn long_tall(painter: &mut Painter, room: &Room) {
    painter.fill([3, 1, 7], [4, 7, 8], DARK);
    painter.fill([3, 2, 7], [4, 2, 8], LAMP);
    painter.fill([3, 6, 7], [4, 6, 8], LAMP);
    for (idx, side) in [2, 3].into_iter().flat_map(|idx| [WEST, EAST].map(|side| (idx, side))) {
        if !room.doors[idx][side] {
            continue;
        }

        let near = (idx as i32 - 2) * 8 + 2;
        let edge = [1, 6][(side == EAST) as usize];
        painter.fill([edge, 1, near], [edge, 3, near], BRICK);
        painter.fill([edge, 1, near + 3], [edge, 3, near + 3], BRICK);
        painter.fill([edge.min(5), 4, near], [edge.max(2), 4, near + 3], BRICK);
    }
}

fn long(painter: &mut Painter) {
    for (x, z) in [1, 6].into_iter().flat_map(|x| [1, 13].map(|z| (x, z))) {
        painter.fill([x, 1, z], [x, 1, z + 1], BRICK);
        painter.fill([x, 3, z], [x, 3, z + 1], BRICK);
    }

    for x in [2, 5] {
        for (lamp, wall) in [(5, 6), (10, 9)] {
            painter.set([x, 1, wall], BRICK);
            painter.set([x, 2, lamp], LAMP);
            painter.sets(&[[x, 3, lamp], [x, 3, wall]], BRICK);
        }
    }

    frame(painter, [2, 6], [5, 9], 2, BRICK);
}

fn wide(painter: &mut Painter) {
    painter.fill([5, 1, 0], [10, 1, 4], BRICK);
    painter.fill([6, 2, 0], [9, 2, 3], ROUGH);
    painter.fill([5, 3, 0], [10, 3, 4], BRICK);
    painter.sets(&[[6, 2, 3], [9, 2, 3]], LAMP);
}

fn tall(painter: &mut Painter, room: &Room) {
    painter.fill([0, 4, 0], [7, 4, 7], BRICK);
    painter.fill([1, 4, 3], [6, 4, 4], WATER);
    painter.fill([3, 4, 1], [4, 4, 6], WATER);
    for (x, z) in [1, 6].into_iter().flat_map(|x| [1, 6].map(|z| (x, z))) {
        painter.set([x, 4, z], WATER);
    }

    for (floor, doors) in room.doors.iter().enumerate() {
        let y = floor as i32 * 4 + 1;
        painter.fill([0, y, 0], [7, y + 2, 0], WATER);
        painter.fill([0, y, 7], [7, y + 2, 7], WATER);
        painter.fill([0, y, 0], [0, y + 2, 7], WATER);
        painter.fill([7, y, 0], [7, y + 2, 7], WATER);
        for (side, open) in [SOUTH, NORTH, WEST, EAST].map(|side| (side, doors[side])) {
            tall_side(painter, y, side, open);
        }
    }
}

fn tall_side(painter: &mut Painter, y: i32, side: usize, open: bool) {
    let edge = [0, 7][(side == NORTH || side == EAST) as usize];
    let place = |along: i32, y: i32| match side == SOUTH || side == NORTH {
        true => [along, y, edge],
        false => [edge, y, along],
    };
    if open {
        painter.fill(place(2, y), place(2, y + 2), BRICK);
        painter.fill(place(5, y), place(5, y + 2), BRICK);
        painter.fill(place(3, y + 2), place(4, y + 2), BRICK);
        return;
    }

    painter.fill(place(0, y), place(7, y + 2), BRICK);
    painter.fill(place(0, y + 1), place(7, y + 1), ROUGH);
}

fn attic(painter: &mut Painter) {
    painter.fill([0, 1, 0], [7, 3, 7], BRICK);
    painter.fill([0, 2, 0], [7, 2, 7], DARK);
    painter.fill([1, 1, 1], [6, 3, 6], WATER);
    for along in [3, 4] {
        painter.sets(&[[along, 1, 0], [along, 1, 7], [0, 1, along], [7, 1, along]], DARK);
    }

    for (x, z) in (1..=6).flat_map(|x| (1..=6).map(move |z| (x, z))) {
        if painter.random.below(3) == 0 {
            continue;
        }

        let low = 2 + (painter.random.below(4) != 0) as i32;
        painter.fill([x, low, z], [x, 3, z], SPONGE);
    }
}

fn simple(painter: &mut Painter, room: &Room, design: i32) {
    let doors = &room.doors[0];
    let open = doors.iter().filter(|open| **open).count();
    let column = design != 0 && painter.random.bool() && !doors[DOWN] && !doors[UP] && open > 1;
    match design {
        0 => alcoves(painter, doors),
        1 => arcade(painter, doors),
        _ => {
            frame(painter, [0, 0], [7, 7], 2, DARK);
            for along in [3, 4] {
                painter.sets(&[[along, 1, 0], [along, 1, 7], [0, 1, along], [7, 1, along]], DARK);
            }

            doorways(painter, [0, 0, 0], doors);
        }
    }

    if column {
        painter.fill([3, 1, 3], [4, 3, 4], BRICK);
        painter.fill([3, 2, 3], [4, 2, 4], ROUGH);
    }
}

fn alcoves(painter: &mut Painter, doors: &[bool; 6]) {
    for (x, z) in [0, 5].into_iter().flat_map(|x| [0, 5].map(|z| (x, z))) {
        painter.fill([x, 1, z], [x + 2, 1, z + 2], BRICK);
        painter.fill([x, 3, z], [x + 2, 3, z + 2], BRICK);
    }

    for x in [1, 6] {
        painter.sets(&[[x, 2, 1], [x, 2, 6]], LAMP);
    }

    for (side, from, to) in [
        (SOUTH, [3, 0], [4, 1]),
        (NORTH, [3, 6], [4, 7]),
        (WEST, [0, 3], [1, 4]),
        (EAST, [6, 3], [7, 4]),
    ] {
        if !doors[side] {
            painter.fill([from[0], 1, from[1]], [to[0], 1, to[1]], BRICK);
            painter.fill([from[0], 3, from[1]], [to[0], 3, to[1]], BRICK);
        }
    }
}

fn arcade(painter: &mut Painter, doors: &[bool; 6]) {
    for (x, z) in [2, 5].into_iter().flat_map(|x| [2, 5].map(|z| (x, z))) {
        painter.fill([x, 1, z], [x, 3, z], BRICK);
        painter.set([x, 2, z], LAMP);
    }

    for (x, z) in [0, 7].into_iter().flat_map(|x| [0, 7].map(|z| (x, z))) {
        painter.set([x, 2, z], BRICK);
    }

    for (side, from, to) in [
        (SOUTH, [2, 0], [5, 0]),
        (NORTH, [2, 7], [5, 7]),
        (WEST, [0, 2], [0, 5]),
        (EAST, [7, 2], [7, 5]),
    ] {
        if doors[side] {
            painter.fill([from[0], 1, from[1]], [to[0], 3, to[1]], WATER);
        }
    }
}

fn wing(painter: &mut Painter, design: i32) {
    if design == 0 {
        guard_hall(painter);
        elder(painter, [11, 2, 16]);
        return;
    }

    guard_tower(painter);
    elder(painter, [11, 5, 13]);
}

fn guard_hall(painter: &mut Painter) {
    painter.fill([6, 0, 6], [16, 0, 20], BRICK);
    painter.fill([9, 0, 5], [13, 0, 5], BRICK);
    painter.fill([10, 0, 7], [12, 0, 7], DARK);
    for x in [8, 14] {
        painter.fill([x, 0, 10], [x, 0, 12], DARK);
    }

    for x in [10, 12] {
        painter.sets(&[[x, 0, 10], [x, 0, 12]], LAMP);
    }

    for x in [6, 16] {
        painter.fill([x, 1, 6], [x, 3, 20], BRICK);
        for z in [9, 12, 15, 18] {
            painter.set([x, 3, z], LAMP);
        }
    }

    for [from, to] in [[6, 9], [13, 16]] {
        painter.fill([from, 1, 6], [to, 3, 6], BRICK);
    }

    painter.fill([6, 0, 21], [7, 3, 21], BRICK);
    painter.fill([15, 0, 21], [16, 3, 21], BRICK);
    painter.sets(&[[7, 4, 21], [15, 4, 21], [9, 7, 20], [13, 7, 20]], BRICK);
    painter.sets(&[[8, 3, 6], [14, 3, 6]], LAMP);
    painter.fill([7, 1, 7], [9, 1, 7], BRICK);
    painter.fill([13, 1, 7], [15, 1, 7], BRICK);
    painter.fill([7, 1, 8], [7, 1, 20], BRICK);
    painter.fill([15, 1, 8], [15, 1, 20], BRICK);
    painter.fill([6, 1, 18], [16, 1, 20], BRICK);
    painter.fill([9, 2, 19], [13, 2, 20], BRICK);
    painter.fill([10, 3, 20], [12, 3, 20], BRICK);
    for (x, z) in [4, 18].into_iter().flat_map(|x| [4, 18].map(|z| (x, z))) {
        painter.fill([x, 0, z], [x, 2, z], BRICK);
        painter.set([x, 1, z], LAMP);
    }

    painter.fill([11, 1, 10], [11, 6, 12], ROUGH);
    painter.fill([10, 1, 11], [12, 6, 11], ROUGH);
}

fn guard_tower(painter: &mut Painter) {
    for (x, z) in [(8, 7), (14, 7), (8, 14), (14, 14), (9, 18), (13, 18)] {
        painter.fill([x, 0, z], [x, 3, z], BRICK);
    }

    painter.fill([7, 3, 7], [15, 3, 14], BRICK);
    for x in [8, 14] {
        painter.fill([x, 3, 8], [x, 3, 13], DARK);
    }

    painter.fill([9, 3, 18], [13, 3, 20], BRICK);
    for x in [9, 13] {
        painter.fill([x, 4, 20], [x, 6, 20], BRICK);
        painter.set([x, 5, 20], LAMP);
    }

    for y in [0, 1, 2, 4, 5, 6] {
        painter.fill([10, y, 10], [12, y, 12], ROUGH);
        let corner = [BRICK, LAMP][(y % 4 == 0) as usize];
        painter.sets(&[[10, y, 10], [12, y, 10], [10, y, 12], [12, y, 12]], corner);
    }
}

fn penthouse(painter: &mut Painter) {
    painter.fill([2, -1, 2], [11, -1, 11], BRICK);
    painter.fill([6, -1, 3], [7, -1, 4], WATER);
    painter.fill([6, -1, 7], [7, -1, 8], DARK);
    frame(painter, [0, 0], [13, 13], 0, BRICK);
    frame(painter, [0, 0], [13, 13], 1, BRICK);
    frame(painter, [1, 1], [12, 12], 2, BRICK);
    painter.fill([2, 3, 2], [11, 3, 11], BRICK);
    painter.fill([3, 3, 3], [10, 3, 10], ROUGH);
    for along in [2, 5, 8, 11] {
        painter.sets(&[[along, 0, 0], [0, 0, along], [13, 0, along]], LAMP);
    }

    for x in [2, 9] {
        painter.fill([x, 0, 3], [x + 2, 0, 9], BRICK);
        painter.fill([x + 1, 0, 3], [x + 1, 0, 4], DARK);
        painter.fill([x + 1, 0, 6], [x + 1, 0, 7], DARK);
    }

    painter.sets(&[[5, 0, 8], [8, 0, 8], [3, 0, 10], [10, 0, 10]], BRICK);
    painter.fill([5, 0, 9], [8, 0, 9], BRICK);
    painter.fill([4, 0, 10], [9, 0, 11], BRICK);
    painter.fill([6, 0, 10], [7, 0, 10], DARK);
    for (x, z) in [3, 10].into_iter().flat_map(|x| [2, 5, 8].map(|z| (x, z))) {
        painter.fill([x, 0, z], [x, 2, z], BRICK);
    }

    for x in [5, 8] {
        painter.fill([x, 0, 10], [x, 2, 10], BRICK);
    }

    elder(painter, [6, 1, 6]);
}

fn elder(painter: &mut Painter, spot: Spot) {
    let data = Compound::new().with("Elder", true).with("PersistenceRequired", true);
    painter.being(spot, "Guardian", data);
}

fn size(room: &Room) -> Spot {
    match room.kind {
        Kind::Core => [16, 8, 16],
        Kind::WideTall => [16, 8, 8],
        Kind::LongTall => [8, 8, 16],
        Kind::Long => [8, 4, 16],
        Kind::Wide => [16, 4, 8],
        Kind::Tall => [8, 8, 8],
        Kind::Wing(_) => [23, 8, 21],
        Kind::Penthouse => [14, 5, 14],
        _ => [8, 4, 8],
    }
}

fn furnish(painter: &mut Painter, room: &Room) {
    let [width, _, depth] = size(room);
    if !matches!(room.kind, Kind::Entry | Kind::Core | Kind::Wing(_) | Kind::Penthouse) {
        shell(painter, room, [width, depth]);
    }

    match room.kind {
        Kind::Entry => entry(painter, room),
        Kind::Core => core(painter),
        Kind::WideTall => wide_tall(painter),
        Kind::LongTall => long_tall(painter, room),
        Kind::Long => long(painter),
        Kind::Wide => wide(painter),
        Kind::Tall => tall(painter, room),
        Kind::Attic => attic(painter),
        Kind::Simple(design) => simple(painter, room, design),
        Kind::Wing(design) => wing(painter, design),
        Kind::Penthouse => penthouse(painter),
    }
}

pub fn part(monument: Monument) -> Part {
    let rooms = monument.rooms;

    Part::new(monument.bounds, monument.facing, false, move |painter| {
        outside(painter);
        for room in &rooms {
            let mut inner = painter.inside(room.corner, size(room));
            if inner.tile.overlaps(&inner.room) {
                furnish(&mut inner, room);
            }
        }
    })
}
