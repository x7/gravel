use bytes::Bytes;

use super::incoming;
use crate::net::codec::{BadPacket, Decoded, PacketReader, PacketWriter};
use crate::net::packets::*;
use crate::net::serverbound::Serverbound;
use crate::version::b1_5::wire::Packets as Newer;
use crate::version::b1_8::wire::Packets as Eighth;
use crate::version::v1_3_2::wire::Packets as Third;
use crate::world::position::Vec3;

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

    fn write_text(&self, out: &mut Vec<u8>, text: &str) {
        out.extend((text.len() as u16).to_be_bytes());
        out.extend(text.as_bytes());
    }

    fn read_text(&self, packet: &mut PacketReader, max_chars: usize) -> Decoded<String> {
        let len = packet.i16()? as u16 as usize;
        let text = String::from_utf8_lossy(packet.bytes(len)?);
        if text.chars().count() > max_chars {
            return Err(BadPacket("string is too long"));
        }

        Ok(text.into_owned())
    }

    fn refuse(&self, reason: &str) -> Bytes {
        self.disconnect(reason)
    }

    fn disconnect(&self, reason: &str) -> Bytes {
        const KICK: u8 = 0xff;

        let mut ret = vec![KICK];
        self.write_text(&mut ret, reason);

        ret.into()
    }

    fn join_game(&self, join: &JoinGame) -> Bytes {
        let writer = PacketWriter::new(0x01).i32(join.entity).string("").string("");

        writer.i64(join.seed).i8(join.dimension as i8).finish()
    }

    fn game_state(&self, _reason: u8, _value: f32) -> Bytes {
        Bytes::new()
    }

    fn gained(&self, _name: &str, _amount: i32) -> Bytes {
        Bytes::new()
    }

    fn lightning(&self, _entity: i32, _spot: Vec3) -> Bytes {
        Bytes::new()
    }

    fn open_window(&self, window: u8, kind: &str, title: &str, slots: u8) -> Bytes {
        Eighth.open_window(window, kind, title, slots)
    }
}
