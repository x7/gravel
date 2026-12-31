use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use super::chunk::{BIOMES, Chunk, LIGHT_BYTES, SECTION_BLOCKS, Section, UNKNOWN_BIOME};
use super::columns::Columns;
use super::light::light_chunk;
use super::position::{BlockPos, ChunkPos};
use super::region::RegionFile;
use crate::data::blocks::BlockState;
use crate::data::items;
use crate::game::block_entity::BlockEntity;
use crate::nbt::{Compound, Tag};
use crate::version::rules;

const MAX_OPEN: usize = 64;
const SECTIONS: &str = "mca";
const COLUMNS: &str = "mcr";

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

fn own_format() -> &'static str {
    [SECTIONS, COLUMNS][rules().saves_columns as usize]
}

fn chunk_index(pos: ChunkPos) -> usize {
    ((pos.z & 31) << 5 | pos.x & 31) as usize
}

impl Storage {
    pub fn new(folder: PathBuf) -> Self {
        Storage {
            folder,
            regions: Mutex::default(),
        }
    }

    fn region_path(&self, pos: ChunkPos, format: &str) -> PathBuf {
        self.folder.join(format!("r.{}.{}.{format}", pos.x >> 5, pos.z >> 5))
    }

    pub fn back_up(&self, pos: ChunkPos) {
        let format = own_format();
        let path = self.region_path(pos, format);
        let copy = path.with_extension(format!("{format}.broken"));
        if copy.exists() {
            return;
        }

        match std::fs::copy(&path, &copy) {
            Ok(_) => crate::log::warn(&format!("The old region is kept in {}", copy.display())),
            Err(error) => crate::log::error(&format!("Could not copy {}: {error}", path.display())),
        }
    }

    fn region(&self, pos: ChunkPos, format: &str) -> io::Result<Arc<Mutex<RegionFile>>> {
        let path = self.region_path(pos, format);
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

    fn read_root(&self, pos: ChunkPos, format: &str) -> io::Result<Option<Compound>> {
        if !self.region_path(pos, format).exists() {
            return Ok(None);
        }

        self.region(pos, format)?.lock().unwrap().read(chunk_index(pos))
    }

    pub fn load(&self, pos: ChunkPos, has_sky: bool) -> io::Result<Option<(Chunk, Vec<SavedTick>)>> {
        let own = self.read_root(pos, own_format())?;
        let root = match own {
            None => self.read_root(pos, COLUMNS)?,
            _ => own,
        };
        let level = root.as_ref().and_then(|root| root.compound("Level"));
        let generated = level.filter(|level| level.int_or("TerrainPopulated", 1) != 0);

        Ok(generated.map(|level| (read_chunk(pos, level, has_sky), read_ticks(level))))
    }

    #[cfg(test)]
    pub fn load_bare(&self, pos: ChunkPos) -> Option<Chunk> {
        let root = self.read_root(pos, own_format()).ok()??;
        let level = root.compound("Level").filter(|level| level.int_or("TerrainPopulated", 1) == 0)?;

        Some(read_chunk(pos, level, true))
    }

    pub fn save(&self, chunk: &Chunk, ticks: &[(BlockPos, u16, i64)], age: i64) -> io::Result<()> {
        let level = write_chunk(chunk, ticks, age);
        let root = Compound::new().with("Level", level);
        let region = self.region(chunk.pos, own_format())?;
        let mut region = region.lock().unwrap();

        region.write(chunk_index(chunk.pos), &root)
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

    match rules().saves_columns {
        true => write_columns(chunk, level),
        false => write_sections(chunk, level),
    }
}
