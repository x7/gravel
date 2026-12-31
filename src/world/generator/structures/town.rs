use super::Site;
use super::pieces::{Exit, any_facing};
use super::plan::{Bounds, Spot};
use crate::random::JavaRandom;
use crate::version::rules;
use crate::world::generator::biome;
use crate::world::position::{BlockPos, ChunkPos, Face};

const BIOMES: [u8; 3] = [biome::PLAINS, biome::DESERT, biome::SAVANNA];
const FEWEST: usize = 2;
const DEEPEST_ROAD: i32 = 3;
const DEEPEST_HOUSE: i32 = 50;
const WIDEST: i32 = 112;
const WHEAT: i32 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Well,
    Road,
    Cottage,
    Church,
    Library,
    Hut,
    Butcher,
    WideFarm,
    Farm,
    Smithy,
    Longhouse,
    Lamp,
}

pub struct Building {
    pub kind: Kind,
    pub depth: i32,
    pub facing: Face,
    pub bounds: Bounds,
    pub rolls: Vec<i32>,
}

struct Share {
    kind: Kind,
    weight: i32,
    left: i32,
}

struct Builder<'a> {
    random: &'a mut JavaRandom,
    site: &'a dyn Site,
    parts: Vec<Building>,
    roads: Vec<usize>,
    houses: Vec<usize>,
    shares: Vec<Share>,
    last: Option<Kind>,
}

const CHOICES: [(Kind, i32, i32, i32); 9] = [
    (Kind::Cottage, 4, 2, 4),
    (Kind::Church, 20, 0, 1),
    (Kind::Library, 20, 0, 2),
    (Kind::Hut, 3, 2, 5),
    (Kind::Butcher, 15, 0, 2),
    (Kind::WideFarm, 3, 1, 4),
    (Kind::Farm, 3, 2, 4),
    (Kind::Smithy, 15, 0, 1),
    (Kind::Longhouse, 8, 0, 3),
];

fn crops(beds: usize, random: &mut JavaRandom) -> Vec<i32> {
    match rules().ground.farms_mix_crops {
        true => (0..beds).map(|_| random.below(5)).collect(),
        false => vec![WHEAT; beds],
    }
}

impl Kind {
    fn size(self) -> Spot {
        match self {
            Kind::Well => [6, 15, 6],
            Kind::Road => [3, 3, 7],
            Kind::Cottage => [5, 6, 5],
            Kind::Church => [5, 12, 9],
            Kind::Library => [9, 9, 6],
            Kind::Hut => [4, 6, 5],
            Kind::Butcher => [9, 7, 11],
            Kind::WideFarm => [13, 4, 9],
            Kind::Farm => [7, 4, 9],
            Kind::Smithy => [10, 6, 7],
            Kind::Longhouse => [9, 7, 12],
            Kind::Lamp => [3, 4, 2],
        }
    }

    fn furnish(self, random: &mut JavaRandom) -> Vec<i32> {
        match self {
            Kind::Cottage => vec![random.bool() as i32],
            Kind::Hut => vec![random.bool() as i32, random.below(3)],
            Kind::WideFarm => crops(4, random),
            Kind::Farm => crops(2, random),
            _ => Vec::new(),
        }
    }
}

impl Builder<'_> {
    fn is_free(&self, bounds: &Bounds) -> bool {
        self.parts.iter().all(|part| !part.bounds.overlaps(bounds))
    }

    fn is_near(&self, exit: &Exit) -> bool {
        let middle = self.parts[0].bounds.low;

        (exit.pos.x - middle.x).abs().max((exit.pos.z - middle.z).abs()) <= WIDEST
    }

    fn suits(&self, bounds: &Bounds) -> bool {
        let (low, high) = (bounds.low, bounds.high);
        let reach = (high.x - low.x).max(high.z - low.z) / 2 + 4;
        let near = self.site.biomes_near((low.x + high.x) / 2, (low.z + high.z) / 2, reach);

        near.into_iter().all(suits)
    }

    fn pave(&mut self, exit: Exit, depth: i32) {
        if depth > DEEPEST_ROAD || !self.is_near(&exit) {
            return;
        }

        let longest = self.random.below(3) + 3;
        let roads = (1..=longest).rev().map(|parts| exit.room([0, 0, 0], [3, 3, parts * 7]));
        let Some(bounds) = roads.into_iter().find(|bounds| self.is_free(bounds)) else {
            return;
        };

        if bounds.low.y > 10 && self.suits(&bounds) {
            self.roads.push(self.parts.len());
            self.parts.push(Building {
                kind: Kind::Road,
                depth,
                facing: exit.facing,
                bounds,
                rolls: Vec::new(),
            });
        }
    }

    fn try_building(&mut self, kind: Kind, exit: &Exit, depth: i32) -> Option<Building> {
        let bounds = exit.room([0, 0, 0], kind.size());
        if !self.is_free(&bounds) {
            return None;
        }

        Some(Building {
            kind,
            depth,
            facing: exit.facing,
            bounds,
            rolls: kind.furnish(self.random),
        })
    }

    fn try_shares(&mut self, first: usize, exit: &Exit, depth: i32) -> Option<Building> {
        for index in first..self.shares.len() {
            let kind = self.shares[index].kind;
            if self.last == Some(kind) && self.shares.len() > 1 {
                return None;
            }

            let Some(building) = self.try_building(kind, exit, depth) else {
                continue;
            };

            self.last = Some(kind);
            self.shares[index].left -= 1;
            if self.shares[index].left == 0 {
                self.shares.remove(index);
            }

            return Some(building);
        }

        None
    }

    fn pick(&mut self, exit: &Exit, depth: i32) -> Option<Building> {
        let total: i32 = self.shares.iter().map(|share| share.weight).sum();
        if total == 0 {
            return None;
        }

        for _ in 0..5 {
            let mut roll = self.random.below(total);
            let first = self.shares.iter().position(|share| {
                roll -= share.weight;
                roll < 0
            });
            let building = self.try_shares(first.unwrap(), exit, depth);
            if building.is_some() {
                return building;
            }
        }

        self.try_building(Kind::Lamp, exit, depth)
    }

    fn settle(&mut self, exit: Exit, depth: i32) -> Option<i32> {
        if depth > DEEPEST_HOUSE || !self.is_near(&exit) {
            return None;
        }

        let building = self.pick(&exit, depth + 1)?;
        let bounds = building.bounds;
        if !self.suits(&bounds) {
            return None;
        }

        self.houses.push(self.parts.len());
        self.parts.push(building);

        Some((bounds.high.x - bounds.low.x).max(bounds.high.z - bounds.low.z) + 1)
    }

    fn line(&mut self, bounds: Bounds, side: Face, depth: i32) -> bool {
        let length = (bounds.high.x - bounds.low.x).max(bounds.high.z - bounds.low.z) + 1;
        let mut built = false;
        let mut spot = self.random.below(5);
        while spot < length - 8 {
            if let Some(width) = self.settle(bounds.front(side, spot, 0), depth) {
                spot += width;
                built = true;
            }

            spot += 2 + self.random.below(5);
        }

        built
    }

    fn extend(&mut self, index: usize) {
        let Building {
            kind,
            depth,
            facing,
            bounds,
            ..
        } = self.parts[index];
        if kind != Kind::Road {
            return;
        }

        let along_z = matches!(facing, Face::North | Face::South);
        let sides = [[Face::North, Face::South], [Face::West, Face::East]][along_z as usize];
        let built = sides.map(|side| self.line(bounds, side, depth));
        if !built.contains(&true) {
            return;
        }

        let end = match facing {
            Face::South => bounds.high.z - bounds.low.z - 2,
            Face::East => bounds.high.x - bounds.low.x - 2,
            _ => 0,
        };
        for side in sides {
            if self.random.below(3) > 0 {
                self.pave(bounds.front(side, end, 0), depth);
            }
        }
    }
}

pub fn buildings(seed: i64, pos: ChunkPos, site: &dyn Site) -> Vec<Building> {
    let mut random = JavaRandom::for_chunk(seed, pos.x, pos.z);
    random.int();
    let shares = CHOICES.map(|(kind, weight, fewest, most)| Share {
        kind,
        weight,
        left: random.below(most - fewest + 1) + fewest,
    });
    let corner = BlockPos::new(pos.x * 16 + 2, 64, pos.z * 16 + 2);
    let well = Building {
        kind: Kind::Well,
        depth: 0,
        facing: any_facing(&mut random),
        bounds: Bounds::between(corner, corner.offset(5, 14, 5)),
        rolls: Vec::new(),
    };
    let bounds = well.bounds;
    let mut builder = Builder {
        random: &mut random,
        site,
        parts: vec![well],
        roads: Vec::new(),
        houses: Vec::new(),
        shares: shares.into_iter().filter(|share| share.left > 0).collect(),
        last: None,
    };
    for side in [Face::West, Face::East, Face::North, Face::South] {
        builder.pave(bounds.front(side, 1, 10), 0);
    }

    while !builder.roads.is_empty() || !builder.houses.is_empty() {
        let waiting = match builder.roads.is_empty() {
            true => &mut builder.houses,
            false => &mut builder.roads,
        };
        let next = waiting.remove(builder.random.below(waiting.len() as i32) as usize);
        builder.extend(next);
    }

    builder.parts
}

pub fn is_built(buildings: &[Building]) -> bool {
    buildings.iter().filter(|building| building.kind != Kind::Road).count() > FEWEST
}

pub fn suits(biome: u8) -> bool {
    BIOMES.contains(&biome)
}

#[cfg(test)]
mod tests {
    use super::super::real::{compare, row};
    use super::*;
    use crate::world::generator::overworld::Overworld;

    fn name(kind: Kind) -> &'static str {
        match kind {
            Kind::Well => "ViStart",
            Kind::Road => "ViSR",
            Kind::Cottage => "ViSH",
            Kind::Church => "ViST",
            Kind::Library => "ViBH",
            Kind::Hut => "ViSmH",
            Kind::Butcher => "ViPH",
            Kind::WideFarm => "ViDF",
            Kind::Farm => "ViF",
            Kind::Smithy => "ViS",
            Kind::Longhouse => "ViTRH",
            Kind::Lamp => "ViL",
        }
    }

    #[test]
    #[ignore = "needs room lists from a 1.8 server"]
    fn rooms_match() {
        let ours = |seed: i64, pos: ChunkPos| {
            let buildings = buildings(seed, pos, &Overworld::new(seed, false));
            let flat = |part: &Building| {
                let (low, high) = (part.bounds.low, part.bounds.high);
                Bounds::between(BlockPos::new(low.x, 0, low.z), BlockPos::new(high.x, 0, high.z))
            };
            buildings
                .iter()
                .map(|part| row(name(part.kind), part.depth, Some(part.facing), &flat(part)))
                .collect()
        };
        let real = |mut words: Vec<&str>, _: &str| {
            (words[4], words[7]) = ("0", "0");

            words.join(" ")
        };
        compare("village", ours, real);
    }
}
