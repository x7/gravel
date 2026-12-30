use std::collections::HashMap;

use bytes::Bytes;

use super::position::{BlockPos, ChunkPos};
use crate::data::blocks::BlockState;
use crate::game::block_entity::BlockEntity;
use crate::nbt::Compound;
use crate::net::codec::PacketWriter;

pub const SECTION_BLOCKS: usize = 4096;
pub const LIGHT_BYTES: usize = 2048;

#[derive(Clone)]
pub struct Section {
    pub blocks: [BlockState; SECTION_BLOCKS],
    pub block_light: [u8; LIGHT_BYTES],
    pub sky_light: [u8; LIGHT_BYTES],
    pub filled: u16,
}

#[derive(Clone)]
pub struct Chunk {
    pub pos: ChunkPos,
    pub sections: [Option<Box<Section>>; 16],
    pub biomes: [u8; 256],
    pub heights: [u16; 256],
    pub block_entities: HashMap<BlockPos, BlockEntity>,
    pub saved_entities: Vec<Compound>,
    pub has_sky: bool,
    pub dirty: bool,
    pub inhabited: i64,
}

fn section_index(x: usize, y: usize, z: usize) -> usize {
    (y & 15) << 8 | z << 4 | x
}

fn nibble(data: &[u8; LIGHT_BYTES], index: usize) -> u8 {
    data[index >> 1] >> ((index & 1) * 4) & 15
}

fn set_nibble(data: &mut [u8; LIGHT_BYTES], index: usize, value: u8) {
    let shift = (index & 1) * 4;
    let byte = &mut data[index >> 1];
    *byte = *byte & !(15 << shift) | value << shift;
}

impl Section {
    pub fn empty(has_sky: bool) -> Box<Self> {
        let sky = match has_sky {
            true => 0xff,
            false => 0,
        };

        Box::new(Section {
            blocks: [BlockState::AIR; SECTION_BLOCKS],
            block_light: [0; LIGHT_BYTES],
            sky_light: [sky; LIGHT_BYTES],
            filled: 0,
        })
    }

    pub fn recount(&mut self) {
        self.filled = self.blocks.iter().filter(|state| !state.is_air()).count() as u16;
    }
}

impl Chunk {
    pub fn empty(pos: ChunkPos, has_sky: bool) -> Self {
        Chunk {
            pos,
            sections: Default::default(),
            biomes: [1; 256],
            heights: [0; 256],
            block_entities: HashMap::new(),
            saved_entities: Vec::new(),
            has_sky,
            dirty: false,
            inhabited: 0,
        }
    }

    pub fn block(&self, x: usize, y: i32, z: usize) -> BlockState {
        if !(0..256).contains(&y) {
            return BlockState::AIR;
        }

        let section = &self.sections[y as usize >> 4];

        section.as_ref().map_or(BlockState::AIR, |section| section.blocks[section_index(x, y as usize, z)])
    }

    pub fn set_block(&mut self, x: usize, y: i32, z: usize, state: BlockState) {
        if !(0..256).contains(&y) {
            return;
        }

        let y = y as usize;
        let slot = &mut self.sections[y >> 4];
        if slot.is_none() && state.is_air() {
            return;
        }

        if slot.is_none() {
            let fresh = self.fresh_section(y & !15);
            self.sections[y >> 4] = Some(fresh);
        }

        let section = self.sections[y >> 4].as_mut().unwrap();
        let cell = &mut section.blocks[section_index(x, y, z)];
        section.filled += (cell.is_air() && !state.is_air()) as u16;
        section.filled -= (!cell.is_air() && state.is_air()) as u16;
        *cell = state;
        self.dirty = true;
        self.update_height(x, y, z, state);
    }

    fn fresh_section(&self, bottom: usize) -> Box<Section> {
        let mut section = Section::empty(self.has_sky);
        let buried = |cell: &usize| bottom + (cell >> 8) < self.heights[cell & 255] as usize;
        for cell in (0..SECTION_BLOCKS).filter(buried) {
            set_nibble(&mut section.sky_light, cell, 0);
        }

        section
    }

    fn update_height(&mut self, x: usize, y: usize, z: usize, state: BlockState) {
        let height = self.heights[z << 4 | x] as usize;
        if state.opacity() > 0 && y >= height {
            self.heights[z << 4 | x] = y as u16 + 1;
        }

        if state.opacity() == 0 && y + 1 == height {
            self.heights[z << 4 | x] = self.find_height(x, y, z);
        }
    }

    fn find_height(&self, x: usize, below: usize, z: usize) -> u16 {
        let found = (0..below).rev().find(|y| self.block(x, *y as i32, z).opacity() > 0);

        found.map_or(0, |y| y as u16 + 1)
    }

    pub fn rebuild_heights(&mut self) {
        for idx in 0..256 {
            self.heights[idx] = self.find_height(idx & 15, 256, idx >> 4);
        }
    }

    pub fn height(&self, x: usize, z: usize) -> i32 {
        self.heights[z << 4 | x] as i32
    }

    pub fn sky_light(&self, x: usize, y: i32, z: usize) -> u8 {
        if !self.has_sky {
            return 0;
        }

        if y > 255 {
            return 15;
        }

        let section = self.sections[(y.max(0) as usize) >> 4].as_ref();
        let above_ground = (y >= self.height(x, z)) as u8 * 15;

        section.map_or(above_ground, |section| nibble(&section.sky_light, section_index(x, y.max(0) as usize, z)))
    }

    pub fn block_light(&self, x: usize, y: i32, z: usize) -> u8 {
        if !(0..256).contains(&y) {
            return 0;
        }

        let section = self.sections[y as usize >> 4].as_ref();

        section.map_or(0, |section| nibble(&section.block_light, section_index(x, y as usize, z)))
    }

    pub fn set_light(&mut self, sky: bool, x: usize, y: i32, z: usize, level: u8) -> bool {
        let Some(section) = &mut self.sections[y as usize >> 4] else {
            return false;
        };

        let data = match sky {
            true => &mut section.sky_light,
            false => &mut section.block_light,
        };
        set_nibble(data, section_index(x, y as usize, z), level);

        true
    }

    fn mask(&self) -> u16 {
        let bits = self.sections.iter().enumerate().filter(|(_, section)| section.is_some());

        bits.fold(0, |mask, (idx, _)| mask | 1 << idx)
    }

    pub fn packet(&self) -> Bytes {
        let mask = self.mask();
        let mut data = Vec::with_capacity(mask.count_ones() as usize * 12288 + 256);
        for section in self.sections.iter().flatten() {
            let start = data.len();
            data.resize(start + SECTION_BLOCKS * 2, 0);
            let pairs = data[start..].as_chunks_mut::<2>().0;
            pairs.iter_mut().zip(&section.blocks).for_each(|(pair, state)| *pair = state.0.to_le_bytes());
        }

        for section in self.sections.iter().flatten() {
            data.extend(section.block_light);
        }

        for section in self.sections.iter().flatten().filter(|_| self.has_sky) {
            data.extend(section.sky_light);
        }

        data.extend(self.biomes);
        let writer = PacketWriter::new(0x21).i32(self.pos.x).i32(self.pos.z).bool(true).u16(mask);

        writer.byte_array(&data).finish()
    }

    pub fn unload_packet(pos: ChunkPos) -> Bytes {
        PacketWriter::new(0x21).i32(pos.x).i32(pos.z).bool(true).u16(0).varint(0).finish()
    }
}
