use bytes::Bytes;

use super::incoming;
use crate::data::effects::Effect;
use crate::net::codec::{Decoded, PacketWriter};
use crate::net::packets::*;
use crate::net::serverbound::Serverbound;
use crate::version::b1_8::wire::Packets as Newer;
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

    fn keep_alive(&self, _id: i32) -> Bytes {
        PacketWriter::new(0x00).finish()
    }

    fn join_game(&self, join: &JoinGame) -> Bytes {
        let writer = PacketWriter::new(0x01).i32(join.entity).string("").i64(join.seed);

        writer.i8(join.dimension as i8).finish()
    }

    fn respawn(&self, dimension: i32, _difficulty: u8, _mode: u8, _level_type: &str, _seed: i64) -> Bytes {
        PacketWriter::new(0x07).i8(dimension as i8).finish()
    }

    fn health(&self, health: f32, food: i32, saturation: f32) -> Bytes {
        const HEALTH_END: usize = 3;

        self.based_on().health(health, food, saturation).slice(..HEALTH_END)
    }

    fn game_state(&self, reason: u8, _value: f32) -> Bytes {
        const KNOWN: usize = 3;
        const REASON_END: usize = 2;

        match self.based_on().game_state(reason, 0.0) {
            full if full.get(1).is_some_and(|reason| (*reason as usize) < KNOWN) => full.slice(..REASON_END),
            _ => Bytes::new(),
        }
    }

    fn open_window(&self, window: u8, kind: &str, title: &str, slots: u8) -> Bytes {
        const TITLE: usize = 3;

        let full = self.based_on().open_window(window, kind, title, slots);
        let (letters, slots) = full[TITLE + size_of::<u16>()..].split_at(full.len() - TITLE - size_of::<u16>() - 1);
        let letters = letters.chunks(2).map(|pair| u16::from_be_bytes([pair[0], pair[1]]));
        let title = String::from_utf16_lossy(&letters.collect::<Vec<u16>>());
        let len = (title.len() as u16).to_be_bytes();

        [&full[..TITLE], &len, title.as_bytes(), slots].concat().into()
    }

    fn spawn_orb(&self, _entity: i32, _spot: Vec3, _value: i16) -> Bytes {
        Bytes::new()
    }

    fn effect(&self, _entity: i32, _effect: &Effect) -> Bytes {
        Bytes::new()
    }

    fn remove_effect(&self, _entity: i32, _effect: u8) -> Bytes {
        Bytes::new()
    }

    fn experience(&self, _progress: f32, _level: i32, _total: i32) -> Bytes {
        Bytes::new()
    }

    fn list_add(&self, _player: &Listed) -> Bytes {
        Bytes::new()
    }

    fn list_name(&self, _old: &Listed, _name: Option<&str>) -> Vec<Bytes> {
        Vec::new()
    }

    fn list_mode(&self, _uuid: u128, _mode: u8) -> Bytes {
        Bytes::new()
    }

    fn list_pings(&self, _players: &[Listed]) -> Vec<Bytes> {
        Vec::new()
    }

    fn list_remove(&self, _player: &Listed) -> Bytes {
        Bytes::new()
    }
}
