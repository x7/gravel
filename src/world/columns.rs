use super::chunk::{Chunk, SECTION_BLOCKS, Section, nibble, section_index, set_nibble};
use super::position::ChunkPos;
use crate::data::blocks::BlockState;
use crate::nbt::Compound;

pub const HEIGHT: usize = 128;
const CELLS: usize = 256 * HEIGHT;
const NAMES: [&str; 4] = ["Blocks", "Data", "BlockLight", "SkyLight"];

pub struct Columns {
    parts: [Vec<u8>; 4],
}

fn spot(cell: usize) -> [usize; 3] {
    [cell >> 11, cell & 127, cell >> 7 & 15]
}

fn squeeze(value: impl Fn(usize) -> u8) -> Vec<u8> {
    (0..CELLS / 2).map(|idx| value(idx * 2) | value(idx * 2 + 1) << 4).collect()
}

impl Columns {
    pub fn of(chunk: &Chunk) -> Self {
        let state = |cell: usize| {
            let [x, y, z] = spot(cell);
            chunk.block(x, y as i32, z)
        };
        let block_light = |cell: usize| {
            let [x, y, z] = spot(cell);
            chunk.block_light(x, y as i32, z)
        };
        let sky_light = |cell: usize| {
            let [x, y, z] = spot(cell);
            chunk.sky_light(x, y as i32, z)
        };

        Columns {
            parts: [
                (0..CELLS).map(|cell| state(cell).id() as u8).collect(),
                squeeze(|cell| state(cell).meta()),
                squeeze(block_light),
                squeeze(sky_light),
            ],
        }
    }

    pub fn packed(&self) -> Vec<u8> {
        self.parts.concat()
    }

    pub fn from_nbt(level: &Compound) -> Option<Self> {
        let part = |idx: usize, len: usize| level.bytes(NAMES[idx]).filter(|bytes| bytes.len() == len);
        let half = |idx: usize| part(idx, CELLS / 2).map(<[u8]>::to_vec);

        Some(Columns {
            parts: [part(0, CELLS)?.to_vec(), half(1)?, half(2)?, half(3)?],
        })
    }

    pub fn write(self, level: Compound) -> Compound {
        NAMES.into_iter().zip(self.parts).fold(level, |level, (name, part)| level.with(name, part))
    }

    fn section(&self, bottom: usize, has_sky: bool) -> Box<Section> {
        let [ids, metas, block_light, sky_light] = &self.parts;
        let mut section = Section::empty(has_sky);
        for idx in 0..SECTION_BLOCKS {
            let (x, y, z) = (idx & 15, idx >> 8, idx >> 4 & 15);
            let (from, to) = (x << 11 | z << 7 | (bottom + y), section_index(x, y, z));
            section.blocks[to] = BlockState::new(ids[from] as u16, nibble(metas, from));
            set_nibble(&mut section.block_light, to, nibble(block_light, from));
            set_nibble(&mut section.sky_light, to, nibble(sky_light, from) * has_sky as u8);
        }

        section.recount();

        section
    }

    pub fn chunk(&self, pos: ChunkPos, has_sky: bool) -> Chunk {
        let mut chunk = Chunk::empty(pos, has_sky);
        for (idx, slot) in chunk.sections.iter_mut().take(HEIGHT / 16).enumerate() {
            let section = self.section(idx * 16, has_sky);
            *slot = (section.filled > 0).then_some(section);
        }

        chunk
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::blocks;
    use crate::world::light::light_chunk;

    #[test]
    fn columns_come_back_as_the_same_chunk() {
        let mut chunk = Chunk::empty(ChunkPos::new(3, -4), true);
        chunk.set_block(1, 0, 2, BlockState::new(blocks::BEDROCK, 0));
        chunk.set_block(15, 127, 0, BlockState::new(blocks::WOOL, 14));
        chunk.set_block(7, 64, 9, BlockState::new(blocks::GLOWSTONE, 0));
        light_chunk(&mut chunk);

        let level = Columns::of(&chunk).write(Compound::new());
        let back = Columns::from_nbt(&level).unwrap().chunk(chunk.pos, true);
        for (ours, theirs) in chunk.sections.iter().zip(&back.sections) {
            let (ours, theirs) = (ours.as_ref(), theirs.as_ref());
            assert_eq!(ours.map(|part| part.blocks), theirs.map(|part| part.blocks));
            assert_eq!(ours.map(|part| part.block_light), theirs.map(|part| part.block_light));
            assert_eq!(ours.map(|part| part.sky_light), theirs.map(|part| part.sky_light));
        }
    }

    #[test]
    fn columns_are_stacked_by_height() {
        let mut chunk = Chunk::empty(ChunkPos::new(0, 0), true);
        chunk.set_block(2, 5, 3, BlockState::new(blocks::WOOL, 7));
        let packed = Columns::of(&chunk).packed();
        let cell = 2 << 11 | 3 << 7 | 5;
        assert_eq!(packed.len(), CELLS * 5 / 2);
        assert_eq!(packed[cell], blocks::WOOL as u8);
        assert_eq!(packed[CELLS + cell / 2], 7 << 4);
    }
}
