use bytes::Bytes;

use super::incoming;
use crate::net::codec::{Decoded, PacketWriter};
use crate::net::packets::*;
use crate::net::serverbound::Serverbound;
use crate::version::b1_7::wire::Packets as Newer;
use crate::version::v1_3_2::wire::Packets as Third;
use crate::world::position::BlockPos;

pub struct Packets;

impl Wire for Packets {
    fn based_on(&self) -> &dyn Wire {
        &Newer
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

    fn respawn(&self, _dimension: i32, _difficulty: u8, _mode: u8, _level_type: &str, _seed: i64) -> Bytes {
        PacketWriter::new(0x07).finish()
    }

    fn spawn_object(&self, entity: i32, kind: u8, placed: &Placed, data: i32) -> Bytes {
        const SPOT_END: usize = 18;

        self.based_on().spawn_object(entity, kind, placed, data).slice(..SPOT_END)
    }

    fn world_event(&self, _event: i32, _pos: BlockPos, _data: i32) -> Bytes {
        Bytes::new()
    }

    fn map_part(&self, _id: i16, _part: &[u8]) -> Bytes {
        Bytes::new()
    }
}
