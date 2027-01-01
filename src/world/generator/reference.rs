use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use super::canvas::{Canvas, tiles};
use super::end::EndIsland;
use super::layers::{Area, Layers};
use super::nether::Nether;
use super::overworld::Overworld;
use super::stages::Terrain;
use super::structures::{Bounds, Labelled, NETHER, OVERWORLD, Site, Structures, labelled};
use crate::data::blocks::{self, BlockState};
use crate::version::{Saves, rules};
use crate::world::chunk::Chunk;
use crate::world::level::Level;
use crate::world::position::{BlockPos, ChunkPos};
use crate::world::storage::Storage;

type Swaps = BTreeMap<(BlockState, BlockState), (usize, i32, i32, i32)>;

struct Reference {
    seed: i64,
    spawn: BlockPos,
    pending: Vec<(BlockPos, u16)>,
    chunks: Vec<Chunk>,
    bare: Vec<Chunk>,
}

type Differences = BTreeMap<(BlockState, BlockState), usize>;

fn references(part: &str) -> Vec<Reference> {
    let folder = std::env::var("GRAVEL_REFERENCE").expect("set GRAVEL_REFERENCE to a folder of 1.8 servers");
    let servers = std::fs::read_dir(folder).unwrap().flatten().map(|entry| entry.path());

    servers
        .filter(|server| server.join(part).exists())
        .map(|server| read_reference(&server, part))
        .collect()
}

fn in_folder(folder: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).collect()
}

fn lone_chunks(world: &Path) -> Vec<ChunkPos> {
    let files = in_folder(world).into_iter().flat_map(|part| in_folder(&part)).flat_map(|part| in_folder(&part));
    let place = |path: PathBuf| {
        let name = path.file_name()?.to_str()?;
        let parts: Vec<&str> = name.strip_prefix("c.")?.strip_suffix(".dat")?.split('.').collect();
        let number = |idx: usize| i32::from_str_radix(parts.get(idx)?, 36).ok();

        Some(ChunkPos::new(number(0)?, number(1)?))
    };

    files.filter_map(place).collect()
}

fn positions(regions: &Path) -> Vec<ChunkPos> {
    if rules().saves == Saves::Files {
        return lone_chunks(regions.parent().unwrap());
    }

    let names = std::fs::read_dir(regions).unwrap().flatten().map(|entry| entry.file_name());
    let corner = |name: String| {
        let mut parts = name.split('.').skip(1).map(|part| part.parse::<i32>().ok());
        Some((parts.next()??, parts.next()??))
    };
    let corners: Vec<(i32, i32)> = names.filter_map(|name| corner(name.into_string().ok()?)).collect();

    corners
        .into_iter()
        .flat_map(|(x, z)| (0..1024).map(move |idx| ChunkPos::new(x * 32 + idx % 32, z * 32 + idx / 32)))
        .collect()
}

fn read_reference(server: &Path, part: &str) -> Reference {
    let regions: PathBuf = server.join(part);
    let level = Level::load(&server.join("world")).unwrap().unwrap();
    let seed = level.seed;
    let storage = Storage::new(regions.clone());
    let places = positions(&regions);
    let loaded = places.iter().filter_map(|pos| storage.load(*pos, true).unwrap());
    let (mut chunks, ticks): (Vec<Chunk>, Vec<_>) = loaded.unzip();
    if rules().saves != Saves::Sections {
        let world = Overworld::new(seed, false);
        chunks.iter_mut().for_each(|chunk| chunk.biomes = world.biomes(chunk.pos));
    }

    Reference {
        seed,
        spawn: level.spawn.unwrap(),
        pending: ticks.into_iter().flatten().map(|tick| (tick.pos, tick.block)).collect(),
        chunks,
        bare: places.iter().filter_map(|pos| storage.load_bare(*pos)).collect(),
    }
}

#[test]
#[ignore = "needs worlds made by a 1.8 server"]
fn biomes_match() {
    for reference in references("world/region") {
        let layers = Layers::new(reference.seed);
        let mut wrong = BTreeMap::new();
        for chunk in &reference.chunks {
            let area = Area {
                x: chunk.pos.x * 16,
                z: chunk.pos.z * 16,
                width: 16,
                depth: 16,
            };
            let ours = layers.fine(area);
            for (ours, theirs) in ours.into_iter().zip(chunk.biomes).filter(|(ours, theirs)| ours != theirs) {
                *wrong.entry((theirs, ours)).or_insert(0) += 1;
            }
        }

        let mut kinds: Vec<u8> = reference.chunks.iter().flat_map(|chunk| chunk.biomes).collect();
        kinds.sort();
        kinds.dedup();
        println!("seed {}: {} chunks, biomes {kinds:?}, wrong {wrong:?}", reference.seed, reference.chunks.len());
        assert!(wrong.is_empty());
    }
}

const REPLAY_REACH: i32 = 12;

fn plain(state: BlockState) -> BlockState {
    match state.id() {
        _ if state.is_leaves() => state.with_meta(state.meta() & 3),
        _ if state.is_water() => BlockState::new(blocks::WATER, 0),
        _ if state.is_lava() => BlockState::new(blocks::LAVA, 0),
        _ => state,
    }
}

fn compare(ours: &Chunk, theirs: &Chunk, found: &mut Differences) {
    for idx in 0..65536usize {
        let (x, y, z) = (idx & 15, (idx >> 8) as i32, idx >> 4 & 15);
        let pair = (plain(theirs.block(x, y, z)), plain(ours.block(x, y, z)));
        if pair.0 != pair.1 {
            *found.entry(pair).or_insert(0) += 1;
        }
    }
}

fn report(name: &str, seed: i64, count: usize, found: &Differences) {
    let mut kinds: Vec<_> = found.iter().collect();
    kinds.sort_by_key(|(_, count)| std::cmp::Reverse(**count));
    let total: usize = found.values().sum();
    println!("{name} {seed}: {count} chunks, {total} wrong ({:.4}%)", total as f64 / count as f64 / 655.36);
    for ((theirs, ours), count) in kinds.into_iter().take(14) {
        let show = |state: &BlockState| format!("{}:{}", state.info().name, state.meta());
        println!("  {count:6} {} made as {}", show(theirs), show(ours));
    }
}

#[test]
#[ignore = "needs worlds made by a 1.8 server"]
fn bare_terrain_matches() {
    for reference in references("world/region") {
        let world = Overworld::new(reference.seed, true);
        let mut found = Differences::new();
        reference.bare.iter().for_each(|theirs| compare(&world.bare(theirs.pos), theirs, &mut found));
        report("bare", reference.seed, reference.bare.len(), &found);
    }
}

fn is_ore(state: BlockState) -> bool {
    let id = state.id();

    state.meta() > 0 && id == blocks::STONE || matches!(id, 14..=16 | 21 | 56 | 73 | 129)
}

fn replay(world: &Overworld, known: &HashMap<ChunkPos, &Chunk>) -> HashMap<ChunkPos, Chunk> {
    let low = *known.keys().next().unwrap();
    let high = low;
    let low = known.keys().fold(low, |low, pos| ChunkPos::new(low.x.min(pos.x), low.z.min(pos.z)));
    let high = known.keys().fold(high, |high, pos| ChunkPos::new(high.x.max(pos.x), high.z.max(pos.z)));
    let side = (high.x - low.x).max(high.z - low.z) + 2;
    let mut canvas = Canvas::new(low, side, |pos| world.built(pos));
    let mut origins: Vec<ChunkPos> = known.keys().copied().collect();
    origins.sort();
    for origin in origins {
        canvas.corner = BlockPos::new(origin.x * 16, 0, origin.z * 16);
        let (mut random, village) = world.resume(origin);
        world.decorate(&mut canvas, &mut random, village);
    }

    canvas.into_chunks().into_iter().map(|chunk| (chunk.pos, chunk)).collect()
}

fn judge(name: &str, replayed: bool) {
    std::thread::scope(|scope| {
        for reference in references("world/region") {
            scope.spawn(move || judge_world(name, replayed, &reference));
        }
    });
}

fn judge_world(name: &str, replayed: bool, reference: &Reference) {
    static PRINTING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let world = Overworld::new(reference.seed, true);
    let center = world.find_spawn().chunk();
    let close = |pos: ChunkPos| (pos.x - center.x).abs().max((pos.z - center.z).abs()) <= REPLAY_REACH;
    let used = reference.chunks.iter().filter(|chunk| !replayed || close(chunk.pos));
    let known: HashMap<ChunkPos, &Chunk> = used.map(|chunk| (chunk.pos, chunk)).collect();
    let whole = |pos: ChunkPos| pos.around(1).all(|near| known.contains_key(&near));
    let inner: Vec<ChunkPos> = known.keys().copied().filter(|pos| whole(*pos)).collect();
    let mut ours = match replayed {
        true => replay(&world, &known),
        false => inner.iter().map(|pos| (*pos, world.generate(*pos))).collect(),
    };
    ours.retain(|pos, _| whole(*pos));
    let mut found = Differences::new();
    let mut perfect = 0;
    for pos in &inner {
        let before: usize = found.values().sum();
        compare(&ours[pos], known[pos], &mut found);
        perfect += (found.values().sum::<usize>() == before) as usize;
    }

    let _printing = PRINTING.lock();
    let loose = reference.pending.iter().filter(|(_, block)| matches!(*block, blocks::SAND | blocks::GRAVEL));
    let near = |pos: &BlockPos| {
        known
            .get(&pos.chunk())
            .map(|chunk| chunk.block(pos.x as usize & 15, pos.y - 1, pos.z as usize & 15))
    };
    let hanging = loose.clone().filter(|(pos, _)| near(pos).is_some_and(|below| below.is_air()));
    println!("{} loose blocks waiting to fall, {} over air", loose.count(), hanging.count());
    report(name, reference.seed, inner.len(), &found);
    println!("  {perfect} chunks without any difference");
    if replayed {
        grade_tiles(&ours, &known);
        grade_chests(&ours, &known);
    }
}

#[test]
#[ignore = "needs worlds made by a 1.8 server"]
fn finished_world_matches() {
    judge("finished", false);
}

#[test]
#[ignore = "needs worlds made by a 1.8 server"]
fn replayed_world_matches() {
    judge("replayed", true);
}

fn grade_tiles(ours: &HashMap<ChunkPos, Chunk>, known: &HashMap<ChunkPos, &Chunk>) {
    let mut grades: BTreeMap<u8, [usize; 4]> = BTreeMap::new();
    let mut synced: BTreeMap<u8, Swaps> = BTreeMap::new();
    let mut examples: BTreeMap<u8, Vec<(ChunkPos, usize, usize)>> = BTreeMap::new();
    let mut origins: Vec<&ChunkPos> = ours.keys().collect();
    origins.sort();
    for origin in origins {
        let parts = tiles(*origin);
        if !parts.iter().all(|pos| ours.contains_key(pos)) {
            continue;
        }

        let (mut ores, mut rest) = (0, 0);
        let mut kinds = BTreeMap::new();
        let biome = known[&parts[3]].biomes[0];
        for idx in 0..65536i32 {
            let (x, y, z) = (origin.x * 16 + 8 + (idx & 15), idx >> 8, origin.z * 16 + 8 + (idx >> 4 & 15));
            let (pos, x, z) = (ChunkPos::new(x >> 4, z >> 4), x as usize & 15, z as usize & 15);
            let pair = [plain(ours[&pos].block(x, y, z)), plain(known[&pos].block(x, y, z))];
            let ore = pair.iter().any(|state| is_ore(*state));
            ores += (pair[0] != pair[1] && ore) as usize;
            rest += (pair[0] != pair[1] && !ore) as usize;
            if pair[0] != pair[1] && !ore {
                kinds.entry((pair[1], pair[0])).or_insert((0, x as i32 + pos.x * 16, y, z as i32 + pos.z * 16)).0 += 1;
            }
        }

        let dry = |state: &BlockState| {
            let moves = matches!(state.id(), blocks::SAND | blocks::GRAVEL | blocks::OBSIDIAN);

            !state.is_liquid() && !moves
        };
        let real: usize = kinds.iter().filter(|(pair, _)| dry(&pair.0) && dry(&pair.1)).map(|(_, spot)| spot.0).sum();
        if ores < 20 && real > 5 {
            let mut lost: Vec<_> = kinds.iter().filter(|(pair, _)| dry(&pair.0) && dry(&pair.1)).collect();
            lost.sort_by_key(|(_, spot)| std::cmp::Reverse(spot.0));
            let show = |state: &BlockState| format!("{}:{}", state.info().name, state.meta());
            let list = lost.iter().take(9).map(|((theirs, ours), spot)| {
                format!("{} {}<{} {},{},{}", spot.0, show(theirs), show(ours), spot.1, spot.2, spot.3)
            });
            println!("LOST b{biome} {} {}: {ores} {}", origin.x, origin.z, list.collect::<Vec<_>>().join("; "));
        }

        if ores == 0 {
            for (pair, (count, x, y, z)) in kinds {
                let total = synced.entry(biome).or_default().entry(pair).or_insert((0, x, y, z));
                total.0 += count;
            }
        }

        let grade = grades.entry(biome).or_default();
        grade[0] += 1;
        grade[1] += (ores == 0) as usize;
        grade[2] += (ores == 0 && rest == 0) as usize;
        grade[3] += rest;
        if rest + ores > 0 {
            examples.entry(biome).or_default().push((*origin, ores, rest));
        }
    }

    for (biome, [all, ores, perfect, rest]) in grades {
        println!(
            "  biome {biome}: {all} tiles, ores right in {ores}, all right in {perfect}, {rest} other blocks wrong"
        );
        for (origin, ores, rest) in examples.get(&biome).into_iter().flatten().filter(|tile| tile.1 > 20).take(9) {
            println!("    tile {} {}: {ores} ores, {rest} others", origin.x, origin.z);
        }

        let mut kinds: Vec<_> = synced.remove(&biome).unwrap_or_default().into_iter().collect();
        kinds.sort_by_key(|(_, spot)| std::cmp::Reverse(spot.0));
        for ((theirs, ours), (count, x, y, z)) in kinds.into_iter().take(12) {
            let show = |state: BlockState| format!("{}:{}", state.info().name, state.meta());
            println!("    {count:5} {} made as {}  at {x} {y} {z}", show(theirs), show(ours));
        }
    }
}

fn judge_shape(name: &str, part: &str, shape: impl Fn(i64) -> Box<dyn Fn(ChunkPos) -> Chunk>) {
    for reference in references(part) {
        let make = shape(reference.seed);
        let (mut found, mut whole) = (Differences::new(), Differences::new());
        reference.bare.iter().for_each(|theirs| compare(&make(theirs.pos), theirs, &mut found));
        reference.chunks.iter().for_each(|theirs| compare(&make(theirs.pos), theirs, &mut whole));
        report(&format!("{name} bare"), reference.seed, reference.bare.len(), &found);
        report(&format!("{name} finished"), reference.seed, reference.chunks.len(), &whole);
    }
}

#[test]
#[ignore = "needs worlds made by a 1.8 server"]
fn nether_matches() {
    judge_shape("nether", "world_nether/DIM-1/region", |seed| {
        let world = Nether::new(seed, false);
        Box::new(move |pos| world.shape(pos))
    });
}

#[test]
#[ignore = "needs worlds made by a 1.8 server"]
fn end_matches() {
    judge_shape("end", "world_the_end/DIM1/region", |seed| {
        let world = EndIsland::new(seed, false);
        Box::new(move |pos| world.shape(pos))
    });
}

fn middle_of(chunks: &[Chunk], wanted: u16) -> Option<(usize, i32, i32)> {
    let holds = |chunk: &Chunk| {
        chunk.sections.iter().flatten().any(|part| part.blocks.iter().any(|state| state.id() == wanted))
    };
    let found: Vec<ChunkPos> = chunks.iter().filter(|chunk| holds(chunk)).map(|chunk| chunk.pos).collect();
    let average = |side: fn(&ChunkPos) -> i32| found.iter().map(side).sum::<i32>() * 16 / found.len().max(1) as i32;

    (!found.is_empty()).then(|| (found.len(), average(|pos| pos.x), average(|pos| pos.z)))
}

#[test]
#[ignore = "needs worlds made by a 1.8 server"]
fn structures_and_spawn_match() {
    for reference in references("world/region") {
        let world = Overworld::new(reference.seed, true);
        println!("spawn {:?}, real {:?}", world.find_spawn(), reference.spawn);
        let ours: Vec<Chunk> = reference.chunks.iter().map(|chunk| world.generate(chunk.pos)).collect();
        for block in [
            blocks::FENCE,
            blocks::PRISMARINE,
            blocks::MOB_SPAWNER,
            blocks::STONE_BRICK,
        ] {
            println!("  {block}: ours {:?}, real {:?}", middle_of(&ours, block), middle_of(&reference.chunks, block));
        }
    }

    for reference in references("world_nether/DIM-1/region") {
        let world = Nether::new(reference.seed, true);
        let ours: Vec<Chunk> = reference.chunks.iter().map(|chunk| world.generate(chunk.pos)).collect();
        let brick = blocks::NETHER_BRICK;
        println!("fortress ours {:?}, real {:?}", middle_of(&ours, brick), middle_of(&reference.chunks, brick));
    }
}

#[test]
#[ignore = "prints the structures around the spawn of a seed"]
fn list_structures() {
    let seed = std::env::var("GRAVEL_SEED").map_or(12, |seed| seed.parse().unwrap());
    let world = Overworld::new(seed, true);
    println!("spawn {:?}", world.find_spawn());
    for (kind, pos) in Structures::new(seed, OVERWORLD).nearest(150, &world) {
        let (x, z) = (pos.x * 16 + 8, pos.z * 16 + 8);
        println!("{kind:?} {x} {} {z} biome {}", world.surface(x, z).0, world.biome(x, z));
    }

    for (kind, pos) in Structures::new(seed, NETHER).nearest(40, &Nether::new(seed, true)) {
        println!("{kind:?} {} 64 {}", pos.x * 16 + 8, pos.z * 16 + 8);
    }
}

#[test]
#[ignore = "measures the speed"]
fn speed() {
    let world = Overworld::new(12, true);
    let start = std::time::Instant::now();
    ChunkPos::new(40, 40).around(12).for_each(|pos| drop(world.generate(pos)));
    println!("overworld {:?} for 625 chunks", start.elapsed());
    let nether = Nether::new(12, true);
    let start = std::time::Instant::now();
    ChunkPos::new(40, 40).around(12).for_each(|pos| drop(nether.generate(pos)));
    println!("nether {:?} for 625 chunks", start.elapsed());
}

#[derive(Default)]
struct Grade {
    rooms: usize,
    cells: usize,
    chests: [usize; 2],
    wrong: BTreeMap<([i32; 3], BlockState, BlockState), usize>,
}

fn stacks(chunk: &Chunk, pos: BlockPos) -> Option<Vec<String>> {
    let slots = chunk.block_entities.get(&pos).and_then(|entity| entity.slots())?;
    let full = slots.iter().enumerate().filter_map(|(idx, slot)| slot.as_ref().map(|stack| (idx, stack)));

    Some(
        full.map(|(idx, stack)| format!("{idx}:{}x{} {:?}", stack.id, stack.count, stack.stored_enchantments()))
            .collect(),
    )
}

fn grade_chests(ours: &HashMap<ChunkPos, Chunk>, known: &HashMap<ChunkPos, &Chunk>) {
    let mut chests = [0, 0];
    for (pos, made) in ours {
        let real = known[pos];
        let spots: BTreeSet<BlockPos> = made.block_entities.keys().chain(real.block_entities.keys()).copied().collect();
        for spot in spots {
            let (made, real) = (stacks(made, spot), stacks(real, spot));
            chests[(made == real) as usize] += (made.is_some() || real.is_some()) as usize;
            if made != real {
                println!("LOOT {spot:?}\n  real {real:?}\n  ours {made:?}");
            }
        }
    }

    println!("  chests: {} right, {} wrong", chests[1], chests[0]);
}

fn is_whole(bounds: &Bounds, known: &HashMap<ChunkPos, Chunk>) -> bool {
    let (low, high) = (bounds.low.chunk(), bounds.high.chunk());
    let mut around = (low.x - 1..=high.x + 1).flat_map(|x| (low.z - 1..=high.z + 1).map(move |z| ChunkPos::new(x, z)));

    around.all(|pos| known.contains_key(&pos))
}

fn grade_room(ours: &Chunk, theirs: &Chunk, pos: BlockPos, spot: [i32; 3], grade: &mut Grade) {
    let block = |chunk: &Chunk| plain(chunk.block(pos.x as usize & 15, pos.y, pos.z as usize & 15));
    let (made, real) = (block(ours), block(theirs));
    grade.cells += 1;
    if made != real {
        *grade.wrong.entry((spot, real, made)).or_default() += 1;
    }

    let (made, real) = (stacks(ours, pos), stacks(theirs, pos));
    if made.is_some() || real.is_some() {
        grade.chests[(made == real) as usize] += 1;
        if made != real {
            println!("LOOT {pos:?} {spot:?}\n  real {real:?}\n  ours {made:?}");
        }
    }
}

fn grade_rooms(server: &Path, part: &str, make: impl Fn(ChunkPos) -> Chunk, list: Vec<Labelled>) {
    if !server.join(part).exists() {
        return;
    }

    let storage = Storage::new(server.join(part));
    let load = |pos: ChunkPos| storage.load(pos, true).unwrap().map(|found| (pos, found.0));
    let known: HashMap<ChunkPos, Chunk> = positions(&server.join(part)).into_iter().filter_map(load).collect();
    let mut ours: HashMap<ChunkPos, Chunk> = HashMap::new();
    let mut grades: BTreeMap<String, Grade> = BTreeMap::new();
    for (label, bounds, facing) in list.into_iter().filter(|room| is_whole(&room.1, &known)) {
        let grade = grades.entry(label).or_default();
        grade.rooms += 1;
        let before: usize = grade.wrong.values().sum();
        for pos in bounds.cells() {
            let made = ours.entry(pos.chunk()).or_insert_with(|| make(pos.chunk()));
            grade_room(made, &known[&pos.chunk()], pos, bounds.local(facing, pos), grade);
        }

        let lost = grade.wrong.values().sum::<usize>() - before;
        if lost * 5 > bounds.cells().count() {
            println!("SHIFTED {lost} at {:?} {:?} {facing:?}", bounds.low, bounds.high);
        }
    }

    let cells: usize = grades.values().map(|grade| grade.cells).sum();
    let mut lost = 0;
    for (label, grade) in grades {
        let total: usize = grade.wrong.values().sum();
        lost += total;
        let [bad, good] = grade.chests;
        println!("R {part} {label}: {} rooms, {total} of {} wrong", grade.rooms, grade.cells);
        println!("CHESTS {label}: {good} right, {bad} wrong");
        let mut wrong: Vec<_> = grade.wrong.into_iter().collect();
        wrong.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        let show = |state: BlockState| format!("{}:{}", state.info().name, state.meta());
        let list = wrong.into_iter().take(12);
        let list = list.map(|((spot, real, made), count)| format!("{count}x {spot:?} {}<{}", show(real), show(made)));
        println!("R     {}", list.collect::<Vec<_>>().join("; "));
    }

    assert!(lost * 20 <= cells, "{server:?}: {lost} of {cells} blocks wrong");
}

#[test]
#[ignore = "needs worlds made by a 1.8 server"]
fn rooms_look_right() {
    let folder = std::env::var("GRAVEL_REFERENCE").unwrap();
    let only = std::env::var("ROOMS").unwrap_or_default();
    std::thread::scope(|scope| {
        for server in std::fs::read_dir(folder).unwrap().flatten().map(|entry| entry.path()) {
            if !server.join("world/region").exists() || !server.to_string_lossy().contains(&only) {
                continue;
            }

            scope.spawn(move || {
                let level = Level::load(&server.join("world")).unwrap().unwrap();
                let (seed, spawn) = (level.seed, level.spawn.unwrap());
                let world = Overworld::new(seed, true);
                let list = labelled(seed, OVERWORLD, spawn.chunk(), &world);
                grade_rooms(&server, "world/region", |pos| world.generate(pos), list);
                let nether = Nether::new(seed, true);
                let middle = spawn.chunk();
                let list = labelled(seed, NETHER, middle, &nether);
                grade_rooms(&server, "world_nether/DIM-1/region", |pos| nether.generate(pos), list);
            });
        }
    });
}
