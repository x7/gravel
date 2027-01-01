use std::f32::consts::PI;
use std::sync::LazyLock;

use super::surface::{materials, sandstone_under};
use crate::data::blocks::{self, BlockState};
use crate::random::JavaRandom;
use crate::version::rules;
use crate::world::chunk::Chunk;
use crate::world::position::ChunkPos;

const REACH: i32 = 8;
const LAVA_LEVEL: i32 = 10;

static SINES: LazyLock<Vec<f32>> = LazyLock::new(|| {
    let angles = (0..65536).map(|step| step as f64 * std::f64::consts::PI * 2.0 / 65536.0);

    angles.map(|angle| angle.sin() as f32).collect()
});

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Cave,
    Ravine,
    NetherCave,
}

#[derive(Clone, Copy)]
struct Tunnel {
    kind: Kind,
    spot: [f64; 3],
    width: f32,
    yaw: f32,
    pitch: f32,
    step: i32,
    length: i32,
    squash: f64,
}

struct Digger<'a> {
    chunk: &'a mut Chunk,
    ribs: Vec<f32>,
}

enum Reach {
    TooFar,
    Missed,
    Dug,
}

struct Hollow {
    kind: Kind,
    spot: [f64; 3],
    wide: f64,
    tall: f64,
}

pub fn sin(angle: f32) -> f32 {
    SINES[((angle * 10430.378) as i32 & 65535) as usize]
}

pub fn cos(angle: f32) -> f32 {
    SINES[((angle * 10430.378 + 16384.0) as i32 & 65535) as usize]
}

pub fn carve(chunk: &mut Chunk, seed: i64) {
    let mut digger = Digger {
        chunk,
        ribs: Vec::new(),
    };
    digger.each_origin(seed, Digger::caves);
    if !rules().ground.climatic {
        digger.each_origin(seed, Digger::ravine);
    }
}

pub fn carve_nether(chunk: &mut Chunk, seed: i64) {
    let mut digger = Digger {
        chunk,
        ribs: Vec::new(),
    };
    digger.each_origin(seed, Digger::nether_caves);
}

fn swerve(random: &mut JavaRandom, amount: f32) -> f32 {
    (random.float() - random.float()) * random.float() * amount
}

fn shares_dice(kind: Kind) -> bool {
    let nether = kind == Kind::NetherCave && rules().ground.nether_caves_share_dice;

    nether || kind == Kind::Cave && rules().ground.climatic
}

impl Digger<'_> {
    fn each_origin(&mut self, seed: i64, dig: fn(&mut Self, ChunkPos, &mut JavaRandom)) {
        let origins = self.chunk.pos;
        let dice = [JavaRandom::for_chunk, JavaRandom::for_features][rules().ground.climatic as usize];
        for idx in 0..(REACH * 2 + 1).pow(2) {
            let (dx, dz) = (idx / (REACH * 2 + 1) - REACH, idx % (REACH * 2 + 1) - REACH);
            let origin = ChunkPos::new(origins.x + dx, origins.z + dz);
            dig(self, origin, &mut dice(seed, origin.x, origin.z));
        }
    }

    fn caves(&mut self, origin: ChunkPos, random: &mut JavaRandom) {
        let (most, chance) = [(15, 7), (40, 15)][rules().ground.classic as usize];
        let limit = random.below(most) + 1;
        let limit = random.below(limit) + 1;
        let count = random.below(limit);
        let count = [0, count][(random.below(chance) == 0) as usize];
        for _ in 0..count {
            let x = (origin.x * 16 + random.below(16)) as f64;
            let depth = random.below(120) + 8;
            let y = random.below(depth) as f64;
            let spot = [x, y, (origin.z * 16 + random.below(16)) as f64];
            self.cave_system(Kind::Cave, spot, random);
        }
    }

    fn nether_caves(&mut self, origin: ChunkPos, random: &mut JavaRandom) {
        let limit = random.below(10) + 1;
        let limit = random.below(limit) + 1;
        let count = random.below(limit);
        let count = [0, count][(random.below(5) == 0) as usize];
        for _ in 0..count {
            let x = (origin.x * 16 + random.below(16)) as f64;
            let spot = [x, random.below(128) as f64, (origin.z * 16 + random.below(16)) as f64];
            self.cave_system(Kind::NetherCave, spot, random);
        }
    }

    fn cave_system(&mut self, kind: Kind, spot: [f64; 3], random: &mut JavaRandom) {
        let mut tunnels = 1;
        if random.below(4) == 0 {
            let early = shares_dice(kind).then(|| random.float());
            let seed = random.long();
            let size = early.unwrap_or_else(|| random.float());
            let room = Tunnel {
                kind,
                spot,
                width: 1.0 + size * 6.0,
                yaw: 0.0,
                pitch: 0.0,
                step: -1,
                length: -1,
                squash: 0.5,
            };
            self.tunnel(room, seed, random);
            tunnels += random.below(4);
        }

        for _ in 0..tunnels {
            let yaw = random.float() * PI * 2.0;
            let pitch = (random.float() - 0.5) * 2.0 / 8.0;
            let mut width = random.float() * 2.0 + random.float();
            if kind == Kind::Cave && !rules().ground.climatic && random.below(10) == 0 {
                width *= random.float() * random.float() * 3.0 + 1.0;
            }

            let (width, squash) = match kind {
                Kind::NetherCave => (width * 2.0, 0.5),
                _ => (width, 1.0),
            };
            let tunnel = Tunnel {
                kind,
                spot,
                width,
                yaw,
                pitch,
                step: 0,
                length: 0,
                squash,
            };
            self.tunnel(tunnel, random.long(), random);
        }
    }

    fn ravine(&mut self, origin: ChunkPos, random: &mut JavaRandom) {
        if random.below(50) != 0 {
            return;
        }

        let x = (origin.x * 16 + random.below(16)) as f64;
        let depth = random.below(40) + 8;
        let y = (random.below(depth) + 20) as f64;
        let spot = [x, y, (origin.z * 16 + random.below(16)) as f64];
        let yaw = random.float() * PI * 2.0;
        let pitch = (random.float() - 0.5) * 2.0 / 8.0;
        let width = (random.float() * 2.0 + random.float()) * 2.0;
        let tunnel = Tunnel {
            kind: Kind::Ravine,
            spot,
            width,
            yaw,
            pitch,
            step: 0,
            length: 0,
            squash: 3.0,
        };
        self.tunnel(tunnel, random.long(), random);
    }

    fn grow_ribs(&mut self, random: &mut JavaRandom) {
        let mut rib = 1.0;
        self.ribs.clear();
        for y in 0..rules().ground.ceiling {
            if y == 0 || random.below(3) == 0 {
                rib = 1.0 + random.float() * random.float();
            }

            self.ribs.push(rib * rib);
        }
    }

    fn tunnel(&mut self, mut tunnel: Tunnel, seed: i64, shared: &mut JavaRandom) {
        let mut random = JavaRandom::new(seed);
        if tunnel.length <= 0 {
            let limit = REACH * 16 - 16;
            tunnel.length = limit - random.below(limit / 4);
        }

        let room = tunnel.step == -1;
        if room {
            tunnel.step = tunnel.length / 2;
        }

        let ravine = tunnel.kind == Kind::Ravine;
        let split = match ravine {
            true => -1,
            false => random.below(tunnel.length / 2) + tunnel.length / 4,
        };
        let steep = !ravine && random.below(6) == 0;
        if ravine {
            self.grow_ribs(&mut random);
        }

        let (keep, turn) = match tunnel.kind {
            Kind::Ravine => (0.7, 0.05),
            _ => ([0.7, 0.92][steep as usize], 0.1),
        };
        let (pitch_keep, yaw_keep) = [(0.9, 0.75), (0.8, 0.5)][ravine as usize];
        let (mut yaw_drift, mut pitch_drift) = (0.0f32, 0.0f32);
        while tunnel.step < tunnel.length {
            let bulge = sin(tunnel.step as f32 * PI / tunnel.length as f32) * tunnel.width;
            let mut wide = 1.5 + bulge as f64;
            let mut tall = wide * tunnel.squash;
            if ravine {
                wide *= random.float() as f64 * 0.25 + 0.75;
                tall *= random.float() as f64 * 0.25 + 0.75;
            }

            let level = cos(tunnel.pitch);
            tunnel.spot[0] += (cos(tunnel.yaw) * level) as f64;
            tunnel.spot[1] += sin(tunnel.pitch) as f64;
            tunnel.spot[2] += (sin(tunnel.yaw) * level) as f64;
            tunnel.pitch = tunnel.pitch * keep + pitch_drift * turn;
            tunnel.yaw += yaw_drift * turn;
            pitch_drift = pitch_drift * pitch_keep + swerve(&mut random, 2.0);
            yaw_drift = yaw_drift * yaw_keep + swerve(&mut random, 4.0);
            if !room && tunnel.step == split && tunnel.width > 1.0 {
                return self.fork(tunnel, &mut random, shared);
            }

            tunnel.step += 1;
            if !room && random.below(4) == 0 {
                continue;
            }

            match self.reach(&tunnel, wide, tall) {
                Reach::TooFar => return,
                Reach::Dug if room => return,
                _ => {}
            }
        }
    }

    fn fork(&mut self, parent: Tunnel, random: &mut JavaRandom, shared: &mut JavaRandom) {
        for turn in [-PI / 2.0, PI / 2.0] {
            let seed = match shares_dice(parent.kind) {
                true => shared.long(),
                false => random.long(),
            };
            let branch = Tunnel {
                width: random.float() * 0.5 + 0.5,
                yaw: parent.yaw + turn,
                pitch: parent.pitch / 3.0,
                squash: [1.0, parent.squash][(parent.kind == Kind::Ravine) as usize],
                ..parent
            };
            self.tunnel(branch, seed, shared);
        }
    }

    fn reach(&mut self, tunnel: &Tunnel, wide: f64, tall: f64) -> Reach {
        let [x, _, z] = tunnel.spot;
        let (middle_x, middle_z) = ((self.chunk.pos.x * 16 + 8) as f64, (self.chunk.pos.z * 16 + 8) as f64);
        let (dx, dz) = (x - middle_x, z - middle_z);
        let left = (tunnel.length - tunnel.step + 1) as f64;
        let limit = (tunnel.width + 2.0 + 16.0) as f64;
        if dx * dx + dz * dz - left * left > limit * limit {
            return Reach::TooFar;
        }

        let edge = 16.0 + wide * 2.0;
        let hollow = Hollow {
            kind: tunnel.kind,
            spot: tunnel.spot,
            wide,
            tall,
        };
        match dx.abs() <= edge && dz.abs() <= edge && self.hollow(&hollow) {
            true => Reach::Dug,
            false => Reach::Missed,
        }
    }

    fn hollow(&mut self, hollow: &Hollow) -> bool {
        let Hollow { kind, spot, wide, tall } = *hollow;
        let (left, back) = (self.chunk.pos.x * 16, self.chunk.pos.z * 16);
        let range = |middle: f64, size: f64, low: i32, high: i32, base: i32| {
            let from = (middle - size).floor() as i32 - base - 1;
            let to = (middle + size).floor() as i32 - base + 1;
            (from.max(low), to.min(high))
        };
        let (x0, x1) = range(spot[0], wide, 0, 16, left);
        let roof = [rules().ground.ceiling, 128][(kind == Kind::NetherCave) as usize] - 8;
        let (y0, y1) = range(spot[1], tall, 1, roof, 0);
        let (z0, z1) = range(spot[2], wide, 0, 16, back);
        if self.floods(kind, [x0, y0, z0], [x1, y1, z1]) {
            return false;
        }

        for idx in 0..(x1 - x0).max(0) * (z1 - z0).max(0) {
            let (x, z) = (x0 + idx / (z1 - z0), z0 + idx % (z1 - z0));
            let dx = ((x + left) as f64 + 0.5 - spot[0]) / wide;
            let dz = ((z + back) as f64 + 0.5 - spot[2]) / wide;
            if dx * dx + dz * dz < 1.0 {
                self.hollow_column(hollow, (x as usize, z as usize), (y0, y1), (dx, dz));
            }
        }

        true
    }

    fn floods(&self, kind: Kind, low: [i32; 3], high: [i32; 3]) -> bool {
        let liquid = |state: BlockState| match kind {
            Kind::NetherCave => state.is_lava(),
            _ => state.is_water(),
        };
        let (wide, deep) = ((high[0] - low[0]).max(0), (high[2] - low[2]).max(0));

        (0..wide * deep).any(|idx| {
            let (x, z) = (low[0] + idx / deep, low[2] + idx % deep);
            let edge = x == low[0] || x == high[0] - 1 || z == low[2] || z == high[2] - 1;
            let wet = |y: i32| liquid(self.chunk.block(x as usize, y, z as usize));
            match edge {
                true => (low[1] - 1..=high[1] + 1).any(wet),
                false => wet(high[1] + 1) || wet(low[1] - 1),
            }
        })
    }

    fn hollow_column(
        &mut self,
        hollow: &Hollow,
        (x, z): (usize, usize),
        (low, high): (i32, i32),
        (dx, dz): (f64, f64),
    ) {
        let mut grassy = false;
        let flat = dx * dx + dz * dz;
        for y in (low + 1..=high).rev() {
            let dy = ((y - 1) as f64 + 0.5 - hollow.spot[1]) / hollow.tall;
            let inside = match hollow.kind {
                Kind::Ravine => flat * self.ribs[y as usize - 1] as f64 + dy * dy / 6.0 < 1.0,
                _ => dy > -0.7 && flat + dy * dy < 1.0,
            };
            if !inside {
                continue;
            }

            let block = self.chunk.block(x, y, z);
            if hollow.kind == Kind::NetherCave {
                self.open_nether(x, y, z, block);
                continue;
            }

            let mycelium = hollow.kind == Kind::Cave && block.id() == blocks::MYCELIUM;
            grassy |= block.id() == blocks::GRASS || mycelium;
            self.open(hollow.kind, [x, y as usize, z], block, grassy);
        }
    }

    fn open_nether(&mut self, x: usize, y: i32, z: usize, block: BlockState) {
        if matches!(block.id(), blocks::NETHERRACK | blocks::DIRT | blocks::GRASS) {
            self.chunk.set_block(x, y, z, BlockState::AIR);
        }
    }

    fn open(&mut self, kind: Kind, [x, y, z]: [usize; 3], block: BlockState, grassy: bool) {
        let y = y as i32;
        let above = self.chunk.block(x, y + 1, z);
        let (top, _) = materials(self.chunk.biomes[z << 4 | x]);
        let diggable = match block.id() {
            blocks::STONE | blocks::DIRT | blocks::GRASS => true,
            _ if !rules().ground.digs_any_soil => false,
            _ if kind == Kind::Ravine => false,
            blocks::HARDENED_CLAY | blocks::STAINED_CLAY | blocks::SANDSTONE | blocks::RED_SANDSTONE => true,
            blocks::MYCELIUM | blocks::SNOW_LAYER => true,
            blocks::SAND | blocks::GRAVEL if !above.is_water() => true,
            _ => false,
        };
        if !diggable {
            return;
        }

        if y - 1 < LAVA_LEVEL {
            let lava = [blocks::LAVA, blocks::FLOWING_LAVA][(kind == Kind::Ravine) as usize];
            return self.chunk.set_block(x, y, z, BlockState::new(lava, 0));
        }

        self.chunk.set_block(x, y, z, BlockState::AIR);
        if rules().ground.digs_any_soil && kind == Kind::Cave && above.id() == blocks::SAND {
            self.chunk.set_block(x, y + 1, z, BlockState::new(sandstone_under(above), 0));
        }

        if grassy && self.chunk.block(x, y - 1, z).id() == blocks::DIRT {
            self.chunk.set_block(x, y - 1, z, top);
        }
    }
}
