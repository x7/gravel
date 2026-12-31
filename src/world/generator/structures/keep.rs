use super::pieces::{Exit, any_facing, sink};
use super::plan::{Bounds, Spot};
use crate::random::JavaRandom;
use crate::version::rules;
use crate::world::generator::biome::{self, shape_of};
use crate::world::generator::layers::Layers;
use crate::world::position::{BlockPos, ChunkPos, Face};

const DEEPEST: i32 = 50;
const WIDEST: i32 = 112;
const LOWEST: i32 = 10;

const COUNT: usize = 3;
const SEARCH: i32 = 112;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Door {
    Opening,
    Wood,
    Grates,
    Iron,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Stairwell { first: bool },
    Crossroads { exits: [bool; 4] },
    Turn,
    Steps,
    Straight { left: bool, right: bool },
    Filler { length: i32 },
    Chest,
    Junction { style: i32 },
    Prison,
    Library { tall: bool },
    Portal,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Choice {
    Straight,
    Prison,
    LeftTurn,
    RightTurn,
    Junction,
    Steps,
    Stairwell,
    Crossroads,
    Chest,
    Library,
    Portal,
}

pub struct Room {
    pub kind: Kind,
    pub door: Door,
    pub depth: i32,
    pub facing: Face,
    pub bounds: Bounds,
}

struct Share {
    choice: Choice,
    weight: i32,
    left: Option<i32>,
}

struct Builder<'a> {
    random: &'a mut JavaRandom,
    rooms: Vec<Room>,
    waiting: Vec<usize>,
    shares: Vec<Share>,
    forced: bool,
    last: Option<Choice>,
}

pub type Odds = (Choice, i32, i32);

pub const CHOICES: &[Odds] = &[
    (Choice::Straight, 40, 0),
    (Choice::Prison, 5, 5),
    (Choice::LeftTurn, 20, 0),
    (Choice::RightTurn, 20, 0),
    (Choice::Junction, 10, 6),
    (Choice::Steps, 5, 5),
    (Choice::Stairwell, 5, 5),
    (Choice::Crossroads, 5, 4),
    (Choice::Chest, 5, 4),
    (Choice::Library, 10, 2),
    (Choice::Portal, 20, 1),
];

pub const EARLY_CHOICES: &[Odds] = &[
    (Choice::Straight, 40, 0),
    (Choice::Prison, 5, 5),
    (Choice::LeftTurn, 20, 0),
    (Choice::RightTurn, 20, 0),
    (Choice::Junction, 10, 6),
    (Choice::Steps, 5, 10),
    (Choice::Stairwell, 5, 10),
    (Choice::Crossroads, 5, 4),
    (Choice::Library, 10, 1),
];

fn has_portal() -> bool {
    rules().rooms.keep_choices.iter().any(|(choice, ..)| *choice == Choice::Portal)
}

fn any_door(random: &mut JavaRandom) -> Door {
    [Door::Opening, Door::Opening, Door::Wood, Door::Grates, Door::Iron][random.below(5) as usize]
}

impl Choice {
    fn shape(self) -> (Spot, Spot) {
        match self {
            Choice::Straight | Choice::Chest => ([-1, -1, 0], [5, 5, 7]),
            Choice::Prison => ([-1, -1, 0], [9, 5, 11]),
            Choice::LeftTurn | Choice::RightTurn => ([-1, -1, 0], [5, 5, 5]),
            Choice::Junction => ([-4, -1, 0], [11, 7, 11]),
            Choice::Steps => ([-1, -7, 0], [5, 11, 8]),
            Choice::Stairwell => ([-1, -7, 0], [5, 11, 5]),
            Choice::Crossroads => ([-4, -3, 0], [10, 9, 11]),
            Choice::Library => ([-4, -1, 0], [14, 11, 15]),
            Choice::Portal => ([-4, -1, 0], [11, 8, 16]),
        }
    }

    fn furnish(self, tall: bool, random: &mut JavaRandom) -> Kind {
        match self {
            Choice::Straight => Kind::Straight {
                left: random.below(2) == 0,
                right: random.below(2) == 0,
            },
            Choice::Prison => Kind::Prison,
            Choice::LeftTurn | Choice::RightTurn => Kind::Turn,
            Choice::Junction => Kind::Junction { style: random.below(5) },
            Choice::Steps => Kind::Steps,
            Choice::Stairwell => Kind::Stairwell { first: false },
            Choice::Crossroads => Kind::Crossroads {
                exits: [
                    random.bool(),
                    random.bool(),
                    random.bool(),
                    (rules().rooms.fourth_way)(random),
                ],
            },
            Choice::Chest => Kind::Chest,
            Choice::Library => Kind::Library { tall },
            Choice::Portal => Kind::Portal,
        }
    }
}

impl Share {
    fn allowed(&self, depth: i32) -> bool {
        let deep = match self.choice {
            Choice::Library => depth > 4,
            Choice::Portal => depth > 5,
            _ => true,
        };

        deep && self.left != Some(0)
    }
}

impl Room {
    fn exits(&self) -> Vec<Exit> {
        let (bounds, facing) = (&self.bounds, self.facing);
        let flipped = matches!(facing, Face::West | Face::North) && rules().rooms.crossings_turn;
        match self.kind {
            Kind::Library { .. } | Kind::Portal | Kind::Filler { .. } => Vec::new(),
            Kind::Turn => match matches!(facing, Face::North | Face::East) {
                true => vec![bounds.low_side(facing, 1, 1)],
                false => vec![bounds.high_side(facing, 1, 1)],
            },
            Kind::Junction { .. } => vec![
                bounds.front(facing, 4, 1),
                bounds.low_side(facing, 1, 4),
                bounds.high_side(facing, 1, 4),
            ],
            Kind::Straight { left, right } => {
                let sides = [
                    left.then(|| bounds.low_side(facing, 1, 2)),
                    right.then(|| bounds.high_side(facing, 1, 2)),
                ];

                std::iter::once(bounds.front(facing, 1, 1)).chain(sides.into_iter().flatten()).collect()
            }
            Kind::Crossroads { exits } => {
                let [first, second] = [[3, 5], [5, 3]][flipped as usize];
                let sides = [
                    bounds.low_side(facing, first, 1),
                    bounds.low_side(facing, second, 7),
                    bounds.high_side(facing, first, 1),
                    bounds.high_side(facing, second, 7),
                ];
                let open = sides.into_iter().zip(exits).filter(|(_, open)| *open).map(|(exit, _)| exit);

                std::iter::once(bounds.front(facing, 5, 1)).chain(open).collect()
            }
            _ => vec![bounds.front(facing, 1, 1)],
        }
    }
}

impl Builder<'_> {
    fn is_free(&self, bounds: &Bounds) -> bool {
        self.rooms.iter().all(|room| !room.bounds.overlaps(bounds))
    }

    fn try_room(&mut self, choice: Choice, exit: &Exit, depth: i32) -> Option<Room> {
        let (shift, size) = choice.shape();
        let mut bounds = exit.room(shift, size);
        let fits = |bounds: &Bounds| bounds.low.y > LOWEST && self.is_free(bounds);
        let tall = fits(&bounds);
        if !tall && choice == Choice::Library {
            bounds = exit.room(shift, [size[0], 6, size[2]]);
        }

        if !fits(&bounds) {
            return None;
        }

        let door = match choice {
            Choice::Portal => Door::Opening,
            _ => any_door(self.random),
        };

        Some(Room {
            kind: choice.furnish(tall, self.random),
            door,
            depth,
            facing: exit.facing,
            bounds,
        })
    }

    fn filler(&self, exit: &Exit, depth: i32) -> Option<Room> {
        let hall = |length: i32| exit.room([-1, -1, 0], [5, 5, length]);
        let blocked = hall(4);
        let other = self.rooms.iter().find(|room| room.bounds.overlaps(&blocked))?;
        if other.bounds.low.y != blocked.low.y || blocked.low.y <= 1 {
            return None;
        }

        let length = (1..=3).rev().find(|length| !other.bounds.overlaps(&hall(length - 1)))?;

        Some(Room {
            kind: Kind::Filler { length },
            door: Door::Opening,
            depth,
            facing: exit.facing,
            bounds: hall(length),
        })
    }

    fn pick(&mut self, exit: &Exit, depth: i32) -> Option<Room> {
        if !self.shares.iter().any(|share| share.left.is_some_and(|left| left > 0)) {
            return None;
        }

        if std::mem::take(&mut self.forced) {
            let room = self.try_room(Choice::Crossroads, exit, depth);
            if room.is_some() {
                return room;
            }
        }

        let total = self.shares.iter().map(|share| share.weight).sum();
        for _ in 0..5 {
            let mut roll = self.random.below(total);
            let index = self.shares.iter().position(|share| {
                roll -= share.weight;
                roll < 0
            });
            let room = self.try_shares(index.unwrap(), exit, depth);
            if room.is_some() {
                return room;
            }
        }

        self.filler(exit, depth)
    }

    fn try_shares(&mut self, first: usize, exit: &Exit, depth: i32) -> Option<Room> {
        for index in first..self.shares.len() {
            let choice = self.shares[index].choice;
            if !self.shares[index].allowed(depth) || self.last == Some(choice) {
                return None;
            }

            if let Some(room) = self.try_room(choice, exit, depth) {
                self.spend(index);
                return Some(room);
            }
        }

        None
    }

    fn spend(&mut self, index: usize) {
        let share = &mut self.shares[index];
        self.last = Some(share.choice);
        share.left = share.left.map(|left| left - 1);
        if share.left == Some(0) {
            self.shares.remove(index);
        }
    }

    fn extend(&mut self, index: usize) {
        let depth = self.rooms[index].depth;
        let middle = self.rooms[0].bounds.low;
        for exit in self.rooms[index].exits() {
            let far = (exit.pos.x - middle.x).abs().max((exit.pos.z - middle.z).abs()) > WIDEST;
            if depth > DEEPEST || far {
                continue;
            }

            if let Some(room) = self.pick(&exit, depth + 1) {
                self.waiting.push(self.rooms.len());
                self.rooms.push(room);
            }
        }
    }
}

fn attempt(pos: ChunkPos, random: &mut JavaRandom) -> Vec<Room> {
    let shares = rules().rooms.keep_choices.iter().map(|(choice, weight, limit)| Share {
        choice: *choice,
        weight: *weight,
        left: (*limit > 0).then_some(*limit),
    });
    let corner = BlockPos::new(pos.x * 16 + 2, 64, pos.z * 16 + 2);
    let first = Room {
        kind: Kind::Stairwell { first: true },
        door: Door::Opening,
        depth: 0,
        facing: any_facing(random),
        bounds: Bounds::between(corner, corner.offset(4, 10, 4)),
    };
    let mut builder = Builder {
        random,
        rooms: vec![first],
        waiting: Vec::new(),
        shares: shares.collect(),
        forced: has_portal(),
        last: None,
    };
    builder.extend(0);
    while !builder.waiting.is_empty() {
        let index = builder.random.below(builder.waiting.len() as i32) as usize;
        let next = builder.waiting.remove(index);
        builder.extend(next);
    }

    let mut rooms = builder.rooms;
    sink(rooms.iter_mut().map(|room| &mut room.bounds).collect(), random);

    rooms
}

pub fn rooms(seed: i64, pos: ChunkPos) -> Vec<Room> {
    let mut random = JavaRandom::for_chunk(seed, pos.x, pos.z);
    random.int();
    loop {
        let rooms = attempt(pos, &mut random);
        if !has_portal() || rooms.iter().any(|room| room.kind == Kind::Portal) {
            return rooms;
        }
    }
}

fn hides_keep(biome: u8) -> bool {
    let bare = matches!(biome, biome::PLAINS | biome::MUSHROOM_ISLAND | biome::TAIGA_HILLS | biome::BEACH);
    let bare = bare || biome == biome::TAIGA && !rules().ground.has_cold_zones;

    match rules().ground.classic {
        true => biome == biome::SWAMP || shape_of(biome).height > 0.0 && !bare,
        false => shape_of(biome).height > 0.0,
    }
}

pub fn chunks(seed: i64) -> [ChunkPos; COUNT] {
    let layers = Layers::new(seed);
    let mut random = JavaRandom::new(seed);
    let mut angle = random.double() * std::f64::consts::PI * 2.0;

    std::array::from_fn(|_| {
        let distance = (1.25 + random.double()) * 32.0;
        let spot = ChunkPos::new((angle.cos() * distance).round() as i32, (angle.sin() * distance).round() as i32);
        angle += std::f64::consts::PI * 2.0 / COUNT as f64;

        let middle = (spot.x * 16 + 8, spot.z * 16 + 8);
        let found = layers.pick(middle, SEARCH, &mut random, hides_keep);

        found.map_or(spot, |(x, z)| ChunkPos::new(x >> 4, z >> 4))
    })
}

pub fn nearest(seed: i64, from: BlockPos) -> BlockPos {
    let middles = chunks(seed).map(|chunk| BlockPos::new(chunk.x * 16 + 8, 32, chunk.z * 16 + 8));
    let gap = |pos: &BlockPos| {
        let (x, z) = ((pos.x - from.x) as i64, (pos.z - from.z) as i64);
        x * x + z * z
    };

    middles.into_iter().min_by_key(gap).unwrap()
}

#[cfg(test)]
mod tests {
    use super::super::real::{compare, row};
    use super::*;

    fn name(room: &Room) -> &'static str {
        match room.kind {
            Kind::Stairwell { first: true } => "SHStart",
            Kind::Stairwell { .. } => "SHSD",
            Kind::Crossroads { .. } => "SH5C",
            Kind::Turn => "SHLT",
            Kind::Steps => "SHSSD",
            Kind::Straight { .. } => "SHS",
            Kind::Filler { .. } => "SHFC",
            Kind::Chest => "SHCC",
            Kind::Junction { .. } => "SHRC",
            Kind::Prison => "SHPH",
            Kind::Library { .. } => "SHLi",
            Kind::Portal => "SHPR",
        }
    }

    #[test]
    #[ignore = "needs room lists from a 1.8 server"]
    fn rooms_match() {
        let ours = |seed: i64, pos: ChunkPos| {
            let rooms = rooms(seed, pos);
            rooms.iter().map(|room| row(name(room), room.depth, Some(room.facing), &room.bounds)).collect()
        };
        compare("stronghold", ours, |words, _| words.join(" "));
    }

    #[test]
    fn a_stronghold_always_has_one_portal() {
        let expected = has_portal() as usize;
        for seed in 0..60 {
            let rooms = rooms(seed, ChunkPos::new(40, 40));
            let portals = rooms.iter().filter(|room| room.kind == Kind::Portal).count();
            assert_eq!(portals, expected, "seed {seed}");
        }
    }
}
