use bytes::Bytes;

use super::incoming;
use crate::net::codec::{Decoded, PacketWriter};
use crate::net::packets::*;
use crate::net::serverbound::Serverbound;
use crate::version::v1_1::wire::Packets as Newer;
use crate::version::v1_3_2::wire::Packets as Third;
use crate::version::v1_7_10::wire::shortened;
use crate::world::columns::HEIGHT;

pub struct Packets;

impl Wire for Packets {
    fn based_on(&self) -> &dyn Wire {
        &Newer
    }

    fn split(&self, data: &[u8]) -> Decoded<Option<(usize, usize)>> {
        Ok(incoming::measure(data)?.map(|len| (0, len)))
    }

    fn read(&self, data: &[u8]) -> Decoded<Serverbound> {
        Newer.read(data)
    }

    fn seal(&self, packet: Bytes) -> Bytes {
        Third.seal(packet)
    }

    fn join_game(&self, join: &JoinGame) -> Bytes {
        let writer = PacketWriter::new(0x01).i32(join.entity).string("").i64(join.seed).i32(join.mode as i32);

        writer.i8(join.dimension as i8).u8(join.difficulty).u8(HEIGHT as u8).u8(join.max_players).finish()
    }

    fn respawn(&self, dimension: i32, difficulty: u8, mode: u8, _level_type: &str, seed: i64) -> Bytes {
        let writer = PacketWriter::new(0x07).i8(dimension as i8).u8(difficulty).u8(mode);

        writer.i16(HEIGHT as i16).i64(seed).finish()
    }

    fn disconnect(&self, reason: &str) -> Bytes {
        const LONGEST: usize = 100;

        self.based_on().disconnect(&shortened(reason, LONGEST))
    }

    fn plugin_message(&self, _channel: &str, _data: &[u8]) -> Bytes {
        Bytes::new()
    }
}
