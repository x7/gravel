use std::collections::VecDeque;

use super::World;
use super::chunk::Chunk;
use super::position::{BlockPos, ChunkPos, FACES, Face, SIDES};

#[derive(Clone, Copy, PartialEq)]
pub enum LightKind {
    Sky,
    Block,
}

pub trait LightSpace {
    fn level(&self, kind: LightKind, pos: BlockPos) -> Option<u8>;
    fn set_level(&mut self, kind: LightKind, pos: BlockPos, level: u8) -> bool;
    fn opacity(&self, pos: BlockPos) -> u8;
    fn emission(&self, pos: BlockPos) -> u8;
}

fn next_level(kind: LightKind, level: u8, face: Face, opacity: u8) -> u8 {
    if kind == LightKind::Sky && level == 15 && face == Face::Down && opacity == 0 {
        return 15;
    }

    level.saturating_sub(opacity.max(1))
}

fn spread(space: &mut impl LightSpace, kind: LightKind, mut queue: VecDeque<BlockPos>) {
    while let Some(pos) = queue.pop_front() {
        let level = space.level(kind, pos).unwrap_or(0);
        if level <= 1 {
            continue;
        }

        for face in FACES {
            let side = pos.side(face);
            let Some(current) = space.level(kind, side) else {
                continue;
            };

            let wanted = next_level(kind, level, face, space.opacity(side));
            if wanted > current && space.set_level(kind, side, wanted) {
                queue.push_back(side);
            }
        }
    }
}

fn darken(space: &mut impl LightSpace, kind: LightKind, start: BlockPos, old: u8) -> VecDeque<BlockPos> {
    let mut edges = VecDeque::new();
    let mut queue = VecDeque::from([(start, old)]);
    space.set_level(kind, start, 0);
    while let Some((pos, level)) = queue.pop_front() {
        for face in FACES {
            let side = pos.side(face);
            let current = space.level(kind, side).unwrap_or(0);
            if current == 0 {
                continue;
            }

            let falls = kind == LightKind::Sky && face == Face::Down && level == 15 && current == 15;
            if current >= level && !falls {
                edges.push_back(side);
                continue;
            }

            space.set_level(kind, side, 0);
            queue.push_back((side, current));
            if kind == LightKind::Block && space.emission(side) > 0 {
                space.set_level(kind, side, space.emission(side));
                edges.push_back(side);
            }
        }
    }

    edges
}

fn relight(space: &mut impl LightSpace, kind: LightKind, pos: BlockPos) {
    let Some(old) = space.level(kind, pos) else {
        return;
    };

    let mut edges = darken(space, kind, pos, old);
    let source = match kind {
        LightKind::Block => space.emission(pos),
        LightKind::Sky => (pos.y == 255 && space.opacity(pos) == 0) as u8 * 15,
    };
    space.set_level(kind, pos, source);
    edges.push_back(pos);
    edges.extend(FACES.map(|face| pos.side(face)));
    spread(space, kind, edges);
}

impl LightSpace for World {
    fn level(&self, kind: LightKind, pos: BlockPos) -> Option<u8> {
        if pos.y < 0 || pos.y > 256 {
            return None;
        }

        if pos.y == 256 {
            return Some((kind == LightKind::Sky && self.has_sky()) as u8 * 15);
        }

        let chunk = self.chunk(pos.chunk())?;
        let (x, z) = (pos.x as usize & 15, pos.z as usize & 15);

        Some(match kind {
            LightKind::Sky => chunk.sky_light(x, pos.y, z),
            LightKind::Block => chunk.block_light(x, pos.y, z),
        })
    }

    fn set_level(&mut self, kind: LightKind, pos: BlockPos, level: u8) -> bool {
        if !(0..256).contains(&pos.y) {
            return false;
        }

        let Some(chunk) = self.chunk_mut(pos.chunk()) else {
            return false;
        };

        chunk.set_light(kind == LightKind::Sky, pos.x as usize & 15, pos.y, pos.z as usize & 15, level)
    }

    fn opacity(&self, pos: BlockPos) -> u8 {
        self.block(pos).opacity()
    }

    fn emission(&self, pos: BlockPos) -> u8 {
        self.block(pos).light()
    }
}

struct Column<'a>(&'a mut Chunk);

impl LightSpace for Column<'_> {
    fn level(&self, kind: LightKind, pos: BlockPos) -> Option<u8> {
        if !(0..256).contains(&pos.y) || pos.chunk() != ChunkPos::new(0, 0) {
            return None;
        }

        let (x, z) = (pos.x as usize, pos.z as usize);

        Some(match kind {
            LightKind::Sky => self.0.sky_light(x, pos.y, z),
            LightKind::Block => self.0.block_light(x, pos.y, z),
        })
    }

    fn set_level(&mut self, kind: LightKind, pos: BlockPos, level: u8) -> bool {
        self.0.set_light(kind == LightKind::Sky, pos.x as usize, pos.y, pos.z as usize, level)
    }

    fn opacity(&self, pos: BlockPos) -> u8 {
        self.0.block(pos.x as usize, pos.y, pos.z as usize).opacity()
    }

    fn emission(&self, pos: BlockPos) -> u8 {
        self.0.block(pos.x as usize, pos.y, pos.z as usize).light()
    }
}

pub fn light_chunk(chunk: &mut Chunk) {
    chunk.rebuild_heights();
    for section in chunk.sections.iter_mut().flatten() {
        section.block_light.fill(0);
        section.sky_light.fill(0);
    }

    let lamps = light_sources(chunk);
    let mut column = Column(chunk);
    for pos in &lamps {
        let level = column.emission(*pos);
        column.set_level(LightKind::Block, *pos, level);
    }

    spread(&mut column, LightKind::Block, lamps);
    if column.0.has_sky {
        let lit = open_sky(&mut column);
        spread(&mut column, LightKind::Sky, lit);
    }
}

fn light_sources(chunk: &Chunk) -> VecDeque<BlockPos> {
    let mut ret = VecDeque::new();
    for (idx, section) in chunk.sections.iter().enumerate() {
        let Some(section) = section else {
            continue;
        };

        let lamps = section.blocks.iter().enumerate().filter(|(_, state)| state.light() > 0);
        ret.extend(
            lamps
                .map(|(cell, _)| BlockPos::new(cell as i32 & 15, (idx << 4 | cell >> 8) as i32, cell as i32 >> 4 & 15)),
        );
    }

    ret
}

fn open_sky(column: &mut Column) -> VecDeque<BlockPos> {
    let mut lit = VecDeque::new();
    let top = column.0.sections.iter().rposition(Option::is_some).map_or(0, |idx| idx as i32 * 16 + 16);
    for idx in 0..256 {
        let (x, z) = (idx & 15, idx >> 4);
        let height = column.0.height(x as usize, z as usize);
        let around = SIDES.map(|face| {
            let side = BlockPos::new(x, 0, z).side(face);
            let inside = side.chunk() == ChunkPos::new(0, 0);
            inside as i32 * column.0.height(side.x as usize & 15, side.z as usize & 15)
        });
        let shaded = around.into_iter().max().unwrap_or(0).max(height + 1);
        for y in height..top {
            let pos = BlockPos::new(x, y, z);
            column.set_level(LightKind::Sky, pos, 15);
            if y < shaded {
                lit.push_back(pos);
            }
        }
    }

    lit
}

impl World {
    pub fn update_light(&mut self, pos: BlockPos) {
        relight(self, LightKind::Block, pos);
        if self.has_sky() {
            relight(self, LightKind::Sky, pos);
        }
    }

    pub fn join_light(&mut self, pos: ChunkPos) {
        for face in SIDES {
            let (dx, _, dz) = face.offset();
            let neighbour = ChunkPos::new(pos.x + dx, pos.z + dz);
            if self.chunk(neighbour).is_none() {
                continue;
            }

            self.join_edge(LightKind::Block, pos, face);
            if self.has_sky() {
                self.join_edge(LightKind::Sky, pos, face);
            }
        }
    }

    fn join_edge(&mut self, kind: LightKind, pos: ChunkPos, face: Face) {
        let mut queue = VecDeque::new();
        let top = self.top_section(pos).max(self.top_section(pos_beside(pos, face)));
        for idx in 0..16 * top {
            let inner = edge_cell(pos, face, idx & 15, idx >> 4);
            let outer = inner.side(face);
            let here = self.level(kind, inner).unwrap_or(0);
            let there = self.level(kind, outer).unwrap_or(0);
            if here > there + 1 {
                queue.push_back(inner);
            }

            if there > here + 1 {
                queue.push_back(outer);
            }
        }

        spread(self, kind, queue);
    }

    fn top_section(&self, pos: ChunkPos) -> i32 {
        let filled = self.chunk(pos).and_then(|chunk| chunk.sections.iter().rposition(Option::is_some));

        filled.map_or(0, |idx| idx as i32 * 16 + 16)
    }
}

fn pos_beside(pos: ChunkPos, face: Face) -> ChunkPos {
    let (dx, _, dz) = face.offset();

    ChunkPos::new(pos.x + dx, pos.z + dz)
}

fn edge_cell(pos: ChunkPos, face: Face, along: i32, y: i32) -> BlockPos {
    let (x, z) = (pos.x << 4, pos.z << 4);
    match face {
        Face::North => BlockPos::new(x + along, y, z),
        Face::South => BlockPos::new(x + along, y, z + 15),
        Face::West => BlockPos::new(x, y, z + along),
        _ => BlockPos::new(x + 15, y, z + along),
    }
}
