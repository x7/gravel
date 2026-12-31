mod fort;
mod fort_rooms;
pub mod keep;
mod keep_rooms;
pub mod loot;
mod mine;
mod mine_rooms;
mod monument;
mod monument_rooms;
pub mod paint;
mod pieces;
mod plan;
#[cfg(test)]
mod real;
mod temples;
mod town;
mod town_houses;

pub use keep::nearest as nearest_stronghold;
pub use plan::{Bounds, Plan, put};

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use paint::{Part, tile_of};

use super::biome;
use super::canvas::{Canvas, is_firm};
use super::trees::Ground;
use crate::data::blocks::BlockState;
use crate::random::JavaRandom;
use crate::version::rules;
use crate::world::chunk::Chunk;
use crate::world::position::{BlockPos, ChunkPos};

const CACHED: usize = 256;
const SPACING: i32 = 32;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Stronghold,
    Mineshaft,
    Village,
    Temple,
    Monument,
    Fortress,
}

pub trait Site: Sync {
    fn surface(&self, x: i32, z: i32) -> (i32, BlockState);
    fn biome(&self, x: i32, z: i32) -> u8;
    fn biomes_near(&self, x: i32, z: i32, reach: i32) -> Vec<u8>;
    fn ground(&self, pos: ChunkPos) -> Arc<Chunk>;

    fn floor(&self, x: i32, z: i32) -> i32 {
        let chunk = self.ground(ChunkPos::new(x >> 4, z >> 4));
        let firm = |y: &i32| {
            let state = chunk.block(x as usize & 15, *y, z as usize & 15);
            is_firm(state) && !state.is_leaves()
        };

        (0..256).rev().find(firm).unwrap_or(-1) + 1
    }
}

type Parts = Arc<OnceLock<Vec<Part>>>;

pub struct Structures {
    seed: i64,
    strongholds: OnceLock<[ChunkPos; 3]>,
    kinds: &'static [Kind],
    parts: Mutex<HashMap<(Kind, ChunkPos), Parts>>,
}

pub const OVERWORLD: &[Kind] = &[
    Kind::Mineshaft,
    Kind::Village,
    Kind::Stronghold,
    Kind::Temple,
    Kind::Monument,
];
pub const NETHER: &[Kind] = &[Kind::Fortress];

fn on_grid(seed: i64, pos: ChunkPos, salt: i64, shift: impl Fn(&mut JavaRandom) -> i32) -> bool {
    let (x, z) = (pos.x.div_euclid(SPACING), pos.z.div_euclid(SPACING));
    let mut random = JavaRandom::for_region(seed, x, z, salt);
    let dx = shift(&mut random);

    pos == ChunkPos::new(x * SPACING + dx, z * SPACING + shift(&mut random))
}

fn has_mineshaft(seed: i64, pos: ChunkPos) -> bool {
    let mut random = JavaRandom::for_chunk(seed, pos.x, pos.z);
    random.int();

    (rules().ground.starts_mine)(&mut random) && random.below(80) < pos.x.abs().max(pos.z.abs())
}

fn has_fortress(seed: i64, pos: ChunkPos) -> bool {
    let (x, z) = (pos.x >> 4, pos.z >> 4);
    let mut random = JavaRandom::new((x ^ z << 4) as i64 ^ seed);
    random.int();
    if random.below(3) != 0 {
        return false;
    }

    let dx = random.below(8) + 4;

    pos == ChunkPos::new((x << 4) + dx, (z << 4) + 4 + random.below(8))
}

fn suits_monument(site: &dyn Site, x: i32, z: i32) -> bool {
    let wet = |biome: &u8| biome::is_ocean(*biome) || biome::family(*biome) == biome::RIVER;

    site.biome(x, z) == biome::DEEP_OCEAN && site.biomes_near(x, z, 29).iter().all(wet)
}

fn middle(pos: ChunkPos) -> (i32, i32) {
    (pos.x * 16 + 8, pos.z * 16 + 8)
}

impl Kind {
    fn reach(self) -> i32 {
        match self {
            Kind::Stronghold | Kind::Fortress | Kind::Village => 9,
            Kind::Mineshaft => 7,
            Kind::Temple => 2,
            Kind::Monument => 3,
        }
    }

    fn starts(self, seed: i64, pos: ChunkPos, site: &dyn Site) -> bool {
        let (x, z) = middle(pos);
        let near = |random: &mut JavaRandom| random.below(SPACING - 8);
        let centered = |random: &mut JavaRandom| (random.below(SPACING - 5) + random.below(SPACING - 5)) / 2;
        match self {
            Kind::Stronghold => false,
            Kind::Mineshaft => has_mineshaft(seed, pos),
            Kind::Village => on_grid(seed, pos, 10387312, near) && town::suits(site.biomes_near(x, z, 0)[0]),
            Kind::Temple => {
                rules().ground.temples && on_grid(seed, pos, 14357617, near) && temples::suits(site.biome(x, z))
            }
            Kind::Monument => {
                rules().ground.monuments && on_grid(seed, pos, 10387313, centered) && suits_monument(site, x, z)
            }
            Kind::Fortress => rules().ground.fortresses && has_fortress(seed, pos),
        }
    }

    fn parts(self, seed: i64, pos: ChunkPos, site: &dyn Site) -> Vec<Part> {
        match self {
            Kind::Stronghold => keep::rooms(seed, pos).into_iter().map(keep_rooms::part).collect(),
            Kind::Mineshaft => mine::rooms(seed, pos).into_iter().map(mine_rooms::part).collect(),
            Kind::Fortress => fort::rooms(pos, &mut fort::start(seed, pos)).into_iter().map(fort_rooms::part).collect(),
            Kind::Village => village_parts(seed, pos, site),
            Kind::Temple => vec![temples::part(temple(seed, pos, site))],
            Kind::Monument => vec![monument_rooms::part(monument::place(seed, pos))],
        }
    }
}

fn floor_height(bounds: Bounds, site: &dyn Site) -> i32 {
    let (x, z) = tile_of(bounds.low);
    let area = tile(x, z);
    let (right, front) = (bounds.high.x.min(area.high.x), bounds.high.z.min(area.high.z));
    let spots = (bounds.low.x..=right).flat_map(|x| (bounds.low.z..=front).map(move |z| (x, z)));
    let lowest = rules().rooms.lowest_house;
    let heights: Vec<i32> = spots.map(|(x, z)| site.floor(x, z).max(lowest)).collect();

    heights.iter().sum::<i32>() / heights.len() as i32
}

fn village_parts(seed: i64, pos: ChunkPos, site: &dyn Site) -> Vec<Part> {
    let dry = matches!(site.biome(pos.x * 16 + 2, pos.z * 16 + 2), biome::DESERT | biome::DESERT_HILLS);
    let desert = dry && rules().ground.sandstone_towns;
    let mut buildings = town::buildings(seed, pos, site);
    if !town::is_built(&buildings) {
        return Vec::new();
    }

    for building in &mut buildings {
        town_houses::sit(building, floor_height(building.bounds, site));
    }

    buildings.into_iter().map(|building| town_houses::part(building, desert)).collect()
}

fn temple(seed: i64, pos: ChunkPos, site: &dyn Site) -> temples::Temple {
    let (x, z) = middle(pos);
    let mut ret = temples::place(seed, pos, site.biome(x, z));
    if ret.shape != temples::Shape::Pyramid {
        ret.bounds.raise(floor_height(ret.bounds, site) - ret.bounds.low.y);
    }

    ret
}

fn is_wet(part: &Part, tile: Bounds, block: impl Fn(BlockPos) -> BlockState) -> bool {
    let (low, high) = (part.bounds.low.offset(-1, -1, -1), part.bounds.high.offset(1, 1, 1));
    let from = BlockPos::new(low.x.max(tile.low.x), low.y.max(tile.low.y), low.z.max(tile.low.z));
    let to = BlockPos::new(high.x.min(tile.high.x), high.y.min(tile.high.y), high.z.min(tile.high.z));
    let columns = (from.x..=to.x).flat_map(|x| (from.z..=to.z).map(move |z| (x, z)));
    let wet = |x: i32, y: i32, z: i32| block(BlockPos::new(x, y, z)).is_liquid();

    columns.into_iter().any(|(x, z)| {
        let side = x == from.x || x == to.x || z == from.z || z == to.z;

        match side {
            true => (from.y..=to.y).any(|y| wet(x, y, z)),
            false => wet(x, from.y, z) || wet(x, to.y, z),
        }
    })
}

fn bucket(pos: ChunkPos) -> i32 {
    let hash = pos.x ^ pos.z;

    (hash ^ hash >> 16) & 15
}

pub fn tile(x: i32, z: i32) -> Bounds {
    Bounds::between(BlockPos::new(x * 16 + 8, 1, z * 16 + 8), BlockPos::new(x * 16 + 23, 255, z * 16 + 23))
}

fn was_wet(part: &Part, current: (i32, i32), site: &dyn Site) -> bool {
    let (first, last) = (tile_of(part.bounds.low), tile_of(part.bounds.high));
    let tiles = (first.0..=last.0).flat_map(|x| (first.1..=last.1).map(move |z| (x, z)));

    tiles.take_while(|place| *place < current).any(|(x, z)| {
        is_wet(part, tile(x, z), |pos| {
            let chunk = site.ground(pos.chunk());
            chunk.block(pos.x as usize & 15, pos.y, pos.z as usize & 15)
        })
    })
}

fn span(parts: &[Part]) -> Option<Bounds> {
    parts.iter().map(|part| part.bounds).reduce(|whole, bounds| {
        let (low, high) = (whole.low, whole.high);

        Bounds::between(
            BlockPos::new(low.x.min(bounds.low.x), low.y.min(bounds.low.y), low.z.min(bounds.low.z)),
            BlockPos::new(high.x.max(bounds.high.x), high.y.max(bounds.high.y), high.z.max(bounds.high.z)),
        )
    })
}

impl Structures {
    fn parts(&self, kind: Kind, pos: ChunkPos, site: &dyn Site) -> Parts {
        let mut known = self.parts.lock().unwrap();
        if known.len() > CACHED {
            known.clear();
        }

        let ret = known.entry((kind, pos)).or_default().clone();
        drop(known);
        ret.get_or_init(|| kind.parts(self.seed, pos, site));

        ret
    }

    pub fn paint(&self, canvas: &mut Canvas, origin: ChunkPos, site: &dyn Site, random: &mut JavaRandom) -> bool {
        let area = tile(origin.x, origin.z);
        let mut village = false;
        for (kind, start) in self.starts(origin, site) {
            let parts = self.parts(kind, start, site);
            village |= kind == Kind::Village && span(parts.get().unwrap()).is_some_and(|span| span.overlaps(&area));
            for part in parts.get().unwrap().iter().filter(|part| part.bounds.overlaps(&area)) {
                let sunk = part.dry
                    && (is_wet(part, area, |pos| canvas.block(pos)) || was_wet(part, (origin.x, origin.z), site));
                if !sunk {
                    part.paint(canvas, area, random);
                }
            }
        }

        village
    }

    fn starts(&self, pos: ChunkPos, site: &dyn Site) -> Vec<(Kind, ChunkPos)> {
        let near = |kind: Kind| {
            let mut ret: Vec<ChunkPos> = pos.around(kind.reach() + 1).collect();
            ret.sort_by_key(|origin| bucket(*origin));

            ret.into_iter().map(move |origin| (kind, origin))
        };
        let origins = self.kinds.iter().flat_map(|kind| near(*kind));
        let starts = |kind: Kind, origin: ChunkPos| match kind {
            Kind::Stronghold => self.strongholds.get_or_init(|| keep::chunks(self.seed)).contains(&origin),
            _ => kind.starts(self.seed, origin, site),
        };

        origins.filter(|(kind, origin)| starts(*kind, *origin)).collect()
    }

    pub fn new(seed: i64, kinds: &'static [Kind]) -> Self {
        Structures {
            seed,
            strongholds: OnceLock::new(),
            kinds,
            parts: Mutex::default(),
        }
    }

    #[cfg(test)]
    pub fn nearest(&self, reach: i32, site: &dyn Site) -> Vec<(Kind, ChunkPos)> {
        let origins = |kind: Kind| ChunkPos::new(0, 0).around(reach).map(move |origin| (kind, origin));
        let mut ret: Vec<_> = self.kinds.iter().flat_map(|kind| origins(*kind)).collect();
        ret.retain(|(kind, origin)| kind.starts(self.seed, *origin, site));
        ret.extend(keep::chunks(self.seed).map(|origin| (Kind::Stronghold, origin)));
        ret.sort_by_key(|(kind, origin)| (*kind as u8, origin.distance(ChunkPos::new(0, 0))));

        ret
    }
}

#[cfg(test)]
pub type Labelled = (String, Bounds, crate::world::position::Face);

#[cfg(test)]
pub fn labelled(seed: i64, kinds: &'static [Kind], middle: ChunkPos, site: &dyn Site) -> Vec<Labelled> {
    let known = Structures::new(seed, kinds);
    let strongholds = keep::chunks(seed);
    let found =
        kinds
            .iter()
            .flat_map(|kind| middle.around(140).map(|pos| (*kind, pos)))
            .filter(|(kind, pos)| match kind {
                Kind::Stronghold => strongholds.contains(pos),
                _ => kind.starts(seed, *pos, site),
            });
    let mut ret = Vec::new();
    for (kind, pos) in found {
        let names: Vec<String> = match kind {
            Kind::Stronghold => keep::rooms(seed, pos).iter().map(|room| format!("{:?}", room.kind)).collect(),
            Kind::Mineshaft => mine::rooms(seed, pos).iter().map(|room| format!("{:?}", room.kind)).collect(),
            Kind::Village => town::buildings(seed, pos, site).iter().map(|part| format!("{:?}", part.kind)).collect(),
            Kind::Fortress => fort::rooms(pos, &mut fort::start(seed, pos))
                .iter()
                .map(|room| format!("{:?}", room.kind))
                .collect(),
            Kind::Temple => vec![format!("{:?}", temple(seed, pos, site).shape)],
            Kind::Monument => vec!["Monument".into()],
        };
        let parts = known.parts(kind, pos, site);
        let parts = parts.get().unwrap().iter().zip(names);
        let deep = [0, -15][(kind == Kind::Temple) as usize];
        ret.extend(parts.map(|(part, name)| {
            let area = Bounds::between(part.bounds.low.offset(0, deep, 0), part.bounds.high);
            (name.split(" { doors").next().unwrap().into(), area, part.facing)
        }));
    }

    ret
}
