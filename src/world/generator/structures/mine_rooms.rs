use super::loot::{Loot, Order};
use super::mine::{Kind, Room};
use super::paint::{Painter, Part, cells, is_full};
use super::plan::{Bounds, Spot};
use crate::data::blocks::{self, BlockState};
use crate::item::slots_to_nbt;
use crate::nbt::Compound;
use crate::version::rules;
use crate::world::generator::trees::Ground;
use crate::world::position::Face;

const PLANKS: BlockState = BlockState::new(blocks::PLANKS, 0);
const FENCE: BlockState = BlockState::new(blocks::FENCE, 0);
const WEB: BlockState = BlockState::new(blocks::WEB, 0);
const RAIL: BlockState = BlockState::new(blocks::RAIL, 0);
const TORCH: BlockState = BlockState::new(blocks::TORCH, 1);
const AIR: BlockState = BlockState::AIR;

fn floor(painter: &mut Painter, width: i32, length: i32) {
    if !rules().ground.mines_bridge_gaps {
        return;
    }

    for idx in 0..width * length {
        let spot = [idx / length, -1, idx % length];
        if painter.block(spot).is_air() {
            painter.set(spot, PLANKS);
        }
    }
}

fn beam(painter: &mut Painter, z: i32) {
    painter.fill([0, 0, z], [0, 1, z], FENCE);
    painter.fill([2, 0, z], [2, 1, z], FENCE);
    if painter.random.below(4) == 0 {
        painter.sets(&[[0, 2, z], [2, 2, z]], PLANKS);
        return;
    }

    painter.fill([0, 2, z], [2, 2, z], PLANKS);
}

fn cart(painter: &mut Painter, spot: Spot) {
    if !rules().rooms.mine_chests_ride {
        return painter.always_chest(spot, Loot::Mineshaft, 3, 4);
    }

    let pos = painter.at(spot);
    let order = Order::roll(Loot::Mineshaft, 3, 4, painter.random);
    if !painter.reaches(pos) || !painter.block(spot).is_air() {
        return;
    }

    let mut slots = vec![None; 27];
    let turn = painter.random.bool() as u8;
    painter.canvas.set(pos, RAIL.with_meta(turn));
    order.stock(&mut slots, painter.random);
    painter.being(
        spot,
        "MinecartChest",
        Compound::new().with("Items", slots_to_nbt(slots.iter().enumerate().map(|(idx, slot)| (idx as i8, slot)))),
    );
}

fn tunnel(painter: &mut Painter, rails: bool, spiders: bool) {
    let (low, high) = (painter.room.low, painter.room.high);
    let length = (high.x - low.x).max(high.z - low.z) + 1;
    painter.clear([0, 0, 0], [2, 1, length - 1]);
    painter.sprinkle(0.8, [0, 2, 0], [2, 2, length - 1], AIR);
    if spiders {
        painter.sprinkle(0.6, [0, 0, 0], [2, 1, length - 1], WEB);
    }

    let mut nested = (2..length).step_by(5).any(|z| painter.has_passed([1, 0, z - 1], [1, 0, z + 1]));
    for z in (2..length).step_by(5) {
        beam(painter, z);
        for (chance, dz) in [(0.1, -1), (0.1, 1), (0.05, -2), (0.05, 2)] {
            painter.maybe(chance, [0, 2, z + dz], WEB);
            painter.maybe(chance, [2, 2, z + dz], WEB);
        }

        for spot in [[1, 2, z - 1], [1, 2, z + 1]] {
            let lit = painter.random.float() < 0.05;
            if lit && rules().rooms.torches_find_walls {
                painter.loose_torches(&[spot]);
                continue;
            }

            if lit && is_full(painter.canvas.block(painter.at(spot).side(Face::West))) {
                painter.lay(spot, TORCH);
            }
        }

        if painter.random.below(100) == 0 {
            cart(painter, [2, 0, z - 1]);
        }

        if painter.random.below(100) == 0 {
            cart(painter, [0, 0, z + 1]);
        }

        if spiders && !nested {
            let spot = [1, 0, z - 1 + painter.random.below(3)];
            nested = painter.reaches(painter.at(spot));
            painter.spawner(spot, "CaveSpider");
        }
    }

    floor(painter, 3, length);
    if rails {
        track(painter, length);
    }
}

fn track(painter: &mut Painter, length: i32) {
    for z in 0..length {
        if !is_full(painter.block([1, -1, z])) || painter.random.float() >= 0.7 {
            continue;
        }

        let linked = painter.block([1, 0, z - 1]).is_rail();
        painter.lay([1, 0, z], RAIL);
        if linked {
            painter.set([1, 0, z - 1], RAIL);
            painter.set([1, 0, z], RAIL);
        }
    }
}

fn crossing(painter: &mut Painter, tall: bool) {
    let top = painter.room.high.y - painter.room.low.y;
    let levels: &[(i32, i32)] = [&[(0, 2)][..], &[(0, 2), (4, 6)][..]][tall as usize];
    for (low, high) in levels {
        painter.clear([1, *low, 0], [3, *high, 4]);
        painter.clear([0, *low, 1], [4, *high, 3]);
    }

    painter.clear([1, 3.min(top), 1], [3, 3.min(top), 3]);
    for (x, z) in [(1, 1), (1, 3), (3, 1), (3, 3)] {
        painter.fill([x, 0, z], [x, top, z], PLANKS);
    }

    floor(painter, 5, 5);
}

fn stairs(painter: &mut Painter) {
    painter.clear([0, 5, 0], [2, 7, 1]);
    painter.clear([0, 0, 7], [2, 2, 8]);
    for step in 0..5 {
        painter.clear([0, 5 - step - (step < 4) as i32, 2 + step], [2, 7 - step, 2 + step]);
    }
}

fn hall(painter: &mut Painter, doors: &[Bounds]) {
    let (low, high) = (painter.room.low, painter.room.high);
    let [wide, tall, deep] = [high.x - low.x, high.y - low.y, high.z - low.z];
    painter.replace([0, 0, 0], [wide, 0, deep], |_, _| BlockState::new(blocks::DIRT, 0));
    painter.clear([0, 1, 0], [wide, 3.min(tall), deep]);
    for door in doors {
        let from = [door.low.x - low.x, door.high.y - 2 - low.y, door.low.z - low.z];
        painter.clear(from, [door.high.x - low.x, door.high.y - low.y, door.high.z - low.z]);
    }

    let [width, height, length] = [wide + 1, tall - 3, deep + 1].map(|side| side as f32);
    for spot in cells([0, 4, 0], [wide, tall, deep]) {
        let up = (spot[1] - 4) as f32 / height;
        let across = (spot[0] as f32 - width / 2.0) / (width * 0.5);
        let along = (spot[2] as f32 - length / 2.0) / (length * 0.5);
        if across * across + up * up + along * along <= 1.05 {
            painter.set(spot, AIR);
        }
    }
}

pub fn part(room: Room) -> Part {
    let Room {
        kind, bounds, facing, ..
    } = room;
    let facing = match kind {
        Kind::Crossing { .. } | Kind::Hall { .. } => Face::South,
        _ => facing,
    };

    Part::new(bounds, facing, true, move |painter| match &kind {
        Kind::Hall { doors } => hall(painter, doors),
        Kind::Tunnel { rails, spiders } => tunnel(painter, *rails, *spiders),
        Kind::Crossing { tall } => crossing(painter, *tall),
        Kind::Stairs => stairs(painter),
    })
}
