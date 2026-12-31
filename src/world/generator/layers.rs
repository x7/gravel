use super::biome::*;
use crate::random::JavaRandom;
use crate::version::rules;

const FACTOR: i64 = 6364136223846793005;
const BUMP: i64 = 1442695040888963407;

const WARM: i32 = 1;
const LUSH: i32 = 2;
const COLD: i32 = 3;
const FREEZING: i32 = 4;
const RARE: i32 = 0xf00;
const WHOLE: f32 = 65536.0;

const OLD_WORLD: &[(Step, i64)] = &[
    (Step::FuzzyZoom, 2000),
    (Step::OldLand, 1),
    (Step::Zoom, 2001),
    (Step::OldLand, 2),
    (Step::OldClimate, 2),
    (Step::Zoom, 2002),
    (Step::OldLand, 3),
    (Step::Zoom, 2003),
    (Step::OldLand, 4),
    (Step::Mushroom, 5),
];
const MILD_WORLD: &[(Step, i64)] = &[
    (Step::FuzzyZoom, 2000),
    (Step::OldLand, 1),
    (Step::Zoom, 2001),
    (Step::OldLand, 2),
    (Step::Zoom, 2002),
    (Step::OldLand, 3),
    (Step::Zoom, 2003),
    (Step::OldLand, 3),
    (Step::Zoom, 2004),
    (Step::OldLand, 3),
];
const COASTS: &[(Step, i64)] = &[
    (Step::Zoom, 1000),
    (Step::OldLand, 3),
    (Step::Zoom, 1001),
    (Step::OldShores, 1000),
    (Step::Streams, 1000),
    (Step::Zoom, 1002),
    (Step::Zoom, 1003),
    (Step::Smooth, 1000),
];
const PLAIN_COASTS: &[(Step, i64)] = &[
    (Step::Zoom, 1000),
    (Step::OldLand, 3),
    (Step::OldShores, 1000),
    (Step::Zoom, 1001),
    (Step::Zoom, 1002),
    (Step::Zoom, 1003),
    (Step::Smooth, 1000),
];

type Grid = Vec<i32>;

#[derive(Clone, Copy)]
pub struct Area {
    pub x: i32,
    pub z: i32,
    pub width: i32,
    pub depth: i32,
}

#[derive(Clone, Copy)]
enum Step {
    Continents,
    FuzzyZoom,
    Zoom,
    Land,
    Islands,
    Climate,
    Cool,
    Heat,
    Special,
    Mushroom,
    DeepOcean,
    Biomes,
    RiverSeeds,
    Edges,
    Hills,
    Sunflowers,
    Shores,
    Rivers,
    Smooth,
    MixRivers,
    Voronoi,
    OldLand,
    OldClimate,
    OldBiomes,
    OldRiverSeeds,
    OldHills,
    OldShores,
    Streams,
    Warmth,
    Smear,
    Blend(i32),
}

struct Layer {
    step: Step,
    salt: i64,
    start: i64,
    parents: [usize; 2],
}

pub struct Layers {
    layers: Vec<Layer>,
    coarse: usize,
    fine: usize,
    warmth: Option<usize>,
}

struct Dice {
    salt: i64,
    state: i64,
}

struct Around<'a> {
    grid: &'a [i32],
    width: usize,
    middle: usize,
}

fn stir(state: i64, salt: i64) -> i64 {
    state.wrapping_mul(state.wrapping_mul(FACTOR).wrapping_add(BUMP)).wrapping_add(salt)
}

impl Layer {
    fn dice(&self, x: i32, z: i32) -> Dice {
        let (x, z) = (x as i64, z as i64);
        let first = self.start.wrapping_add(x);

        Dice {
            salt: self.salt,
            state: [z, x, z].into_iter().fold(first, stir),
        }
    }
}

impl Dice {
    fn below(&mut self, limit: i64) -> i32 {
        let ret = (self.state >> 24).rem_euclid(limit) as i32;
        self.state = stir(self.state, self.salt);

        ret
    }

    fn pick(&mut self, choices: &[i32]) -> i32 {
        choices[self.below(choices.len() as i64) as usize]
    }
}

impl Around<'_> {
    fn at(&self, dx: isize, dz: isize) -> i32 {
        self.grid[self.middle.wrapping_add_signed(dz * self.width as isize + dx)]
    }

    fn sides(&self) -> [i32; 4] {
        [self.at(0, -1), self.at(1, 0), self.at(-1, 0), self.at(0, 1)]
    }

    fn corners(&self) -> [i32; 4] {
        [self.at(-1, -1), self.at(1, -1), self.at(-1, 1), self.at(1, 1)]
    }
}

impl Layers {
    pub fn new(seed: i64) -> Self {
        let mut ret = Layers {
            layers: Vec::new(),
            coarse: 0,
            fine: 0,
            warmth: None,
        };
        let (land, rivers) = match rules().ground.classic {
            true => ret.classic(seed),
            false => ret.modern(seed),
        };
        ret.coarse = ret.add(seed, Step::MixRivers, 100, [land, rivers]);
        ret.fine = ret.add(seed, Step::Voronoi, 10, [ret.coarse; 2]);

        ret
    }

    fn classic(&mut self, seed: i64) -> (usize, usize) {
        let sea = self.add(seed, Step::Continents, 1, [0; 2]);
        let world = [MILD_WORLD, OLD_WORLD][rules().ground.has_cold_zones as usize];
        let tip = self.chain(seed, sea, world);
        let seeds = self.add(seed, Step::OldRiverSeeds, 100, [tip; 2]);
        let base = self.chain(seed, tip, &[(Step::OldBiomes, 200), (Step::Zoom, 1000), (Step::Zoom, 1001)]);
        let (start, details, shares) = match rules().ground.hills_and_beaches {
            true => (self.add(seed, Step::OldHills, 1000, [base; 2]), COASTS, [(2, 1), (5, 3), (6, 5), (7, 7)]),
            false => (base, PLAIN_COASTS, [(3, 1), (4, 3), (5, 5), (6, 7)]),
        };
        let streams = [
            (Step::Zoom, 1000),
            (Step::Zoom, 1001),
            (Step::Zoom, 1002),
            (Step::Zoom, 1003),
            (Step::Zoom, 1004),
            (Step::Zoom, 1005),
            (Step::Rivers, 1),
            (Step::Smooth, 1000),
        ];

        let land = self.chain(seed, start, details);
        let rivers = self.chain(seed, seeds, &streams);
        if rules().ground.warmth_blends {
            self.warmth = Some(self.blend_warmth(seed, start, shares));
        }

        (land, rivers)
    }

    fn blend_warmth(&mut self, seed: i64, start: usize, shares: [(usize, i32); 4]) -> usize {
        let raw = self.add(seed, Step::Warmth, 0, [start; 2]);
        let blended = shares.into_iter().fold(raw, |tip, (land, share)| {
            let smeared = self.add(seed, Step::Smear, 0, [tip; 2]);
            self.add(seed, Step::Blend(share), 0, [smeared, start + land])
        });

        self.chain(seed, blended, &[(Step::Smear, 1000), (Step::Smear, 1001)])
    }

    fn modern(&mut self, seed: i64) -> (usize, usize) {
        let mut tip = self.add(seed, Step::Continents, 1, [0; 2]);
        for (step, salt) in [
            (Step::FuzzyZoom, 2000),
            (Step::Land, 1),
            (Step::Zoom, 2001),
            (Step::Land, 2),
            (Step::Land, 50),
            (Step::Land, 70),
            (Step::Islands, 2),
            (Step::Climate, 2),
            (Step::Land, 3),
            (Step::Cool, 2),
            (Step::Heat, 2),
            (Step::Special, 3),
            (Step::Zoom, 2002),
            (Step::Zoom, 2003),
            (Step::Land, 4),
            (Step::Mushroom, 5),
            (Step::DeepOcean, 4),
        ] {
            tip = self.add(seed, step, salt, [tip; 2]);
        }

        let seeds = self.add(seed, Step::RiverSeeds, 100, [tip; 2]);
        let hill_seeds = self.chain(seed, seeds, &[(Step::Zoom, 0), (Step::Zoom, 0)]);
        let base = [
            (Step::Biomes, 200),
            (Step::Zoom, 1000),
            (Step::Zoom, 1001),
            (Step::Edges, 1000),
        ];
        let base = self.chain(seed, tip, &base);
        let hills = self.add(seed, Step::Hills, 1000, [base, hill_seeds]);
        let details = [
            (Step::Sunflowers, 1001),
            (Step::Zoom, 1000),
            (Step::Land, 3),
            (Step::Zoom, 1001),
            (Step::Shores, 1000),
            (Step::Zoom, 1002),
            (Step::Zoom, 1003),
            (Step::Smooth, 1000),
        ];
        let land = self.chain(seed, hills, &details);
        let streams = [
            (Step::Zoom, 1000),
            (Step::Zoom, 1001),
            (Step::Zoom, 1000),
            (Step::Zoom, 1001),
            (Step::Zoom, 1002),
            (Step::Zoom, 1003),
            (Step::Rivers, 1),
            (Step::Smooth, 1000),
        ];
        let rivers = self.chain(seed, seeds, &streams);

        (land, rivers)
    }

    fn chain(&mut self, seed: i64, from: usize, steps: &[(Step, i64)]) -> usize {
        steps.iter().fold(from, |tip, (step, salt)| self.add(seed, *step, *salt, [tip; 2]))
    }

    fn add(&mut self, seed: i64, step: Step, salt: i64, parents: [usize; 2]) -> usize {
        let mixed = (0..3).fold(salt, |mixed, _| stir(mixed, salt));
        let world = (0..3).fold(seed, |world, _| stir(world, mixed));
        let (salt, start) = match salt {
            0 => (0, 0),
            _ => (world, stir(world, 0)),
        };
        self.layers.push(Layer {
            step,
            salt,
            start,
            parents,
        });

        self.layers.len() - 1
    }

    pub fn coarse(&self, area: Area) -> Vec<u8> {
        self.finished(self.coarse, area)
    }

    pub fn pick(
        &self,
        (x, z): (i32, i32),
        reach: i32,
        random: &mut JavaRandom,
        suits: impl Fn(u8) -> bool,
    ) -> Option<(i32, i32)> {
        let (left, back) = ((x - reach) >> 2, (z - reach) >> 2);
        let area = Area {
            x: left,
            z: back,
            width: ((x + reach) >> 2) - left + 1,
            depth: ((z + reach) >> 2) - back + 1,
        };
        let (mut ret, mut count) = (None, 0);
        for ((x, z), _) in area.cells().zip(self.coarse(area)).filter(|(_, biome)| suits(*biome)) {
            if ret.is_none() || random.below(count + 1) == 0 {
                ret = Some((x << 2, z << 2));
                count += 1;
            }
        }

        ret
    }

    pub fn fine(&self, area: Area) -> Vec<u8> {
        self.finished(self.fine, area)
    }

    pub fn warmths(&self, area: Area) -> Vec<f32> {
        let grid = self.warmth.map(|index| self.grid(index, area)).unwrap_or_default();

        grid.into_iter().map(|warmth| (warmth as f32 / WHOLE).min(1.0)).collect()
    }

    fn finished(&self, index: usize, area: Area) -> Vec<u8> {
        self.grid(index, area).into_iter().map(|biome| biome as u8).collect()
    }

    fn grid(&self, index: usize, area: Area) -> Grid {
        let layer = &self.layers[index];
        let parent = layer.parents[0];
        match layer.step {
            Step::Continents => continents(layer, area),
            Step::FuzzyZoom | Step::Zoom | Step::Smear => self.zoom(layer, area),
            Step::Voronoi => self.voronoi(layer, area),
            Step::Special
            | Step::Biomes
            | Step::RiverSeeds
            | Step::Sunflowers
            | Step::OldBiomes
            | Step::OldRiverSeeds
            | Step::OldClimate
            | Step::Warmth
            | Step::Streams => {
                let mut ret = self.grid(parent, area);
                for (cell, (x, z)) in ret.iter_mut().zip(area.cells()) {
                    *cell = change(layer.step, *cell, || layer.dice(x, z));
                }

                ret
            }
            Step::MixRivers => {
                let rivers = self.grid(layer.parents[1], area);
                let land = self.grid(parent, area).into_iter().zip(rivers);

                land.map(|(land, river)| with_river(land, river)).collect()
            }
            Step::Blend(share) => {
                let land = self.grid(layer.parents[1], area);
                let smeared = self.grid(parent, area).into_iter().zip(land);

                smeared.map(|(warmth, biome)| warmth + (warmth_of(biome) - warmth) / share).collect()
            }
            step => self.look_around(layer, step, area),
        }
    }

    fn look_around(&self, layer: &Layer, step: Step, area: Area) -> Grid {
        let wide = area.grown(1);
        let grid = self.grid(layer.parents[0], wide);
        let seeds = match step {
            Step::Hills => self.grid(layer.parents[1], wide),
            _ => Vec::new(),
        };
        let width = wide.width as usize;
        let cells = area.cells().enumerate().map(|(idx, (x, z))| {
            let (column, row) = (idx % area.width as usize, idx / area.width as usize);
            let middle = (row + 1) * width + column + 1;
            let around = Around {
                grid: &grid,
                width,
                middle,
            };
            let dice = || layer.dice(x, z);
            match step {
                Step::Land => land(&around, dice),
                Step::OldLand if rules().ground.has_cold_zones => old_land(&around, dice),
                Step::OldLand => mild_land(&around, dice),
                Step::OldHills => old_hills(&around, dice),
                Step::Hills => hills(&around, seeds[middle], dice()),
                Step::Smooth => smooth(&around, dice),
                Step::Islands => match around.at(0, 0) == 0 && around.sides() == [0; 4] {
                    true => (dice().below(2) == 0) as i32,
                    false => around.at(0, 0),
                },
                Step::Climate => match around.at(0, 0) {
                    0 => 0,
                    _ => [FREEZING, COLD, WARM, WARM, WARM, WARM][dice().below(6) as usize],
                },
                Step::Mushroom if around.at(0, 0) == 0 && around.corners() == [0; 4] => {
                    [0, MUSHROOM_ISLAND as i32][(dice().below(100) == 0) as usize]
                }
                _ => settle(&around, step),
            }
        });

        cells.collect()
    }

    fn zoom(&self, layer: &Layer, area: Area) -> Grid {
        let source = Area {
            x: area.x >> 1,
            z: area.z >> 1,
            width: (area.width >> 1) + 2,
            depth: (area.depth >> 1) + 2,
        };
        let grid = self.grid(layer.parents[0], source);
        let width = source.width as usize;
        let doubled = (width - 1) * 2;
        let mut fine = vec![0; doubled * (source.depth as usize - 1) * 2];
        for idx in 0..(width - 1) * (source.depth as usize - 1) {
            let (column, row) = (idx % (width - 1), idx / (width - 1));
            let from = row * width + column;
            let near = [grid[from], grid[from + 1], grid[from + width], grid[from + width + 1]];
            let dice = || layer.dice((source.x + column as i32) * 2, (source.z + row as i32) * 2);
            let split = match layer.step {
                Step::Smear => smear(near, dice),
                _ => split(near, matches!(layer.step, Step::FuzzyZoom), dice),
            };
            let to = row * 2 * doubled + column * 2;
            fine[to..to + 2].copy_from_slice(&split[..2]);
            fine[to + doubled..to + doubled + 2].copy_from_slice(&split[2..]);
        }

        crop(&fine, doubled, (area.x & 1) as usize, (area.z & 1) as usize, area)
    }

    fn voronoi(&self, layer: &Layer, area: Area) -> Grid {
        let (left, back) = (area.x - 2, area.z - 2);
        let source = Area {
            x: left >> 2,
            z: back >> 2,
            width: (area.width >> 2) + 3,
            depth: (area.depth >> 2) + 3,
        };
        let grid = self.grid(layer.parents[0], source);
        let width = source.width as usize;
        let cells = area.cells().map(|(x, z)| {
            let (x, z) = (x - 2, z - 2);
            let (column, row) = (x >> 2, z >> 2);
            let from = (row - source.z) as usize * width + (column - source.x) as usize;
            let near = [grid[from], grid[from + 1], grid[from + width], grid[from + width + 1]];
            if near == [near[0]; 4] {
                return near[0];
            }

            let gap = |idx: i32| {
                let (dx, dz) = (idx & 1, idx >> 1);
                let mut dice = layer.dice((column + dx) * 4, (row + dz) * 4);
                let mut shift = || (dice.below(1024) as f64 / 1024.0 - 0.5) * 3.6;
                let (px, pz) = (shift() + dx as f64 * 4.0, shift() + dz as f64 * 4.0);
                let (gap_x, gap_z) = ((x & 3) as f64 - px, (z & 3) as f64 - pz);
                gap_z * gap_z + gap_x * gap_x
            };
            let gaps: [f64; 4] = std::array::from_fn(|idx| gap(idx as i32));
            let nearest = |idx: &usize| (0..4).all(|other| other == *idx || gaps[*idx] < gaps[other]);

            near[(0..3).find(nearest).unwrap_or(3)]
        });

        cells.collect()
    }
}

impl Area {
    pub fn grown(self, by: i32) -> Area {
        Area {
            x: self.x - by,
            z: self.z - by,
            width: self.width + by * 2,
            depth: self.depth + by * 2,
        }
    }

    fn cells(self) -> impl Iterator<Item = (i32, i32)> {
        (0..self.width * self.depth).map(move |idx| (self.x + idx % self.width, self.z + idx / self.width))
    }
}

fn crop(grid: &[i32], width: usize, left: usize, top: usize, area: Area) -> Grid {
    let rows = (0..area.depth as usize).map(|row| (row + top) * width + left);

    rows.flat_map(|start| grid[start..start + area.width as usize].iter().copied()).collect()
}

fn continents(layer: &Layer, area: Area) -> Grid {
    let cells = area.cells().map(|(x, z)| ((x, z) == (0, 0) || layer.dice(x, z).below(10) == 0) as i32);

    cells.collect()
}

fn split(near: [i32; 4], fuzzy: bool, dice: impl Fn() -> Dice) -> [i32; 4] {
    let [first, right, below, corner] = near;
    if near == [first; 4] {
        return near;
    }

    let mut dice = dice();
    let under = [first, below][dice.below(2) as usize];
    let beside = [first, right][dice.below(2) as usize];
    let last = match common(near).filter(|_| !fuzzy) {
        Some(common) => common,
        None => dice.pick(&[first, right, below, corner]),
    };

    [first, beside, under, last]
}

fn smear(near: [i32; 4], dice: impl Fn() -> Dice) -> [i32; 4] {
    let [first, right, below, corner] = near;
    let mut dice = dice();
    let mut between = |from: i32, to: i32| from + (to - from) * dice.below(256) / 256;
    let under = between(first, below);
    let beside = between(first, right);
    let (top, bottom) = (between(first, right), between(below, corner));

    [first, beside, under, between(top, bottom)]
}

fn warmth_of(biome: i32) -> i32 {
    (shape_of(biome as u8).warmth * WHOLE) as i32
}

fn common([first, right, below, corner]: [i32; 4]) -> Option<i32> {
    let first_count = (first == right) as i32 + (first == below) as i32 + (first == corner) as i32;
    let right_count = (right == below) as i32 + (right == corner) as i32;
    let below_count = (below == corner) as i32;
    if first_count > right_count && first_count > below_count {
        return Some(first);
    }

    if right_count > first_count {
        return Some(right);
    }

    (below_count > first_count).then_some(below)
}

fn change(step: Step, cell: i32, dice: impl Fn() -> Dice) -> i32 {
    match step {
        Step::Special if cell != 0 => {
            let mut dice = dice();
            match dice.below(13) {
                0 => cell | (1 + dice.below(15)) << 8 & RARE,
                _ => cell,
            }
        }
        Step::RiverSeeds if cell > 0 => dice().below(299999) + 2,
        Step::Sunflowers if cell == PLAINS as i32 => {
            [PLAINS, SUNFLOWER_PLAINS][(dice().below(57) == 0) as usize] as i32
        }
        Step::Biomes => pick_biome(cell, dice),
        Step::OldBiomes => pick_old_biome(cell, dice),
        Step::OldRiverSeeds if cell > 0 => dice().below(2) + 2,
        Step::OldClimate if cell != 0 => [PLAINS, ICE_PLAINS][(dice().below(5) == 0) as usize] as i32,
        Step::Warmth => warmth_of(cell),
        Step::Streams => {
            let chance = match cell as u8 {
                SWAMP => 6,
                JUNGLE | JUNGLE_HILLS => 8,
                _ => return cell,
            };
            [cell, RIVER as i32][(dice().below(chance) == 0) as usize]
        }
        _ => cell,
    }
}

fn pick_biome(cell: i32, dice: impl Fn() -> Dice) -> i32 {
    let rare = cell & RARE != 0;
    let climate = cell & !RARE;
    if [OCEAN, DEEP_OCEAN, MUSHROOM_ISLAND].contains(&(climate as u8)) {
        return climate;
    }

    let choices: &[u8] = match (climate, rare) {
        (WARM, true) => &[MESA_PLATEAU, MESA_PLATEAU_WOODS, MESA_PLATEAU_WOODS],
        (WARM, false) => &[DESERT, DESERT, DESERT, SAVANNA, SAVANNA, PLAINS],
        (LUSH, true) => &[JUNGLE],
        (LUSH, false) => &[FOREST, ROOFED_FOREST, EXTREME_HILLS, PLAINS, BIRCH_FOREST, SWAMP],
        (COLD, true) => &[MEGA_TAIGA],
        (COLD, false) => &[FOREST, EXTREME_HILLS, TAIGA, PLAINS],
        (FREEZING, _) => &[ICE_PLAINS, ICE_PLAINS, ICE_PLAINS, COLD_TAIGA],
        _ => &[MUSHROOM_ISLAND],
    };

    choices[dice().below(choices.len() as i64) as usize] as i32
}

fn pick_old_biome(cell: i32, dice: impl Fn() -> Dice) -> i32 {
    if [OCEAN, MUSHROOM_ISLAND].contains(&(cell as u8)) {
        return cell;
    }

    let kinds = [DESERT, FOREST, EXTREME_HILLS, SWAMP, PLAINS, TAIGA, JUNGLE];
    let found = kinds[dice().below(6 + rules().ground.jungles as i64) as usize];
    let stays = found == TAIGA && !rules().ground.taigas_freeze;
    let frozen = rules().ground.has_cold_zones && cell != PLAINS as i32 && !stays;

    [found, ICE_PLAINS][frozen as usize] as i32
}

fn sunken(cell: i32) -> i32 {
    [OCEAN, FROZEN_OCEAN][(cell == ICE_PLAINS as i32) as usize] as i32
}

fn old_land(around: &Around, dice: impl Fn() -> Dice) -> i32 {
    let cell = around.at(0, 0);
    let corners = around.corners();
    if cell != 0 {
        let shrinks = corners.contains(&0) && dice().below(5) == 0;
        return [cell, sunken(cell)][shrinks as usize];
    }

    if corners == [0; 4] {
        return 0;
    }

    let mut dice = dice();
    let ret = grown(corners, &mut dice);

    [sunken(ret), ret][(dice.below(3) == 0) as usize]
}

fn mild_land(around: &Around, dice: impl Fn() -> Dice) -> i32 {
    const LAND: i32 = PLAINS as i32;

    let cell = around.at(0, 0);
    let corners = around.corners();
    let sinks = || corners != [LAND; 4] && dice().below(5) == 4;
    let rises = || corners != [0; 4] && dice().below(3) == 2;
    match cell {
        LAND if sinks() => 0,
        0 if rises() => LAND,
        _ => cell,
    }
}

fn grown(corners: [i32; 4], dice: &mut Dice) -> i32 {
    let (mut count, mut ret) = (0, 1);
    for corner in corners.into_iter().filter(|corner| *corner != 0) {
        count += 1;
        if dice.below(count) == 0 {
            ret = corner;
        }
    }

    ret
}

fn old_hills(around: &Around, dice: impl Fn() -> Dice) -> i32 {
    let cell = around.at(0, 0);
    let hill = match cell as u8 {
        DESERT => DESERT_HILLS,
        FOREST => FOREST_HILLS,
        TAIGA => TAIGA_HILLS,
        PLAINS => FOREST,
        ICE_PLAINS => ICE_MOUNTAINS,
        JUNGLE => JUNGLE_HILLS,
        _ => return cell,
    };
    let rises = dice().below(3) == 0 && around.sides() == [cell; 4];

    [cell, hill as i32][rises as usize]
}

fn old_shore(cell: u8, sides: [u8; 4]) -> u8 {
    let coastal = sides.contains(&OCEAN);
    match cell {
        MUSHROOM_ISLAND => [MUSHROOM_ISLAND, MUSHROOM_SHORE][coastal as usize],
        _ if !rules().ground.hills_and_beaches => cell,
        EXTREME_HILLS => [EXTREME_HILLS_EDGE, EXTREME_HILLS][(sides == [cell; 4]) as usize],
        OCEAN | RIVER | SWAMP => cell,
        _ => [cell, BEACH][coastal as usize],
    }
}

fn land(around: &Around, dice: impl Fn() -> Dice) -> i32 {
    let cell = around.at(0, 0);
    let corners = around.corners();
    if cell != 0 {
        let shrinks = cell != FREEZING && corners.contains(&0) && dice().below(5) == 0;
        return [cell, 0][shrinks as usize];
    }

    if corners == [0; 4] {
        return 0;
    }

    let mut dice = dice();
    let ret = grown(corners, &mut dice);

    [0, ret][(dice.below(3) == 0 || ret == FREEZING) as usize]
}

fn settle(around: &Around, step: Step) -> i32 {
    let cell = around.at(0, 0);
    let sides = around.sides();
    match step {
        Step::Cool if cell == WARM && (sides.contains(&COLD) || sides.contains(&FREEZING)) => LUSH,
        Step::Heat if cell == FREEZING && (sides.contains(&WARM) || sides.contains(&LUSH)) => COLD,
        Step::DeepOcean if cell == 0 && sides == [0; 4] => DEEP_OCEAN as i32,
        Step::Edges => edge(cell as u8, sides.map(|side| side as u8)) as i32,
        Step::Shores => shore(cell as u8, sides.map(|side| side as u8)) as i32,
        Step::OldShores => old_shore(cell as u8, sides.map(|side| side as u8)) as i32,
        Step::Rivers => {
            let kind = |seed: i32| [seed, 2 + (seed & 1)][(seed >= 2) as usize];
            let dry = cell != 0 || !rules().ground.classic;
            [RIVER as i32, -1][(dry && sides.iter().all(|side| kind(*side) == kind(cell))) as usize]
        }
        _ => cell,
    }
}

fn smooth(around: &Around, dice: impl Fn() -> Dice) -> i32 {
    let [north, east, west, south] = around.sides();
    match (west == east, north == south) {
        (true, true) => [west, north][dice().below(2) as usize],
        (true, false) => west,
        (false, true) => north,
        _ => around.at(0, 0),
    }
}

fn edge(cell: u8, sides: [u8; 4]) -> u8 {
    let has = |wanted: &[u8]| sides.iter().any(|side| wanted.contains(side));
    let spreads = sides.iter().all(|side| similar(*side, cell));
    match cell {
        MESA_PLATEAU | MESA_PLATEAU_WOODS if !spreads => MESA,
        MEGA_TAIGA if !spreads => TAIGA,
        DESERT if has(&[ICE_PLAINS]) => EXTREME_HILLS_WOODS,
        SWAMP if has(&[DESERT, COLD_TAIGA, ICE_PLAINS]) => PLAINS,
        SWAMP if has(&[JUNGLE]) => JUNGLE_EDGE,
        _ => cell,
    }
}

fn shore(cell: u8, sides: [u8; 4]) -> u8 {
    let coastal = sides.iter().any(|side| is_ocean(*side));
    let wild = |side: &u8| family(*side) == JUNGLE || [FOREST, TAIGA].contains(side) || is_ocean(*side);
    match cell {
        MUSHROOM_ISLAND => [MUSHROOM_ISLAND, MUSHROOM_SHORE][sides.contains(&OCEAN) as usize],
        _ if family(cell) == JUNGLE && !sides.iter().all(wild) => JUNGLE_EDGE,
        EXTREME_HILLS | EXTREME_HILLS_WOODS if coastal => STONE_BEACH,
        ICE_PLAINS | ICE_MOUNTAINS | COLD_TAIGA | COLD_TAIGA_HILLS | FROZEN_RIVER | ICE_SPIKES | 158 if coastal => {
            COLD_BEACH
        }
        MESA | MESA_PLATEAU_WOODS if coastal => cell,
        MESA | MESA_PLATEAU_WOODS if !sides.iter().all(|side| family(*side) == MESA) => DESERT,
        OCEAN | DEEP_OCEAN | RIVER | SWAMP | EXTREME_HILLS | EXTREME_HILLS_WOODS => cell,
        _ => [cell, BEACH][coastal as usize],
    }
}

fn hills(around: &Around, seed: i32, mut dice: Dice) -> i32 {
    let cell = around.at(0, 0);
    let biome = cell as u8;
    let kind = (seed - 2) % 29;
    if kind == 1 && seed >= 2 && biome != OCEAN {
        return rare_form(biome).unwrap_or(biome) as i32;
    }

    if dice.below(3) != 0 && kind != 0 {
        return cell;
    }

    let hill = hill_form(biome, &mut dice);
    let hill = match kind == 0 && hill != biome {
        true => rare_form(hill).unwrap_or(biome),
        false => hill,
    };
    let same = around.sides().iter().filter(|side| similar(**side as u8, biome)).count();

    [biome, hill][(same >= 3) as usize] as i32
}

fn hill_form(biome: u8, dice: &mut Dice) -> u8 {
    match biome {
        DESERT => DESERT_HILLS,
        FOREST => FOREST_HILLS,
        BIRCH_FOREST => BIRCH_HILLS,
        ROOFED_FOREST => PLAINS,
        TAIGA => TAIGA_HILLS,
        MEGA_TAIGA => MEGA_TAIGA_HILLS,
        COLD_TAIGA => COLD_TAIGA_HILLS,
        PLAINS => [FOREST, FOREST_HILLS][(dice.below(3) == 0) as usize],
        ICE_PLAINS => ICE_MOUNTAINS,
        JUNGLE => JUNGLE_HILLS,
        OCEAN => DEEP_OCEAN,
        EXTREME_HILLS => EXTREME_HILLS_WOODS,
        SAVANNA => SAVANNA_PLATEAU,
        MESA_PLATEAU | MESA_PLATEAU_WOODS => MESA,
        DEEP_OCEAN if dice.below(3) == 0 => [FOREST, PLAINS][(dice.below(2) == 0) as usize],
        _ => biome,
    }
}

fn with_river(land: i32, river: i32) -> i32 {
    let biome = land as u8;
    let sea = biome == OCEAN || is_ocean(biome) && !rules().ground.classic;
    if river != RIVER as i32 || sea {
        return land;
    }

    match biome {
        ICE_PLAINS => FROZEN_RIVER as i32,
        MUSHROOM_ISLAND | MUSHROOM_SHORE => MUSHROOM_SHORE as i32,
        _ => RIVER as i32,
    }
}
