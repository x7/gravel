use super::plan::{Bounds, Spot};
use crate::random::JavaRandom;
use crate::world::position::{BlockPos, Face};

const SEA_LEVEL: i32 = 63;
const COMPASS: [Face; 4] = [Face::North, Face::East, Face::South, Face::West];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Exit {
    pub pos: BlockPos,
    pub facing: Face,
}

pub fn any_facing(random: &mut JavaRandom) -> Face {
    COMPASS[random.below(4) as usize]
}

pub fn sink(mut rooms: Vec<&mut Bounds>, random: &mut JavaRandom) {
    let low = rooms.iter().map(|room| room.low.y).min().unwrap();
    let high = rooms.iter().map(|room| room.high.y).max().unwrap();
    let ceiling = SEA_LEVEL - 10;
    let mut top = high - low + 2;
    if top < ceiling {
        top += random.below(ceiling - top);
    }

    rooms.iter_mut().for_each(|room| room.raise(top - high));
}

impl Exit {
    pub fn room(&self, shift: Spot, size: Spot) -> Bounds {
        let [width, height, length] = size;
        let [left, up, near] = shift;
        let (right, far) = (left + width - 1, near + length - 1);
        let (first, second) = match self.facing {
            Face::North => ([left, near - length + 1], [right, near]),
            Face::West => ([near - length + 1, left], [near, right]),
            Face::East => ([near, left], [far, right]),
            _ => ([left, near], [right, far]),
        };

        Bounds {
            low: self.pos.offset(first[0], up, first[1]),
            high: self.pos.offset(second[0], up + height - 1, second[1]),
        }
    }
}

impl Bounds {
    pub fn front(&self, facing: Face, side: i32, up: i32) -> Exit {
        let y = self.low.y + up;
        let pos = match facing {
            Face::North => BlockPos::new(self.low.x + side, y, self.low.z - 1),
            Face::West => BlockPos::new(self.low.x - 1, y, self.low.z + side),
            Face::East => BlockPos::new(self.high.x + 1, y, self.low.z + side),
            _ => BlockPos::new(self.low.x + side, y, self.high.z + 1),
        };

        Exit { pos, facing }
    }

    pub fn low_side(&self, facing: Face, up: i32, along: i32) -> Exit {
        let side = [Face::North, Face::West][matches!(facing, Face::North | Face::South) as usize];

        self.front(side, along, up)
    }

    pub fn high_side(&self, facing: Face, up: i32, along: i32) -> Exit {
        let side = [Face::South, Face::East][matches!(facing, Face::North | Face::South) as usize];

        self.front(side, along, up)
    }

    pub fn raise(&mut self, by: i32) {
        self.low.y += by;
        self.high.y += by;
    }
}
