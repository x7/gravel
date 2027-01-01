use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::{fs, io};

use super::chunk::{BIOMES, Chunk, LIGHT_BYTES, SECTION_BLOCKS, Section, UNKNOWN_BIOME};
use super::columns::Columns;
use super::level::write_safely;
use super::light::light_chunk;
use super::position::{BlockPos, ChunkPos};
use super::region::RegionFile;
use crate::data::blocks::BlockState;
use crate::data::items;
use crate::game::block_entity::BlockEntity;
use crate::nbt::{self, Compound, Tag};
use crate::version::{Saves, rules};

const MAX_OPEN: usize = 64;
const NEWEST_FIRST: [Saves; 3] = [Saves::Sections, Saves::Columns, Saves::Files];

type OpenRegions = HashMap<PathBuf, Arc<Mutex<RegionFile>>>;

pub struct Storage {
    folder: PathBuf,
    regions: Mutex<OpenRegions>,
}

pub struct SavedTick {
    pub pos: BlockPos,
    pub block: u16,
    pub delay: i64,
}

fn chunk_index(pos: ChunkPos) -> usize {
    ((pos.z & 31) << 5 | pos.x & 31) as usize
}

fn base_36(value: i32) -> String {
    let digit = |rest: u32| char::from_digit(rest % 36, 36).unwrap();
    let sign = ["", "-"][(value < 0) as usize];
    let places = std::iter::successors(Some(value.unsigned_abs()), |rest| (*rest >= 36).then(|| rest / 36));
    let digits: Vec<char> = places.map(digit).collect();

    sign.chars().chain(digits.into_iter().rev()).collect()
}

fn add_ending(path: &Path, ending: &str) -> PathBuf {
    let mut ret = path.as_os_str().to_owned();
    ret.push(ending);

    ret.into()
}

impl Storage {
    pub fn new(folder: PathBuf) -> Self {
        Storage {
            folder,
            regions: Mutex::default(),
        }
    }

    fn path(&self, pos: ChunkPos, format: Saves) -> PathBuf {
        let region = |ending: &str| self.folder.join(format!("r.{}.{}.{ending}", pos.x >> 5, pos.z >> 5));
        match format {
            Saves::Sections => region("mca"),
            Saves::Columns => region("mcr"),
            Saves::Files => {
                let name = format!("c.{}.{}.dat", base_36(pos.x), base_36(pos.z));
                self.folder.with_file_name(base_36(pos.x & 63)).join(base_36(pos.z & 63)).join(name)
            }
        }
    }

    pub fn back_up(&self, pos: ChunkPos) {
        let path = self.path(pos, rules().saves);
        let copy = add_ending(&path, ".broken");
        if copy.exists() {
            return;
        }

        match fs::copy(&path, &copy) {
            Ok(_) => crate::log::warn(&format!("The old file is kept in {}", copy.display())),
            Err(error) => crate::log::error(&format!("Could not copy {}: {error}", path.display())),
        }
    }

    fn region(&self, path: PathBuf) -> io::Result<Arc<Mutex<RegionFile>>> {
        let mut regions = self.regions.lock().unwrap();
        if let Some(region) = regions.get(&path) {
            return Ok(region.clone());
        }

        if regions.len() >= MAX_OPEN {
            regions.retain(|_, region| Arc::strong_count(region) > 1);
        }

        let region = Arc::new(Mutex::new(RegionFile::open(&path)?));
        regions.insert(path, region.clone());

        Ok(region)
    }

    fn read_root(&self, pos: ChunkPos, format: Saves) -> io::Result<Option<Compound>> {
        let path = self.path(pos, format);
        if !path.exists() {
            return Ok(None);
        }

        match format {
            Saves::Files => nbt::read_gzip(&fs::read(path)?).map(Some),
            _ => self.region(path)?.lock().unwrap().read(chunk_index(pos)),
        }
    }

    pub fn load(&self, pos: ChunkPos, has_sky: bool) -> io::Result<Option<(Chunk, Vec<SavedTick>)>> {
        let mut known = NEWEST_FIRST.into_iter().skip_while(|format| *format != rules().saves);
        let root = known.find_map(|format| self.read_root(pos, format).transpose()).transpose()?;
        let level = root.as_ref().and_then(|root| root.compound("Level"));
        let generated = level.filter(|level| level.int_or("TerrainPopulated", 1) != 0);

        Ok(generated.map(|level| (read_chunk(pos, level, has_sky), read_ticks(level))))
    }

    #[cfg(test)]
    pub fn load_bare(&self, pos: ChunkPos) -> Option<Chunk> {
        let root = self.read_root(pos, rules().saves).ok()??;
        let level = root.compound("Level").filter(|level| level.int_or("TerrainPopulated", 1) == 0)?;

        Some(read_chunk(pos, level, true))
    }

    pub fn save(&self, chunk: &Chunk, ticks: &[(BlockPos, u16, i64)], age: i64) -> io::Result<()> {
        let level = write_chunk(chunk, ticks, age);
        let root = Compound::new().with("Level", level);
        let path = self.path(chunk.pos, rules().saves);

        match rules().saves {
            Saves::Files => write_safely(&path, &nbt::write_gzip(&root)?),
            _ => self.region(path)?.lock().unwrap().write(chunk_index(chunk.pos), &root),
        }
    }
}

fn copy_light(target: &mut [u8; LIGHT_BYTES], source: Option<&[u8]>) -> bool {
    let Some(source) = source.filter(|bytes| bytes.len() == LIGHT_BYTES) else {
        return false;
    };

    target.copy_from_slice(source);

    true
}

fn read_section(compound: &Compound, has_sky: bool) -> Option<(usize, Box<Section>, bool)> {
    let index = compound.int("Y")? as usize;
    let ids = compound.bytes("Blocks").filter(|bytes| bytes.len() == SECTION_BLOCKS)?;
    let metas = compound.bytes("Data").filter(|bytes| bytes.len() == LIGHT_BYTES)?;
    let mut section = Section::empty(has_sky);
    for (idx, id) in ids.iter().enumerate() {
        let meta = metas[idx >> 1] >> ((idx & 1) * 4) & 15;
        section.blocks[idx] = BlockState::new(*id as u16, meta);
    }

    let block_lit = copy_light(&mut section.block_light, compound.bytes("BlockLight"));
    let sky_lit = !has_sky || copy_light(&mut section.sky_light, compound.bytes("SkyLight"));
    section.recount();

    (index < 16).then_some((index, section, block_lit && sky_lit))
}

fn read_chunk(pos: ChunkPos, level: &Compound, has_sky: bool) -> Chunk {
    let columns = Columns::from_nbt(level);
    let mut chunk = match &columns {
        Some(columns) => columns.chunk(pos, has_sky),
        None => Chunk::empty(pos, has_sky),
    };
    let mut lit = level.int_or("LightPopulated", columns.is_some() as i64) != 0;
    for compound in level.list("Sections").iter().filter_map(Tag::as_compound) {
        let Some((index, section, section_lit)) = read_section(compound, has_sky) else {
            continue;
        };
        chunk.sections[index] = (section.filled > 0).then_some(section);
        lit &= section_lit;
    }

    chunk.biomes = level.bytes("Biomes").and_then(|bytes| bytes.try_into().ok()).unwrap_or([UNKNOWN_BIOME; BIOMES]);

    for compound in level.list("TileEntities").iter().filter_map(Tag::as_compound) {
        if let Some((pos, entity)) = BlockEntity::from_nbt(compound) {
            chunk.block_entities.insert(pos, entity);
        }
    }

    chunk.saved_entities = level.list("Entities").iter().filter_map(Tag::as_compound).cloned().collect();
    chunk.inhabited = level.int_or("InhabitedTime", 0);
    chunk.rebuild_heights();
    if !lit {
        light_chunk(&mut chunk);
    }

    chunk
}

fn read_ticks(level: &Compound) -> Vec<SavedTick> {
    let entries = level.list("TileTicks").iter().filter_map(Tag::as_compound);

    entries
        .filter_map(|tick| {
            let block = items::from_saved(tick.get("i")?)? as u16;
            let axis = |name| tick.int(name).map(|value| value as i32);

            Some(SavedTick {
                pos: BlockPos::new(axis("x")?, axis("y")?, axis("z")?),
                block,
                delay: tick.int_or("t", 0),
            })
        })
        .collect()
}

fn write_section(index: usize, section: &Section, has_sky: bool) -> Tag {
    let ids = section.blocks.iter().map(|state| state.id() as u8).collect::<Vec<_>>();
    let metas = section.blocks.as_chunks::<2>().0.iter().map(|pair| pair[0].meta() | (pair[1].meta() << 4));
    let sky = match has_sky {
        true => section.sky_light.to_vec(),
        false => vec![0; LIGHT_BYTES],
    };

    Tag::Compound(
        Compound::new()
            .with("Y", index as i8)
            .with("Blocks", ids)
            .with("Data", metas.collect::<Vec<_>>())
            .with("BlockLight", section.block_light.to_vec())
            .with("SkyLight", sky),
    )
}

fn write_tick(tick: &(BlockPos, u16, i64)) -> Tag {
    let (pos, block, delay) = tick;

    Tag::Compound(
        Compound::new()
            .with("i", items::block_to_saved(*block))
            .with("x", pos.x)
            .with("y", pos.y)
            .with("z", pos.z)
            .with("t", *delay as i32)
            .with("p", 0),
    )
}

fn write_columns(chunk: &Chunk, level: Compound) -> Compound {
    let heights: Vec<u8> = chunk.heights.iter().map(|height| *height as u8).collect();

    Columns::of(chunk).write(level).with("HeightMap", heights)
}

fn write_sections(chunk: &Chunk, level: Compound) -> Compound {
    let sections = chunk.sections.iter().enumerate().filter_map(|(idx, section)| {
        let section = section.as_ref().filter(|section| section.filled > 0)?;
        Some(write_section(idx, section, chunk.has_sky))
    });

    level
        .with("V", 1i8)
        .with("LightPopulated", true)
        .with("InhabitedTime", chunk.inhabited)
        .with("Biomes", chunk.biomes.to_vec())
        .with("HeightMap", chunk.heights.iter().map(|height| *height as i32).collect::<Vec<_>>())
        .with("Sections", sections.collect::<Vec<_>>())
}

fn write_chunk(chunk: &Chunk, ticks: &[(BlockPos, u16, i64)], age: i64) -> Compound {
    let block_entities = chunk.block_entities.iter().map(|(pos, entity)| Tag::Compound(entity.to_nbt(*pos)));
    let entities = chunk.saved_entities.iter().cloned().map(Tag::Compound);

    let level = Compound::new()
        .with("xPos", chunk.pos.x)
        .with("zPos", chunk.pos.z)
        .with("LastUpdate", age)
        .with("TerrainPopulated", true)
        .with("TileEntities", block_entities.collect::<Vec<_>>())
        .with("Entities", entities.collect::<Vec<_>>())
        .with("TileTicks", ticks.iter().map(write_tick).collect::<Vec<_>>());

    match rules().saves {
        Saves::Sections => write_sections(chunk, level),
        Saves::Columns | Saves::Files => write_columns(chunk, level),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_files_are_found_where_old_games_keep_them() {
        let storage = Storage::new("world/region".into());
        let place = |x, z| storage.path(ChunkPos::new(x, z), Saves::Files);
        assert_eq!(place(0, 0), PathBuf::from("world/0/0/c.0.0.dat"));
        assert_eq!(place(70, -1), PathBuf::from("world/6/1r/c.1y.-1.dat"));
        assert_eq!(place(-13, 44), PathBuf::from("world/1f/18/c.-d.18.dat"));
    }
}
