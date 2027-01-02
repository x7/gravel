use super::biome;
use super::canvas::Canvas;
use super::caves::{cos, sin};

use super::surface::materials;
use super::trees::{COMPASS, Ground};
use crate::data::blocks::{self, BlockState};
use crate::game::block_entity::ContainerKind;
use crate::random::JavaRandom;
use crate::version::rules;
use crate::world::position::{BlockPos, Face, SIDES};

const PACKED_ICE: BlockState = BlockState::new(blocks::PACKED_ICE, 0);

fn jitter(random: &mut JavaRandom, side: i32) -> i32 {
    random.below(side) - random.below(side)
}

fn near(pos: BlockPos, random: &mut JavaRandom) -> BlockPos {
    let (dx, dy, dz) = (jitter(random, 8), jitter(random, 4), jitter(random, 8));

    pos.offset(dx, dy, dz)
}

fn floor(value: f64) -> i32 {
    value.floor() as i32
}

fn is_lit(canvas: &Canvas, pos: BlockPos) -> bool {
    let early = rules().ground.climatic;
    let above = (pos.y..canvas.height(pos.x, pos.z)).map(|y| canvas.block(BlockPos::new(pos.x, y, pos.z)));
    let shade: i32 = above
        .filter(|state| early || !state.is_log() && !state.is_leaves())
        .map(|state| state.opacity() as i32)
        .sum();

    shade <= 7 || !rules().ground.classic
}

fn is_fertile(state: BlockState) -> bool {
    matches!(state.id(), blocks::GRASS | blocks::DIRT | blocks::FARMLAND)
}

fn drop_through(canvas: &Canvas, pos: BlockPos, passes: impl Fn(BlockState) -> bool, lowest: i32) -> BlockPos {
    let mut pos = pos;
    while pos.y > lowest && passes(canvas.block(pos)) {
        pos = pos.down();
    }

    pos
}

pub fn vein(canvas: &mut Canvas, pos: BlockPos, block: BlockState, size: i32, host: u16, random: &mut JavaRandom) {
    let last = size - rules().ground.veins_reach_their_end as i32;
    let lift = [-2, 2][rules().ground.climatic as usize];
    let angle = random.float() * std::f32::consts::PI;
    let (shift_x, shift_z) = (sin(angle) * last as f32 / 8.0, cos(angle) * last as f32 / 8.0);
    let (x, z) = ((pos.x + 8) as f32, (pos.z + 8) as f32);
    let start = [
        (x + shift_x) as f64,
        (pos.y + random.below(3) + lift) as f64,
        (z + shift_z) as f64,
    ];
    let end = [
        (x - shift_x) as f64,
        (pos.y + random.below(3) + lift) as f64,
        (z - shift_z) as f64,
    ];
    for step in 0..size {
        let along = step as f32 / last as f32;
        let middle: [f64; 3] = std::array::from_fn(|axis| start[axis] + (end[axis] - start[axis]) * along as f64);
        let thickness = random.double() * last as f64 / 16.0;
        let radius = ((sin(std::f32::consts::PI * along) + 1.0) as f64 * thickness + 1.0) / 2.0;
        blob(canvas, middle, radius, block, host);
    }
}

fn blob(canvas: &mut Canvas, middle: [f64; 3], radius: f64, block: BlockState, host: u16) {
    let whole = match rules().ground.rounds_to_zero {
        true => |value: f64| value as i32,
        false => floor,
    };
    let low = middle.map(|side| whole(side - radius));
    let high = middle.map(|side| whole(side + radius));
    let skewed = block.id() == blocks::CLAY && rules().ground.skewed_clay;
    let width = [2, 0][skewed as usize];
    let gap = |value: i32, axis: usize| ((value as f64 + 0.5 - middle[axis]) / radius).powi(2);
    for x in (low[0]..=high[0]).filter(|x| gap(*x, 0) < 1.0) {
        for y in (low[1]..=high[1]).filter(|y| gap(x, 0) + gap(*y, 1) < 1.0) {
            let row = (low[width]..=high[width]).filter(|z| gap(x, 0) + gap(y, 1) + gap(*z, 2) < 1.0);
            row.map(|z| BlockPos::new(x, y, z)).for_each(|pos| canvas.replace(pos, host, block));
        }
    }
}

impl Canvas {
    pub fn replace(&mut self, pos: BlockPos, host: u16, block: BlockState) {
        if self.block(pos).id() == host {
            self.set(pos, block);
        }
    }

    pub fn put_in_air(&mut self, pos: BlockPos, state: BlockState) {
        if self.block(pos).is_air() {
            self.set(pos, state);
        }
    }
}

pub fn shore(canvas: &mut Canvas, pos: BlockPos, block: BlockState, size: i32, random: &mut JavaRandom) {
    if !canvas.block(pos).is_water() {
        return;
    }

    let radius = random.below(size - 2) + 2;
    let clay = block.id() == blocks::CLAY;
    let replaces = [blocks::GRASS, blocks::CLAY][clay as usize];
    let deep = [2, 1][clay as usize];
    disc(canvas, pos, radius, deep, block, |old| old.id() == blocks::DIRT || old.id() == replaces);
}

fn disc(
    canvas: &mut Canvas,
    middle: BlockPos,
    radius: i32,
    deep: i32,
    block: BlockState,
    replaces: impl Fn(BlockState) -> bool,
) {
    let side = radius * 2 + 1;
    let around = (0..side * side).map(|idx| (idx / side - radius, idx % side - radius));
    for (dx, dz) in around.filter(|(dx, dz)| dx * dx + dz * dz <= radius * radius) {
        for spot in (-deep..=deep).map(|dy| middle.offset(dx, dy, dz)) {
            if replaces(canvas.block(spot)) {
                canvas.set(spot, block);
            }
        }
    }
}

pub fn flowers(canvas: &mut Canvas, pos: BlockPos, flower: BlockState, random: &mut JavaRandom) {
    for _ in 0..64 {
        let spot = near(pos, random);
        if is_fertile(canvas.block(spot.down())) && is_lit(canvas, spot) {
            canvas.put_in_air(spot, flower);
        }
    }
}

pub fn grass(canvas: &mut Canvas, pos: BlockPos, plant: BlockState, random: &mut JavaRandom) {
    let dead = plant.id() == blocks::DEAD_BUSH;
    let start = drop_through(canvas, pos, |state| state.is_air() || state.is_leaves(), 0);
    for _ in 0..[128, 4][dead as usize] {
        let spot = near(start, random);
        let soil = canvas.block(spot.down());
        let sandy = matches!(soil.id(), blocks::SAND | blocks::HARDENED_CLAY | blocks::STAINED_CLAY | blocks::DIRT);
        if [is_fertile(soil), sandy][dead as usize] && is_lit(canvas, spot) {
            canvas.put_in_air(spot, plant);
        }
    }
}

pub fn mushrooms(canvas: &mut Canvas, pos: BlockPos, mushroom: u16, random: &mut JavaRandom) {
    for _ in 0..64 {
        let spot = near(pos, random);
        let soil = canvas.block(spot.down());
        let likes = soil.id() == blocks::MYCELIUM || soil == BlockState::new(blocks::DIRT, 2);
        let firm = soil.is_cube() || soil.is_leaves();
        if canvas.block(spot).is_air() && (likes || firm && canvas.sky_light(spot) < 13) {
            canvas.set(spot, BlockState::new(mushroom, 0));
        }
    }
}

pub fn flames(canvas: &mut Canvas, pos: BlockPos, random: &mut JavaRandom) {
    for _ in 0..64 {
        let spot = near(pos, random);
        if canvas.block(spot.down()).id() == blocks::NETHERRACK {
            canvas.put_in_air(spot, BlockState::new(blocks::FIRE, 0));
        }
    }
}

pub fn lilies(canvas: &mut Canvas, pos: BlockPos, random: &mut JavaRandom) {
    let start = drop_through(canvas, pos.down(), BlockState::is_air, 0).up();
    for _ in 0..10 {
        let spot = near(start, random);
        let below = canvas.block(spot.down());
        if below.is_water() && below.meta() == 0 {
            canvas.put_in_air(spot, BlockState::new(blocks::WATERLILY, 0));
        }
    }
}

pub fn reeds(canvas: &mut Canvas, pos: BlockPos, random: &mut JavaRandom) {
    for _ in 0..20 {
        let spot = pos.offset(jitter(random, 4), 0, jitter(random, 4));
        let soil = canvas.block(spot.down());
        let wet = |canvas: &Canvas| SIDES.iter().any(|side| canvas.block(spot.down().side(*side)).is_water());
        if !canvas.block(spot).is_air() || !wet(canvas) {
            continue;
        }

        let limit = random.below(3) + 1;
        let height = 2 + random.below(limit);
        let grows = matches!(soil.id(), blocks::GRASS | blocks::DIRT | blocks::SAND | blocks::REEDS);
        for up in (0..height).filter(|_| grows) {
            canvas.set(spot.offset(0, up, 0), BlockState::new(blocks::REEDS, 0));
        }
    }
}

pub fn cacti(canvas: &mut Canvas, pos: BlockPos, random: &mut JavaRandom) {
    for _ in 0..10 {
        let spot = near(pos, random);
        if !canvas.block(spot).is_air() {
            continue;
        }

        let limit = random.below(3) + 1;
        let height = 1 + random.below(limit);
        for up in 0..height {
            let place = spot.offset(0, up, 0);
            let free = SIDES.iter().all(|side| !canvas.block(place.side(*side)).blocks_movement());
            let soil = matches!(canvas.block(place.down()).id(), blocks::SAND | blocks::CACTUS);
            if free && soil {
                canvas.set(place, BlockState::new(blocks::CACTUS, 0));
            }
        }
    }
}

pub fn pumpkins(canvas: &mut Canvas, pos: BlockPos, random: &mut JavaRandom) {
    for _ in 0..64 {
        let spot = near(pos, random);
        if canvas.block(spot).is_air() && canvas.block(spot.down()).id() == blocks::GRASS {
            let facing = rules().ground.pumpkin_faces[random.below(4) as usize];
            canvas.set(spot, BlockState::new(blocks::PUMPKIN, facing));
        }
    }
}

pub fn melons(canvas: &mut Canvas, pos: BlockPos, random: &mut JavaRandom) {
    for _ in 0..64 {
        let spot = near(pos, random);
        let free = canvas.block(spot).is_replaceable();
        if free && canvas.block(spot.down()).id() == blocks::GRASS {
            canvas.set(spot, BlockState::new(blocks::MELON_BLOCK, 0));
        }
    }
}

pub fn vines(canvas: &mut Canvas, pos: BlockPos, random: &mut JavaRandom) {
    let mut spot = pos;
    for y in pos.y..rules().ground.ceiling {
        spot.y = y;
        if !canvas.block(spot).is_air() {
            spot = BlockPos::new(pos.x + jitter(random, 4), y, pos.z + jitter(random, 4));
            continue;
        }

        let holds = |side: &Face| {
            let wall = canvas.block(spot.side(*side));
            wall.is_cube() || wall.is_leaves()
        };
        let walls = [Face::South, Face::North, Face::East, Face::West];
        if let Some(idx) = walls.iter().position(holds) {
            canvas.set(spot, BlockState::new(blocks::VINE, [1, 4, 8, 2][idx]));
        }
    }
}

pub fn tall_plants(canvas: &mut Canvas, pos: BlockPos, kind: u8, random: &mut JavaRandom) -> bool {
    let mut grown = false;
    for _ in 0..64 {
        let spot = near(pos, random);
        let free = canvas.block(spot).is_air() && canvas.block(spot.up()).is_air();
        if free && spot.y < 254 && is_fertile(canvas.block(spot.down())) {
            canvas.set(spot, BlockState::new(blocks::DOUBLE_PLANT, kind));
            canvas.set(spot.up(), BlockState::new(blocks::DOUBLE_PLANT, rules().ground.tall_plant_top));
            grown = true;
        }
    }

    grown
}

pub fn spring(canvas: &mut Canvas, pos: BlockPos, liquid: u16, host: u16) {
    let here = canvas.block(pos);
    let is_host = |pos: BlockPos| canvas.block(pos).id() == host;
    let sides = SIDES.map(|side| pos.side(side));
    let walls = sides.iter().filter(|side| is_host(**side)).count();
    let gaps = sides.iter().filter(|side| canvas.block(**side).is_air()).count();
    let framed = is_host(pos.up()) && is_host(pos.down()) && walls == 3 && gaps == 1;
    if framed && (here.is_air() || here.id() == host) {
        canvas.set(pos, BlockState::new(liquid, 0));
    }
}

pub fn ice_spike(canvas: &mut Canvas, pos: BlockPos, random: &mut JavaRandom) {
    let start = drop_through(canvas, pos, BlockState::is_air, 2);
    if canvas.block(start).id() != blocks::SNOW {
        return;
    }

    let mut base = start.offset(0, random.below(4), 0);
    let height = random.below(4) + 7;
    let width = height / 4 + random.below(2);
    if width > 1 && random.below(60) == 0 {
        base = base.offset(0, 10 + random.below(30), 0);
    }

    for up in 0..height {
        let size = (1.0 - up as f32 / height as f32) * width as f32;
        let reach = size.ceil() as i32;
        let side = reach * 2 + 1;
        for (dx, dz) in (0..side * side).map(|idx| (idx / side - reach, idx % side - reach)) {
            let (x, z) = (dx.abs() as f32 - 0.25, dz.abs() as f32 - 0.25);
            let inside = (dx, dz) == (0, 0) || x * x + z * z <= size * size;
            let edge = dx.abs() == reach || dz.abs() == reach;
            if !inside || edge && random.float() > 0.75 {
                continue;
            }

            freeze_into(canvas, base.offset(dx, up, dz));
            if up != 0 && reach > 1 {
                freeze_into(canvas, base.offset(dx, -up, dz));
            }
        }
    }

    let foot = (width - 1).clamp(0, 1);
    let side = foot * 2 + 1;
    for (dx, dz) in (0..side * side).map(|idx| (idx / side - foot, idx % side - foot)) {
        ice_root(canvas, base.offset(dx, -1, dz), dx.abs() == 1 && dz.abs() == 1, random);
    }
}

fn is_frosty(state: BlockState) -> bool {
    matches!(state.id(), blocks::AIR | blocks::DIRT | blocks::SNOW | blocks::ICE)
}

fn freeze_into(canvas: &mut Canvas, pos: BlockPos) {
    if is_frosty(canvas.block(pos)) {
        canvas.set(pos, PACKED_ICE);
    }
}

fn ice_root(canvas: &mut Canvas, top: BlockPos, corner: bool, random: &mut JavaRandom) {
    let mut pos = top;
    let mut left = [50, 0][corner as usize];
    if corner {
        left = random.below(5);
    }

    while pos.y > 50 && (is_frosty(canvas.block(pos)) || canvas.block(pos) == PACKED_ICE) {
        canvas.set(pos, PACKED_ICE);
        pos = pos.down();
        left -= 1;
        if left <= 0 {
            pos = pos.offset(0, -(random.below(5) + 1), 0);
            left = random.below(5);
        }
    }
}

pub fn ice_path(canvas: &mut Canvas, pos: BlockPos, random: &mut JavaRandom) {
    let start = drop_through(canvas, pos, BlockState::is_air, 2);
    if canvas.block(start).id() != blocks::SNOW {
        return;
    }

    let radius = random.below(2) + 2;
    disc(canvas, start, radius, 1, PACKED_ICE, |old| matches!(old.id(), blocks::DIRT | blocks::SNOW | blocks::ICE));
}

pub fn boulder(canvas: &mut Canvas, pos: BlockPos, random: &mut JavaRandom) {
    let bare = |state: BlockState| !matches!(state.id(), blocks::GRASS | blocks::DIRT | blocks::STONE);
    let mut middle = drop_through(canvas, pos.down(), bare, 2).up();
    if middle.y <= 3 {
        return;
    }

    for _ in 0..3 {
        let [x, y, z] = [(); 3].map(|()| random.below(2));
        let size = (x + y + z) as f32 * 0.333 + 0.5;
        for idx in 0..(x * 2 + 1) * (y * 2 + 1) * (z * 2 + 1) {
            let (dx, rest) = (idx % (x * 2 + 1) - x, idx / (x * 2 + 1));
            let (dy, dz) = (rest % (y * 2 + 1) - y, rest / (y * 2 + 1) - z);
            if (dx * dx + dy * dy + dz * dz) as f32 <= size * size {
                canvas.set(middle.offset(dx, dy, dz), BlockState::new(blocks::MOSSY_COBBLESTONE, 0));
            }
        }

        let [dx, second, third] = [(); 3].map(|()| random.below(2));
        let (dy, dz) = [(second, third), (third, second)][rules().ground.boulders_sink_last as usize];
        let (dx, dy, dz) = (dx - 1, -dy, dz - 1);
        middle = middle.offset(dx, dy, dz);
    }
}

pub fn desert_well(canvas: &mut Canvas, pos: BlockPos) {
    let sandstone = BlockState::new(blocks::SANDSTONE, 0);
    let slab = BlockState::new(blocks::STONE_SLAB, 1);
    let start = drop_through(canvas, pos, BlockState::is_air, 2);
    let square = |radius: i32| (0..(radius * 2 + 1).pow(2)).map(move |idx| (idx, radius * 2 + 1, radius));
    let spots = |radius: i32| square(radius).map(|(idx, side, radius)| (idx / side - radius, idx % side - radius));
    let firm = |(dx, dz): (i32, i32)| (1..=2).any(|down| !canvas.block(start.offset(dx, -down, dz)).is_air());
    if canvas.block(start).id() != blocks::SAND || !spots(2).all(firm) {
        return;
    }

    for (dx, dz) in spots(2) {
        let edge = dx.abs() == 2 || dz.abs() == 2;
        (-1..=0).for_each(|dy| canvas.set(start.offset(dx, dy, dz), sandstone));
        let rim = [BlockState::AIR, sandstone][edge as usize];
        canvas.set(start.offset(dx, 1, dz), rim);
    }

    canvas.set(start, BlockState::new(blocks::FLOWING_WATER, 0));
    for side in SIDES {
        let (dx, _, dz) = side.offset();
        canvas.set(start.side(side), BlockState::new(blocks::FLOWING_WATER, 0));
        canvas.set(start.offset(dx * 2, 1, dz * 2), slab);
    }

    for (dx, dz) in spots(1) {
        let middle = (dx, dz) == (0, 0);
        canvas.set(start.offset(dx, 4, dz), [slab, sandstone][middle as usize]);
        if dx != 0 && dz != 0 {
            (1..=3).for_each(|dy| canvas.set(start.offset(dx, dy, dz), sandstone));
        }
    }
}

fn lake_shape(random: &mut JavaRandom) -> Vec<bool> {
    let mut shape = vec![false; 2048];
    for _ in 0..random.below(4) + 4 {
        let (wide, tall) = (random.double() * 6.0 + 3.0, random.double() * 4.0 + 2.0);
        let deep = random.double() * 6.0 + 3.0;
        let x = random.double() * (16.0 - wide - 2.0) + 1.0 + wide / 2.0;
        let y = random.double() * (8.0 - tall - 4.0) + 2.0 + tall / 2.0;
        let z = random.double() * (16.0 - deep - 2.0) + 1.0 + deep / 2.0;
        for (idx, cell) in shape.iter_mut().enumerate() {
            let place = [idx >> 7, idx & 7, idx >> 3 & 15];
            let gap = |axis: usize, middle: f64, size: f64| ((place[axis] as f64 - middle) / (size / 2.0)).powi(2);
            let inner = (1..15).contains(&place[0]) && (1..7).contains(&place[1]) && (1..15).contains(&place[2]);
            *cell |= inner && gap(0, x, wide) + gap(1, y, tall) + gap(2, z, deep) < 1.0;
        }
    }

    shape
}

pub fn lake(canvas: &mut Canvas, pos: BlockPos, liquid: u16, random: &mut JavaRandom) -> bool {
    let lowest = [5, 0][rules().ground.lakes_reach_bedrock as usize];
    let start = drop_through(canvas, pos.offset(-8, 0, -8), BlockState::is_air, lowest);
    if start.y < lowest {
        return false;
    }

    let base = start.offset(0, -4, 0);
    let shape = lake_shape(random);
    let wet = |x: i32, y: i32, z: i32| {
        let inside = (0..16).contains(&x) && (0..8).contains(&y) && (0..16).contains(&z);
        inside && shape[((x * 16 + z) * 8 + y) as usize]
    };
    let shore = |[x, y, z]: [i32; 3]| {
        let near = wet(x + 1, y, z) || wet(x - 1, y, z) || wet(x, y, z + 1) || wet(x, y, z - 1);
        !wet(x, y, z) && (near || wet(x, y + 1, z) || wet(x, y - 1, z))
    };
    let cells = || (0..2048).map(|idx| [idx >> 7, idx & 7, idx >> 3 & 15]);
    let leaks = cells().filter(|cell| shore(*cell)).any(|[x, y, z]| {
        let state = canvas.block(base.offset(x, y, z));
        y >= 4 && state.is_liquid() || y < 4 && !state.blocks_movement() && state.id() != liquid
    });
    if leaks {
        return false;
    }

    let inside = || cells().filter(|[x, y, z]| wet(*x, *y, *z));
    for [x, y, z] in inside() {
        let fill = [BlockState::new(liquid, 0), BlockState::AIR][(y >= 4) as usize];
        canvas.set(base.offset(x, y, z), fill);
    }

    for [x, y, z] in inside().filter(|cell| cell[1] >= 4) {
        let bed = base.offset(x, y - 1, z);
        if canvas.block(bed).id() == blocks::DIRT && canvas.sky_light(bed.up()) > 0 {
            let (top, _) = materials(canvas.biome(bed.x, bed.z));
            let mycelium = top.id() == blocks::MYCELIUM;
            canvas.set(bed, BlockState::new([blocks::GRASS, blocks::MYCELIUM][mycelium as usize], 0));
        }
    }

    if liquid != blocks::LAVA || !rules().ground.lava_bakes_shores {
        return true;
    }

    for cell in cells().filter(|cell| shore(*cell)) {
        let spot = base.offset(cell[0], cell[1], cell[2]);
        if (cell[1] < 4 || random.below(2) != 0) && canvas.block(spot).blocks_movement() {
            canvas.set(spot, BlockState::new(blocks::STONE, 0));
        }
    }

    true
}

pub fn dungeon(canvas: &mut Canvas, pos: BlockPos, random: &mut JavaRandom) -> bool {
    let (wide, deep) = (random.below(2) + 3, random.below(2) + 3);
    let sides = move || (-wide..=wide).flat_map(move |dx| (-deep..=deep).map(move |dz| (dx, dz)));
    let edge = |dx: i32, dz: i32| dx.abs() == wide || dz.abs() == deep;
    let solid = |canvas: &Canvas, spot: BlockPos| canvas.block(spot).blocks_movement();
    let firm = |up: i32| sides().all(|(dx, dz)| solid(canvas, pos.offset(dx, up, dz)));
    let gap = |dx: i32, dz: i32| (0..2).all(|up| canvas.block(pos.offset(dx, up, dz)).is_air());
    let gaps = sides().filter(|(dx, dz)| edge(*dx, *dz) && gap(*dx, *dz)).count();
    if !firm(-1) || !firm(4) || !(1..=5).contains(&gaps) {
        return false;
    }

    for (dx, up, dz) in sides().flat_map(|(dx, dz)| (-1..=3).rev().map(move |up| (dx, up, dz))) {
        let spot = pos.offset(dx, up, dz);
        if !edge(dx, dz) && up != -1 {
            canvas.set(spot, BlockState::AIR);
            continue;
        }

        if !solid(canvas, spot.down()) {
            canvas.set(spot, BlockState::AIR);
            continue;
        }

        if solid(canvas, spot) {
            let mossy = up == -1 && random.below(4) != 0;
            let wall = [blocks::COBBLESTONE, blocks::MOSSY_COBBLESTONE][mossy as usize];
            canvas.set(spot, BlockState::new(wall, 0));
        }
    }

    for _ in 0..2 {
        add_chest(canvas, pos, (wide, deep), random);
    }

    let mob = ["Skeleton", "Zombie", "Zombie", "Spider"][random.below(4) as usize];
    canvas.set(pos, BlockState::new(blocks::MOB_SPAWNER, 0));
    canvas.plan.spawner(pos, mob);

    true
}

fn add_chest(canvas: &mut Canvas, middle: BlockPos, (wide, deep): (i32, i32), random: &mut JavaRandom) {
    for _ in 0..3 {
        let dx = random.below(wide * 2 - 1) - wide + 1;
        let spot = middle.offset(dx, 0, random.below(deep * 2 - 1) - deep + 1);
        let walls: Vec<_> =
            COMPASS.into_iter().filter(|side| canvas.block(spot.side(*side)).blocks_movement()).collect();
        if !canvas.block(spot).is_air() || walls.len() != 1 {
            continue;
        }

        let chest = BlockState::new(blocks::CHEST, walls[0].opposite() as u8);
        let mut slots = vec![None; 27];
        (rules().rooms.stock_dungeon)(&mut slots, random);
        match rules().basics.chests_turn {
            true => line_up(canvas, spot, walls[0], chest),
            false => canvas.set(spot, chest.with_meta(0)),
        }

        canvas.plan.container(spot, ContainerKind::Chest, slots);
        return;
    }
}

fn line_up(canvas: &mut Canvas, spot: BlockPos, side: Face, chest: BlockState) {
    canvas.set(spot, chest);
    let other = canvas.block(spot.side(side));
    if other.id() != blocks::CHEST {
        return;
    }

    let (across, plain) = match side {
        Face::North | Face::South => ([Face::West, Face::East], Face::East),
        _ => ([Face::North, Face::South], Face::South),
    };
    let kept = across.into_iter().find(|face| *face as u8 == other.meta());
    let chest = BlockState::new(blocks::CHEST, kept.unwrap_or(plain) as u8);
    canvas.set(spot, chest);
    canvas.set(spot.side(side), chest);
}

pub fn is_dry(biome: u8) -> bool {
    matches!(biome, biome::DESERT | biome::DESERT_HILLS)
}
