use super::pieces::{Exit, sink};
use super::plan::{Bounds, Spot};
use crate::random::JavaRandom;
use crate::version::rules;
use crate::world::position::{BlockPos, ChunkPos, Face};

const WIDEST: i32 = 80;

#[derive(Clone, Debug)]
pub enum Kind {
    Hall { doors: Vec<Bounds> },
    Tunnel { rails: bool, spiders: bool },
    Crossing { tall: bool },
    Stairs,
}

pub struct Room {
    pub kind: Kind,
    #[cfg(test)]
    pub depth: i32,
    pub facing: Face,
    pub bounds: Bounds,
}

struct Builder<'a> {
    random: &'a mut JavaRandom,
    rooms: Vec<Room>,
}

fn at(x: i32, y: i32, z: i32, facing: Face) -> Exit {
    Exit {
        pos: BlockPos::new(x, y, z),
        facing,
    }
}

impl Builder<'_> {
    fn clear(&self, bounds: Bounds) -> Option<Bounds> {
        self.rooms.iter().all(|room| !room.bounds.overlaps(&bounds)).then_some(bounds)
    }

    fn try_room(&mut self, exit: &Exit) -> Option<(Kind, Bounds)> {
        let room = |shift: Spot, size: Spot| exit.room(shift, size);
        match self.random.below(100) {
            80.. => {
                let tall = self.random.below(4) == 0;
                let bounds = self.clear(room([-1, 0, 0], [5, [3, 7][tall as usize], 5]))?;

                Some((Kind::Crossing { tall }, bounds))
            }
            70.. => Some((Kind::Stairs, self.clear(room([0, -5, 0], [3, 8, 9]))?)),
            _ => {
                let longest = self.random.below(3) + 2;
                let bounds = (1..=longest).rev().find_map(|parts| self.clear(room([0, 0, 0], [3, 3, parts * 5])))?;
                let rails = self.random.below(3) == 0;
                let spiders = !rails && self.random.below(23) == 0;

                Some((Kind::Tunnel { rails, spiders }, bounds))
            }
        }
    }

    fn dig(&mut self, exit: Exit, depth: i32) -> Option<Bounds> {
        let middle = self.rooms[0].bounds.low;
        let far = (exit.pos.x - middle.x).abs().max((exit.pos.z - middle.z).abs()) > WIDEST;
        if depth > rules().rooms.deepest_mine || far {
            return None;
        }

        let (kind, bounds) = self.try_room(&exit)?;
        let grow = match &kind {
            Kind::Crossing { .. } => Self::grow_crossing,
            Kind::Stairs => Self::grow_stairs,
            _ => Self::grow_tunnel,
        };
        let (depth, facing) = (depth + 1, exit.facing);
        self.rooms.push(Room {
            kind,
            #[cfg(test)]
            depth,
            facing,
            bounds,
        });
        grow(self, bounds, facing, depth);

        Some(bounds)
    }

    fn grow_stairs(&mut self, bounds: Bounds, facing: Face, depth: i32) {
        self.dig(bounds.front(facing, 0, 0), depth);
    }

    fn grow_crossing(&mut self, bounds: Bounds, facing: Face, depth: i32) {
        let ways = match facing {
            Face::North => [Face::North, Face::West, Face::East],
            Face::South => [Face::South, Face::West, Face::East],
            Face::West => [Face::North, Face::South, Face::West],
            _ => [Face::North, Face::South, Face::East],
        };
        for way in ways {
            self.dig(bounds.front(way, 1, 0), depth);
        }

        if bounds.high.y - bounds.low.y < 3 {
            return;
        }

        for way in [Face::North, Face::West, Face::East, Face::South] {
            if self.random.bool() {
                self.dig(bounds.front(way, 1, 4), depth);
            }
        }
    }

    fn grow_tunnel(&mut self, bounds: Bounds, facing: Face, depth: i32) {
        let (low, high) = (bounds.low, bounds.high);
        let along_z = matches!(facing, Face::North | Face::South);
        let way = self.random.below(4);
        let y = low.y - 1 + self.random.below(3);
        let back = match facing {
            Face::South => high.z - 3,
            Face::East => high.x - 3,
            Face::North => low.z,
            _ => low.x,
        };
        let exit = match (way, along_z) {
            (0 | 1, _) => bounds.front(facing, 0, y - low.y),
            (2, true) => at(low.x - 1, y, back, Face::West),
            (2, false) => at(back, y, low.z - 1, Face::North),
            (_, true) => at(high.x + 1, y, back, Face::East),
            (_, false) => at(back, y, high.z + 1, Face::South),
        };
        self.dig(exit, depth);
        if depth >= rules().rooms.deepest_mine {
            return;
        }

        let (first, last) = [(low.x, high.x), (low.z, high.z)][along_z as usize];
        for spot in (first + 3..=last - 3).step_by(5) {
            let exit = match (self.random.below(5), along_z) {
                (0, true) => at(low.x - 1, low.y, spot, Face::West),
                (0, false) => at(spot, low.y, low.z - 1, Face::North),
                (1, true) => at(high.x + 1, low.y, spot, Face::East),
                (1, false) => at(spot, low.y, high.z + 1, Face::South),
                _ => continue,
            };
            self.dig(exit, depth + 1);
        }
    }

    fn open_hall(&mut self, bounds: Bounds, side: Face) {
        let (low, high) = (bounds.low, bounds.high);
        let headroom = (high.y - low.y - 3).max(1);
        let along_x = matches!(side, Face::North | Face::South);
        let width = [high.z - low.z, high.x - low.x][along_x as usize] + 1;
        let mut spot = 0;
        while spot < width {
            spot += self.random.below(width);
            if spot + 3 > width {
                return;
            }

            let up = self.random.below(headroom) + 1;
            if let Some(next) = self.dig(bounds.front(side, spot, up), 0) {
                let mut door = next;
                match side {
                    Face::North => (door.low.z, door.high.z) = (low.z, low.z + 1),
                    Face::South => (door.low.z, door.high.z) = (high.z - 1, high.z),
                    Face::West => (door.low.x, door.high.x) = (low.x, low.x + 1),
                    _ => (door.low.x, door.high.x) = (high.x - 1, high.x),
                }

                if let Kind::Hall { doors } = &mut self.rooms[0].kind {
                    doors.push(door);
                }
            }

            spot += 4;
        }
    }
}

pub fn rooms(seed: i64, pos: ChunkPos) -> Vec<Room> {
    let mut random = JavaRandom::for_chunk(seed, pos.x, pos.z);
    random.int();
    (rules().ground.starts_mine)(&mut random);
    random.below(80);

    let corner = BlockPos::new(pos.x * 16 + 2, 50, pos.z * 16 + 2);
    let (width, height, length) = (7 + random.below(6), 4 + random.below(6), 7 + random.below(6));
    let bounds = Bounds::between(corner, corner.offset(width, height, length));
    let mut builder = Builder {
        random: &mut random,
        rooms: vec![Room {
            kind: Kind::Hall { doors: Vec::new() },
            #[cfg(test)]
            depth: 0,
            facing: Face::Up,
            bounds,
        }],
    };
    for side in [Face::North, Face::South, Face::West, Face::East] {
        builder.open_hall(bounds, side);
    }

    let mut rooms = builder.rooms;
    let before = rooms[0].bounds.low.y;
    sink(rooms.iter_mut().map(|room| &mut room.bounds).collect(), &mut random);
    let fall = rooms[0].bounds.low.y - before;
    if let Kind::Hall { doors } = &mut rooms[0].kind {
        doors.iter_mut().for_each(|door| door.raise(fall));
    }

    rooms
}

#[cfg(test)]
mod tests {
    use super::super::real::{compare, row};
    use super::*;

    fn describe(room: &Room) -> String {
        let (name, extra) = match room.kind {
            Kind::Hall { .. } => ("MSRoom", String::new()),
            Kind::Tunnel { rails, spiders } => ("MSCorridor", format!(" {rails} {spiders}")),
            Kind::Crossing { .. } => ("MSCrossing", String::new()),
            Kind::Stairs => ("MSStairs", String::new()),
        };

        row(name, room.depth, None, &room.bounds) + &extra
    }

    #[test]
    #[ignore = "needs room lists from a 1.8 server"]
    fn rooms_match() {
        let ours = |seed: i64, pos: ChunkPos| rooms(seed, pos).iter().map(describe).collect();
        let real = |mut words: Vec<&str>, line: &str| {
            words[2] = "-";
            let flag = |name: &str| line.contains(&format!("{name}:1b"));
            let extra = match words[0] {
                "MSCorridor" => format!(" {} {}", flag("hr"), flag("sc")),
                _ => String::new(),
            };

            words.join(" ") + &extra
        };
        compare("mineshaft", ours, real);
    }
}
