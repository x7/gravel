use bytes::Bytes;

use super::incoming;
use crate::game::player::points_into_level;
use crate::net::codec::{Decoded, PacketWriter};
use crate::net::packets::*;
use crate::net::serverbound::Serverbound;
use crate::version::v1_0::wire::Packets as Newer;
use crate::version::v1_3_2::wire::Packets as Third;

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

    fn tags_item(&self, _id: i16) -> bool {
        false
    }

    fn experience(&self, progress: f32, level: i32, total: i32) -> Bytes {
        let points = points_into_level(progress, level).min(i8::MAX as i32);
        let writer = PacketWriter::new(0x1f).u8(points as u8);

        writer.u8(level.min(i8::MAX as i32) as u8).i16(total.min(i16::MAX as i32) as i16).finish()
    }
}
