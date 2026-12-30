use super::pieces::{Exit, any_facing};
use super::plan::{Bounds, Spot};
use crate::random::JavaRandom;
use crate::world::position::{BlockPos, ChunkPos, Face};

const SIDE: i32 = 58;
const FLOOR: i32 = 39;
const WIDTH: usize = 5;
const LEVEL: usize = WIDTH * WIDTH;
const SPECIAL: usize = LEVEL * 3;
const ROOF: usize = SPECIAL + 2;
const TRIES: i32 = 5;

pub const DOWN: usize = 0;
pub const UP: usize = 1;
pub const NORTH: usize = 2;
pub const SOUTH: usize = 3;
pub const WEST: usize = 4;
pub const EAST: usize = 5;
const OPPOSITE: [usize; 6] = [UP, DOWN, SOUTH, NORTH, EAST, WEST];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Entry,
    Core,
    WideTall,
    LongTall,
    Long,
    Wide,
    Tall,
    Attic,
    Simple(i32),
    Wing(i32),
    Penthouse,
}

#[derive(Clone, Default)]
struct Cell {
    links: [Option<usize>; 6],
    open: [bool; 6],
    claimed: bool,
    scanned: i32,
}

pub struct Room {
    pub kind: Kind,
    pub corner: Spot,
    pub doors: Vec<[bool; 6]>,
    pub linked_up: Vec<bool>,
}

pub struct Monument {
    pub bounds: Bounds,
    pub facing: Face,
    pub rooms: Vec<Room>,
}

struct Maze {
    cells: Vec<Option<Cell>>,
    source: usize,
}

fn index(x: usize, y: usize, z: usize) -> usize {
    y * LEVEL + z * WIDTH + x
}

impl Maze {
    fn new() -> Self {
        let ground = (0..2).flat_map(|y| (0..5).flat_map(move |x| (0..4).map(move |z| index(x, y, z))));
        let top = (1..4).flat_map(|x| (0..2).map(move |z| index(x, 2, z)));
        let mut cells = vec![None; SPECIAL + 3];
        for spot in ground.chain(top).chain(SPECIAL..=ROOF) {
            cells[spot] = Some(Cell::default());
        }

        let mut maze = Maze {
            cells,
            source: index(2, 0, 0),
        };
        for spot in 0..SPECIAL {
            let (x, z) = (spot % WIDTH, spot / WIDTH % WIDTH);
            let steps = [(x < 4, 1, EAST), (z < 4, WIDTH, NORTH), (spot < LEVEL * 2, LEVEL, UP)];
            for (_, step, side) in steps.into_iter().filter(|step| step.0) {
                maze.link(spot, side, spot + step);
            }
        }

        maze.link(index(2, 2, 0), UP, ROOF);
        maze.link(index(0, 1, 0), SOUTH, SPECIAL);
        maze.link(index(4, 1, 0), SOUTH, SPECIAL + 1);

        maze
    }

    fn cell(&mut self, spot: usize) -> &mut Cell {
        self.cells[spot].as_mut().unwrap()
    }

    fn link(&mut self, spot: usize, side: usize, other: usize) {
        if self.cells[spot].is_none() || self.cells[other].is_none() {
            return;
        }

        for (from, side, to) in [(spot, side, other), (other, OPPOSITE[side], spot)] {
            let cell = self.cell(from);
            cell.links[side] = Some(to);
            cell.open[side] = true;
        }
    }

    fn next(&self, spot: usize, side: usize) -> usize {
        self.cells[spot].as_ref().unwrap().links[side].unwrap()
    }

    fn is_open(&self, spot: usize, side: usize) -> bool {
        self.cells[spot].as_ref().unwrap().open[side]
    }

    fn is_free(&self, spot: usize, side: usize) -> bool {
        self.is_open(spot, side) && !self.cells[self.next(spot, side)].as_ref().unwrap().claimed
    }

    fn reaches_door(&mut self, spot: usize, scan: i32) -> bool {
        if spot == self.source {
            return true;
        }

        self.cell(spot).scanned = scan;

        (0..6).any(|side| {
            self.is_open(spot, side) && {
                let next = self.next(spot, side);
                self.cell(next).scanned != scan && self.reaches_door(next, scan)
            }
        })
    }

    fn toggle(&mut self, spot: usize, side: usize, open: bool) {
        let other = self.next(spot, side);
        self.cell(spot).open[side] = open;
        self.cell(other).open[OPPOSITE[side]] = open;
    }

    fn close_walls(&mut self, list: &[usize], random: &mut JavaRandom) {
        let mut scan = 1;
        for spot in list {
            let mut closed = 0;
            for _ in 0..TRIES {
                closed += self.close_wall(*spot, &mut scan, random) as i32;
                if closed == 2 {
                    break;
                }
            }
        }
    }

    fn close_wall(&mut self, spot: usize, scan: &mut i32, random: &mut JavaRandom) -> bool {
        let side = random.below(6) as usize;
        if !self.is_open(spot, side) {
            return false;
        }

        let other = self.next(spot, side);
        self.toggle(spot, side, false);
        let connected = [spot, other].into_iter().all(|end| {
            *scan += 1;
            self.reaches_door(end, *scan - 1)
        });
        if !connected {
            self.toggle(spot, side, true);
        }

        connected
    }

    fn claim(&mut self, spot: usize, sides: &[usize]) -> Vec<usize> {
        let mut spots = vec![spot];
        for side in sides {
            let more: Vec<usize> = spots.iter().map(|spot| self.next(*spot, *side)).collect();
            spots.extend(more);
        }

        spots.iter().for_each(|spot| self.cell(*spot).claimed = true);

        spots
    }

    fn kind(&self, spot: usize, random: &mut JavaRandom) -> (Kind, &'static [usize]) {
        let pair =
            |side: usize| self.is_free(spot, side) && self.is_free(spot, UP) && self.is_free(self.next(spot, side), UP);
        let choices: [(bool, Kind, &'static [usize]); 5] = [
            (pair(EAST), Kind::WideTall, &[EAST, UP]),
            (pair(NORTH), Kind::LongTall, &[NORTH, UP]),
            (self.is_free(spot, NORTH), Kind::Long, &[NORTH]),
            (self.is_free(spot, EAST), Kind::Wide, &[EAST]),
            (self.is_free(spot, UP), Kind::Tall, &[UP]),
        ];
        if let Some((_, kind, sides)) = choices.into_iter().find(|choice| choice.0) {
            return (kind, sides);
        }

        match (1..6).any(|side| self.is_open(spot, side)) {
            true => (Kind::Simple(random.below(3)), &[]),
            false => (Kind::Attic, &[]),
        }
    }

    fn room(&mut self, spot: usize, kind: Kind, sides: &[usize]) -> Room {
        let spots = self.claim(spot, sides);
        let (x, y, z) = (spot % WIDTH, spot / LEVEL, spot / WIDTH % WIDTH);

        Room {
            kind,
            corner: [9 + x as i32 * 8, y as i32 * 4, 22 + z as i32 * 8],
            doors: spots.iter().map(|spot| self.cell(*spot).open).collect(),
            linked_up: spots.iter().map(|spot| self.cell(*spot).links[UP].is_some()).collect(),
        }
    }
}

fn rooms(random: &mut JavaRandom) -> Vec<Room> {
    let mut maze = Maze::new();
    let core = index(random.below(4) as usize, 0, 2);
    let mut list: Vec<usize> = (0..SPECIAL).filter(|spot| maze.cells[*spot].is_some()).collect();
    maze.claim(core, &[EAST, NORTH, UP]);
    for last in (1..list.len()).rev() {
        list.swap(last, random.below(last as i32 + 1) as usize);
    }

    maze.close_walls(&list, random);
    (SPECIAL..=ROOF).for_each(|spot| maze.cell(spot).claimed = true);
    let source = maze.source;
    let mut ret = vec![
        maze.room(source, Kind::Entry, &[]),
        maze.room(core, Kind::Core, &[EAST, NORTH, UP]),
    ];
    for spot in list {
        if maze.cell(spot).claimed {
            continue;
        }

        let (kind, sides) = maze.kind(spot, random);
        ret.push(maze.room(spot, kind, sides));
    }

    let design = random.int();
    let special = |kind: Kind, corner: Spot| Room {
        kind,
        corner,
        doors: Vec::new(),
        linked_up: Vec::new(),
    };
    ret.push(special(Kind::Wing(design & 1), [1, 1, 1]));
    ret.push(special(Kind::Wing(design.wrapping_add(1) & 1), [34, 1, 1]));
    ret.push(special(Kind::Penthouse, [22, 13, 22]));

    ret
}

pub fn place(seed: i64, pos: ChunkPos) -> Monument {
    let mut random = JavaRandom::for_chunk(seed, pos.x, pos.z);
    let facing = any_facing(&mut random);
    let low = BlockPos::new(pos.x * 16 + 8 - SIDE / 2, FLOOR, pos.z * 16 + 8 - SIDE / 2);
    let corner = Exit {
        pos: low,
        facing: Face::South,
    };

    Monument {
        bounds: corner.room([0, 0, 0], [SIDE, 23, SIDE]),
        facing,
        rooms: rooms(&mut random),
    }
}
