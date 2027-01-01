use bytes::Bytes;

use super::incoming;
use crate::data::blocks::BlockState;
use crate::nbt::Compound;
use crate::net::codec::{Decoded, PacketWriter};
use crate::net::packets::*;
use crate::net::serverbound::Serverbound;
use crate::text;
use crate::version::v1_2_5::wire::{Packets as Newer, cut};
use crate::version::v1_3_2::wire::Packets as Third;
use crate::version::v1_7_10::wire::{CHUNK, shortened};
use crate::world::chunk::Chunk;
use crate::world::columns::{Columns, HEIGHT};
use crate::world::position::{BlockPos, ChunkPos};

pub struct Packets;

impl Wire for Packets {
    fn based_on(&self) -> &dyn Wire {
        &Newer { tells_abilities: false }
    }

    fn split(&self, data: &[u8]) -> Decoded<Option<(usize, usize)>> {
        Ok(incoming::measure(data)?.map(|len| (0, len)))
    }

    fn read(&self, data: &[u8]) -> Decoded<Serverbound> {
        incoming::read(data)
    }

    fn seal(&self, packet: Bytes) -> Bytes {
        Third.seal(packet)
    }

    fn join_game(&self, join: &JoinGame) -> Bytes {
        let writer = PacketWriter::new(0x01).i32(join.entity).string("").i64(join.seed);
        let writer = writer.string(&join.level_type.to_uppercase()).i32(join.mode as i32);

        writer.i8(join.dimension as i8).u8(join.difficulty).u8(HEIGHT as u8).u8(join.max_players).finish()
    }

    fn respawn(&self, dimension: i32, difficulty: u8, mode: u8, level_type: &str, seed: i64) -> Bytes {
        let writer = PacketWriter::new(0x07).i8(dimension as i8).u8(difficulty).u8(mode);

        writer.i16(HEIGHT as i16).i64(seed).string(&level_type.to_uppercase()).finish()
    }

    fn spawn_mob(&self, entity: i32, kind: u8, placed: &Placed, metadata: &Metadata) -> Bytes {
        const HEAD: usize = 20;

        cut(&self.based_on().spawn_mob(entity, kind, placed, metadata), HEAD, 1)
    }

    fn open_window(&self, window: u8, kind: &str, title: &str, slots: u8) -> Bytes {
        const LONGEST: usize = 16;

        let title = shortened(&text::legacy_from_json(title), LONGEST);

        self.based_on().open_window(window, kind, &text::json(&title), slots)
    }

    fn head(&self, _entity: i32, _yaw: i8) -> Bytes {
        Bytes::new()
    }

    fn block_entity(&self, _pos: BlockPos, _action: u8, _data: &Compound) -> Bytes {
        Bytes::new()
    }

    fn chunk(&self, chunk: &Chunk) -> Bytes {
        const WIDTH: u8 = 15;
        const BOTTOM: i16 = 0;

        let writer = PacketWriter::new(CHUNK).i32(chunk.pos.x * 16).i16(BOTTOM).i32(chunk.pos.z * 16);

        writer.u8(WIDTH).u8(HEIGHT as u8 - 1).u8(WIDTH).raw(&Columns::of(chunk).packed()).finish()
    }

    fn multi_block_change(&self, chunk: ChunkPos, changes: &[(BlockPos, BlockState)]) -> Bytes {
        let spot = |pos: &BlockPos| ((pos.x & 15) << 12 | (pos.z & 15) << 8 | pos.y & 255) as u16;
        let writer = PacketWriter::new(0x22).i32(chunk.x).i32(chunk.z).i16(changes.len() as i16);
        let writer = writer.each(changes, |writer, (pos, _)| writer.u16(spot(pos)));
        let writer = writer.each(changes, |writer, (_, state)| writer.u8(state.id() as u8));

        writer.each(changes, |writer, (_, state)| writer.u8(state.meta())).finish()
    }
}
