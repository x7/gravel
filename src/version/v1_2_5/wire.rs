use bytes::Bytes;

use super::incoming;
use crate::data::blocks::BlockState;
use crate::data::items::durability;
use crate::game::mob::{MobKind, by_name, info_of};
use crate::item::Slot;
use crate::nbt::Compound;
use crate::net::Profile;
use crate::net::codec::{Decoded, PacketWriter};
use crate::net::login::{Greeting, KeyExchange};
use crate::net::packets::*;
use crate::net::serverbound::Serverbound;
use crate::version::v1_3_2::wire::Packets as Newer;
use crate::version::v1_7_10::wire::{write_block, write_tall};
use crate::world::position::{BlockPos, ChunkPos, Vec3};

const CHUNK_ROOM: i32 = OLD_ID | 0x32;
const DESTROY: i32 = 0x13;

pub struct Packets {
    pub tells_abilities: bool,
}

fn chunk_room(pos: ChunkPos, loaded: bool) -> Bytes {
    PacketWriter::new(CHUNK_ROOM).i32(pos.x).i32(pos.z).bool(loaded).finish()
}

pub fn cut(packet: &Bytes, from: usize, len: usize) -> Bytes {
    [&packet[..from], &packet[from + len..]].concat().into()
}

pub fn cut_end(packet: &Bytes, len: usize) -> Bytes {
    packet.slice(..packet.len() - len)
}

impl Wire for Packets {
    fn based_on(&self) -> &dyn Wire {
        &Newer
    }

    fn greeting(&self) -> Greeting {
        Greeting::Plain
    }

    fn key_exchange(&self, _online: bool) -> Option<KeyExchange> {
        None
    }

    fn split(&self, data: &[u8]) -> Decoded<Option<(usize, usize)>> {
        Ok(incoming::measure(data)?.map(|len| (0, len)))
    }

    fn read(&self, data: &[u8]) -> Decoded<Serverbound> {
        incoming::read(data)
    }

    fn tags_item(&self, id: i16) -> bool {
        durability(id) > 0
    }

    fn seal(&self, packet: Bytes) -> Bytes {
        const SIZE_END: usize = 18;
        const UNUSED: [u8; 4] = [0; 4];

        let plain = packet.len();
        let sealed = self.based_on().seal(packet);
        if sealed.len() == plain {
            return sealed;
        }

        [&sealed[..SIZE_END], &UNUSED, &sealed[SIZE_END..]].concat().into()
    }

    fn join_game(&self, join: &JoinGame) -> Bytes {
        const HEIGHT: u8 = 0;

        let writer = PacketWriter::new(0x01).i32(join.entity).string("").string(join.level_type);
        let writer = writer.i32(join.mode as i32).i32(join.dimension).u8(join.difficulty);

        writer.u8(HEIGHT).u8(join.max_players).finish()
    }

    fn equipment(&self, entity: i32, slot: i16, item: &Slot) -> Bytes {
        const NOTHING: i16 = -1;

        let (id, damage) = item.as_ref().map_or((NOTHING, 0), |stack| (stack.id, stack.damage));

        PacketWriter::new(0x04).i32(entity).i16(slot).i16(id).i16(damage).finish()
    }

    fn spawn_player(&self, entity: i32, profile: &Profile, placed: &Placed, held: i16, metadata: &Metadata) -> Bytes {
        let full = self.based_on().spawn_player(entity, profile, placed, held, &Vec::new());

        [cut_end(&full, 1), self.metadata(entity, metadata)].concat().into()
    }

    fn spawn_mob(&self, entity: i32, kind: u8, placed: &Placed, metadata: &Metadata) -> Bytes {
        const MOTION: usize = 21;

        cut(&self.based_on().spawn_mob(entity, kind, placed, metadata), MOTION, 6)
    }

    fn destroy(&self, entities: &[i32]) -> Bytes {
        let packets = entities.iter().map(|entity| PacketWriter::new(DESTROY).i32(*entity).finish());

        packets.collect::<Vec<_>>().concat().into()
    }

    fn room_for_chunk(&self, pos: ChunkPos) -> Bytes {
        chunk_room(pos, true)
    }

    fn unload_chunk(&self, pos: ChunkPos) -> Bytes {
        chunk_room(pos, false)
    }

    fn block_entity(&self, pos: BlockPos, action: u8, data: &Compound) -> Bytes {
        const SPAWNER: u8 = 1;
        const UNUSED: i32 = 0;

        let mob = info_of(data.string("EntityId").and_then(by_name).unwrap_or(MobKind::Pig)).id;

        match action {
            SPAWNER => {
                write_tall(PacketWriter::new(0x35), pos).u8(action).i32(mob as i32).i32(UNUSED).i32(UNUSED).finish()
            }
            _ => Bytes::new(),
        }
    }

    fn block_change(&self, pos: BlockPos, state: BlockState) -> Bytes {
        write_block(PacketWriter::new(0x23), pos).u8(state.id() as u8).u8(state.meta()).finish()
    }

    fn block_action(&self, pos: BlockPos, first: u8, second: u8, block: u16) -> Bytes {
        cut_end(&self.based_on().block_action(pos, first, second, block), size_of::<u16>())
    }

    fn break_animation(&self, _entity: i32, _pos: BlockPos, _stage: i8) -> Bytes {
        Bytes::new()
    }

    fn explosion(&self, spot: Vec3, radius: f32, broken: &[BlockPos], push: Vec3) -> Bytes {
        const PUSH: usize = 12;

        cut_end(&self.based_on().explosion(spot, radius, broken, push), PUSH)
    }

    fn sound(&self, _name: &str, _spot: Vec3, _volume: f32, _pitch: f32) -> Bytes {
        Bytes::new()
    }

    fn tab_complete(&self, _matches: &[String]) -> Bytes {
        Bytes::new()
    }

    fn abilities(&self, flags: u8, _fly_speed: f32, _walk_speed: f32) -> Bytes {
        if !self.tells_abilities {
            return Bytes::new();
        }

        let writer = PacketWriter::new(0x39);

        writer.each([1, 2, 4, 8], |writer, flag| writer.bool(flags & flag != 0)).finish()
    }
}
