use super::pieces::{Exit, any_facing};
use super::plan::{Bounds, Spot};
use crate::random::JavaRandom;
use crate::version::rules;
use crate::world::position::{BlockPos, ChunkPos, Face};

const DEEPEST: i32 = 30;
const WIDEST: i32 = 112;
const LOWEST: i32 = 48;
const HIGHEST: i32 = 70;
const NO_CHEST: i32 = 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Bridge,
    Crossing,
    Gate,
    Stairwell,
    Throne,
    Entrance,
    Hall,
    HallCrossing,
    RightTurn,
    LeftTurn,
    HallStairs,
    Balcony,
    Garden,
    End,
}

struct Shape {
    kind: Kind,
    shift: Spot,
    size: Spot,
    weight: i32,
    limit: usize,
    repeats: bool,
}

#[derive(Clone, Copy)]
enum Way {
    Bridge,
    Hall,
    Either,
}

pub struct Room {
    pub kind: Kind,
    pub depth: i32,
    pub facing: Face,
    pub bounds: Bounds,
    pub roll: i32,
}

struct Builder<'a> {
    random: &'a mut JavaRandom,
    rooms: Vec<Room>,
    waiting: Vec<usize>,
    last: Option<Kind>,
}

const fn shape(kind: Kind, shift: Spot, size: Spot, weight: i32, limit: usize, repeats: bool) -> Shape {
    Shape {
        kind,
        shift,
        size,
        weight,
        limit,
        repeats,
    }
}

const BRIDGES: [Shape; 6] = [
    shape(Kind::Bridge, [-1, -3, 0], [5, 10, 19], 30, 0, true),
    shape(Kind::Crossing, [-8, -3, 0], [19, 10, 19], 10, 4, false),
    shape(Kind::Gate, [-2, 0, 0], [7, 9, 7], 10, 4, false),
    shape(Kind::Stairwell, [-2, 0, 0], [7, 11, 7], 10, 3, false),
    shape(Kind::Throne, [-2, 0, 0], [7, 8, 9], 5, 2, false),
    shape(Kind::Entrance, [-5, -3, 0], [13, 14, 13], 5, 1, false),
];
const HALLS: [Shape; 7] = [
    shape(Kind::Hall, [-1, 0, 0], [5, 7, 5], 25, 0, true),
    shape(Kind::HallCrossing, [-1, 0, 0], [5, 7, 5], 15, 5, false),
    shape(Kind::RightTurn, [-1, 0, 0], [5, 7, 5], 5, 10, false),
    shape(Kind::LeftTurn, [-1, 0, 0], [5, 7, 5], 5, 10, false),
    shape(Kind::HallStairs, [-1, -7, 0], [5, 14, 10], 10, 3, true),
    shape(Kind::Balcony, [-3, 0, 0], [9, 7, 9], 7, 2, false),
    shape(Kind::Garden, [-5, -3, 0], [13, 14, 13], 5, 2, false),
];
const END: Shape = shape(Kind::End, [-1, -3, 0], [5, 10, 8], 0, 0, false);

impl Room {
    fn exits(&self) -> Vec<(Exit, Way)> {
        let (bounds, facing) = (&self.bounds, self.facing);
        let ways = |along: i32, up: i32| {
            [
                bounds.front(facing, along, up),
                bounds.low_side(facing, up, along),
                bounds.high_side(facing, up, along),
            ]
        };
        let [front, left, right] = ways(1, 0);
        match self.kind {
            Kind::Bridge => vec![(bounds.front(facing, 1, 3), Way::Bridge)],
            Kind::Crossing => ways(8, 3).map(|exit| (exit, Way::Bridge)).into(),
            Kind::Gate => ways(2, 0).map(|exit| (exit, Way::Bridge)).into(),
            Kind::Stairwell => vec![(bounds.high_side(facing, 6, 2), Way::Bridge)],
            Kind::Entrance => vec![(bounds.front(facing, 5, 3), Way::Hall)],
            Kind::Hall | Kind::HallStairs => vec![(front, Way::Hall)],
            Kind::HallCrossing => vec![(front, Way::Hall), (left, Way::Hall), (right, Way::Hall)],
            Kind::RightTurn => vec![(right, Way::Hall)],
            Kind::LeftTurn => vec![(left, Way::Hall)],
            Kind::Garden => vec![
                (bounds.front(facing, 5, 3), Way::Hall),
                (bounds.front(facing, 5, 11), Way::Hall),
            ],
            Kind::Balcony => {
                let along = [1, 5][matches!(facing, Face::North | Face::West) as usize];
                let [_, left, right] = ways(along, 0);

                vec![(left, Way::Either), (right, Way::Either)]
            }
            Kind::Throne | Kind::End => Vec::new(),
        }
    }
}

impl Builder<'_> {
    fn left(&self, shape: &Shape) -> bool {
        shape.limit == 0 || self.rooms.iter().skip(1).filter(|room| room.kind == shape.kind).count() < shape.limit
    }

    fn try_room(&mut self, shape: &Shape, exit: &Exit, depth: i32) -> Option<Room> {
        let bounds = exit.room(shape.shift, shape.size);
        if bounds.low.y <= 10 || self.rooms.iter().any(|room| room.bounds.overlaps(&bounds)) {
            return None;
        }

        let roll = match shape.kind {
            Kind::RightTurn | Kind::LeftTurn if rules().rooms.fortress_chests => self.random.below(3),
            Kind::RightTurn | Kind::LeftTurn => NO_CHEST,
            Kind::End => self.random.int(),
            _ => 0,
        };

        Some(Room {
            kind: shape.kind,
            depth,
            facing: exit.facing,
            bounds,
            roll,
        })
    }

    fn pick(&mut self, exit: &Exit, inside: bool, depth: i32) -> Option<Room> {
        let shapes: &[Shape] = match inside {
            true => &HALLS,
            false => &BRIDGES,
        };
        let shapes: Vec<&Shape> = shapes.iter().filter(|shape| self.left(shape)).collect();
        let total: i32 = shapes.iter().map(|shape| shape.weight).sum();
        if depth > DEEPEST || shapes.iter().all(|shape| shape.limit == 0) {
            return self.try_room(&END, exit, depth);
        }

        for _ in 0..5 {
            let mut roll = self.random.below(total);
            let first = shapes.iter().position(|shape| {
                roll -= shape.weight;
                roll < 0
            });
            for shape in &shapes[first.unwrap()..] {
                if self.last == Some(shape.kind) && !shape.repeats {
                    break;
                }

                if let Some(room) = self.try_room(shape, exit, depth) {
                    self.last = Some(shape.kind);
                    return Some(room);
                }
            }
        }

        self.try_room(&END, exit, depth)
    }

    fn extend(&mut self, index: usize) {
        let depth = self.rooms[index].depth + 1;
        let middle = self.rooms[0].bounds.low;
        for (exit, way) in self.rooms[index].exits() {
            let inside = match way {
                Way::Bridge => false,
                Way::Hall => true,
                Way::Either => self.random.below(8) > 0,
            };
            if (exit.pos.x - middle.x).abs().max((exit.pos.z - middle.z).abs()) > WIDEST {
                self.try_room(&END, &exit, depth);
                continue;
            }

            if let Some(room) = self.pick(&exit, inside, depth) {
                self.waiting.push(self.rooms.len());
                self.rooms.push(room);
            }
        }
    }
}

pub fn rooms(pos: ChunkPos, random: &mut JavaRandom) -> Vec<Room> {
    let corner = BlockPos::new(pos.x * 16 + 2, 64, pos.z * 16 + 2);
    let first = Room {
        kind: Kind::Crossing,
        depth: 0,
        facing: any_facing(random),
        bounds: Bounds::between(corner, corner.offset(18, 9, 18)),
        roll: 0,
    };
    let mut builder = Builder {
        random,
        rooms: vec![first],
        waiting: Vec::new(),
        last: None,
    };
    builder.extend(0);
    while !builder.waiting.is_empty() {
        let index = builder.random.below(builder.waiting.len() as i32) as usize;
        let next = builder.waiting.remove(index);
        builder.extend(next);
    }

    let mut rooms = builder.rooms;
    let low = rooms.iter().map(|room| room.bounds.low.y).min().unwrap();
    let high = rooms.iter().map(|room| room.bounds.high.y).max().unwrap();
    let space = HIGHEST - LOWEST - (high - low);
    let floor = LOWEST + random.below(space.max(1)) * (space > 1) as i32;
    rooms.iter_mut().for_each(|room| room.bounds.raise(floor - low));

    rooms
}

pub fn start(seed: i64, pos: ChunkPos) -> JavaRandom {
    let mut random = JavaRandom::new(((pos.x >> 4) ^ (pos.z >> 4) << 4) as i64 ^ seed);
    random.int();
    random.below(3);
    random.below(8);
    random.below(8);

    random
}

#[cfg(test)]
mod tests {
    use super::super::real::{compare, row};
    use super::*;

    fn name(index: usize, room: &Room) -> &'static str {
        match room.kind {
            _ if index == 0 => "NeStart",
            Kind::Bridge => "NeBS",
            Kind::Crossing => "NeBCr",
            Kind::Gate => "NeRC",
            Kind::Stairwell => "NeSR",
            Kind::Throne => "NeMT",
            Kind::Entrance => "NeCE",
            Kind::Hall => "NeSC",
            Kind::HallCrossing => "NeSCSC",
            Kind::RightTurn => "NeSCRT",
            Kind::LeftTurn => "NeSCLT",
            Kind::HallStairs => "NeCCS",
            Kind::Balcony => "NeCTB",
            Kind::Garden => "NeCSR",
            Kind::End => "NeBEF",
        }
    }

    #[test]
    #[ignore = "needs room lists from a 1.8 server"]
    fn rooms_match() {
        let ours = |seed: i64, pos: ChunkPos| {
            let rooms = rooms(pos, &mut start(seed, pos));
            let rows = rooms.iter().enumerate();
            rows.map(|(index, room)| row(name(index, room), room.depth, Some(room.facing), &room.bounds))
                .collect()
        };
        compare("fortress", ours, |words, _| words.join(" "));
    }
}
