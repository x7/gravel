use super::noise::{Lattice, Perlin};
use super::surface::SEA_LEVEL;
use crate::data::blocks::{self, BlockState};
use crate::random::JavaRandom;
use crate::version::rules;
use crate::world::chunk::Chunk;

pub type Coat = [BlockState; 2];

pub struct Shores {
    patches: Perlin,
    thickness: Perlin,
}

pub struct Crust {
    pub rock: BlockState,
    pub sea: BlockState,
    pub gravel_above: f64,
    pub roofed: bool,
}

pub struct Beach {
    pub sandy: bool,
    pub stony: bool,
}

impl Shores {
    pub fn new(random: &mut JavaRandom) -> Self {
        Shores {
            patches: Perlin::new(random, 4),
            thickness: Perlin::new(random, 4),
        }
    }

    pub fn paint(
        &self,
        chunk: &mut Chunk,
        random: &mut JavaRandom,
        crust: &Crust,
        coats: impl Fn(usize, Beach) -> [Coat; 2],
    ) {
        let (left, back) = (chunk.pos.x * 16, chunk.pos.z * 16);
        let sheet = |scale: f64| Lattice {
            start: [left, back, 0],
            size: [16, 16, 1],
            scale: [scale; 3],
        };
        let ground = &rules().ground;
        let (first, last) = match ground.turned_shores {
            true => (back, left),
            false => (left, back),
        };
        let sand = self.patches.sample(sheet(0.03125));
        let gravel = self.patches.sample(Lattice {
            start: [first, 109, last],
            size: [16, 1, 16],
            scale: [0.03125, 1.0, 0.03125],
        });
        let thickness = self.thickness.sample(sheet(0.0625));
        for spot in 0..256 {
            let (inner, outer) = (spot & 15, spot >> 4);
            let idx = inner * 16 + outer;
            let beach = Beach {
                sandy: sand[idx] + random.double() * 0.2 > 0.0,
                stony: gravel[idx] + random.double() * 0.2 > crust.gravel_above,
            };
            let depth = (thickness[idx] / 3.0 + 3.0 + random.double() * 0.25) as i32;
            let column = [(inner, outer), (outer, inner)][ground.turned_shores as usize];
            paint_column(chunk, column, depth, crust, coats(spot, beach), random);
        }
    }
}

fn paint_column(
    chunk: &mut Chunk,
    (x, z): (usize, usize),
    thickness: i32,
    crust: &Crust,
    [usual, shore]: [Coat; 2],
    random: &mut JavaRandom,
) {
    let [mut top, mut filler] = usual;
    let mut depth = -1;
    for y in (0..128).rev() {
        if crust.roofed && y >= 127 - random.below(5) || y <= random.below(5) {
            chunk.set_block(x, y, z, BlockState::new(blocks::BEDROCK, 0));
            continue;
        }

        let block = chunk.block(x, y, z);
        if block != crust.rock || depth == 0 {
            depth = [depth, -1][block.is_air() as usize];
            continue;
        }

        if depth > 0 {
            depth -= 1;
            chunk.set_block(x, y, z, filler);
            if depth == 0 && filler.id() == blocks::SAND && !rules().ground.sand_never_hardens {
                depth = random.below(4);
                filler = BlockState::new(blocks::SANDSTONE, 0);
            }

            continue;
        }

        if thickness <= 0 {
            [top, filler] = [BlockState::AIR, crust.rock];
        }

        if thickness > 0 && (SEA_LEVEL - 3..=SEA_LEVEL + 2).contains(&y) {
            [top, filler] = shore;
        }

        if y <= SEA_LEVEL && top.is_air() {
            top = crust.sea;
        }

        depth = thickness;
        chunk.set_block(x, y, z, [filler, top][(y >= SEA_LEVEL) as usize]);
    }
}
