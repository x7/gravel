use bytes::Bytes;
use serde_json::{Map, Value, json};

use super::{incoming, stats};
use crate::data::blocks::BlockState;
use crate::game::maps::Icon;
use crate::net::Profile;
use crate::net::codec::{BadPacket, Decoded, PacketReader, PacketWriter, old_kick, push_wide};
use crate::net::login::KeyExchange;
use crate::net::packets::*;
use crate::net::serverbound::Serverbound;
use crate::text;
use crate::version::v1_7_10::wire::{Packets as Newer, map_parts, write_block, write_tall, write_wide};
use crate::world::position::{BlockPos, Vec3};

const WORLD_HEIGHT: i16 = 256;
const FILLED_MAP: i16 = 358;
const EYES: f64 = 1.62;

const IDS: [u8; 0x41] = [
    0x00, 0x01, 0x03, 0x04, 0x05, 0x06, 0x08, 0x09, 0x0d, 0x10, 0x11, 0x12, 0x14, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1c,
    0x1d, 0x1e, 0x1f, 0x20, 0x21, 0x22, 0x23, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x2b, 0x2c, 0x33, 0x34, 0x35, 0x36, 0x37,
    0x38, 0x3c, 0x3d, 0x3e, 0x3f, 0x46, 0x47, 0x64, 0x65, 0x67, 0x68, 0x69, 0x6a, 0x82, 0x83, 0x84, 0x85, 0xc8, 0xc9,
    0xca, 0xcb, 0xce, 0xcf, 0xd0, 0xd1, 0xfa, 0xff,
];

pub struct Packets {
    pub sends_modifiers: bool,
    pub opens_signs: bool,
}

fn old_chat(value: &Value) -> Value {
    let Some(key) = value["translate"].as_str() else {
        return json!({ "text": text::legacy_from_json(&value.to_string()) });
    };

    let styles = ["color", "bold", "italic", "underlined", "strikethrough", "obfuscated"];
    let mut ret: Map<String, Value> =
        styles.iter().filter_map(|style| Some((style.to_string(), value.get(style)?.clone()))).collect();
    let words = value["with"].as_array().into_iter().flatten();
    let words: Vec<Value> = words
        .map(|word| match word["translate"].is_string() {
            true => old_chat(word),
            false => text::legacy_from_json(&word.to_string()).into(),
        })
        .collect();
    ret.insert("translate".into(), key.into());
    ret.insert("using".into(), words.into());

    ret.into()
}

fn old_sound(name: &str) -> &str {
    match name {
        "game.tnt.primed" | "creeper.primed" => "random.fuse",
        "dig.glass" => "random.glass",
        _ if !name.starts_with("game.") => name,
        _ if name.ends_with(".fall.big") => "damage.fallbig",
        _ if name.ends_with(".fall.small") => "damage.fallsmall",
        _ if name.ends_with(".swim.splash") => "liquid.splash",
        _ if name.ends_with(".swim") => "liquid.swim",
        _ => "damage.hit",
    }
}

impl Wire for Packets {
    fn based_on(&self) -> &dyn Wire {
        &Newer { sends_skins: false }
    }

    fn packet_id(&self, id: i32) -> u8 {
        IDS.get(id as usize).copied().unwrap_or(id as u8)
    }

    fn split(&self, data: &[u8]) -> Decoded<Option<(usize, usize)>> {
        Ok(incoming::measure(data, incoming::parts)?.map(|len| (0, len)))
    }

    fn write_length(&self, _out: &mut Vec<u8>, _len: usize) {}

    fn write_number(&self, out: &mut Vec<u8>, value: i32) {
        out.extend(value.to_be_bytes());
    }

    fn write_text(&self, out: &mut Vec<u8>, text: &str) {
        push_wide(out, text);
    }

    fn read_text(&self, packet: &mut PacketReader, max_chars: usize) -> Decoded<String> {
        let len = packet.i16()?;
        if !(0..=max_chars as i32).contains(&(len as i32)) {
            return Err(BadPacket("string is too long"));
        }

        let pairs = packet.bytes(len as usize * 2)?.as_chunks::<2>().0;
        let units: Vec<u16> = pairs.iter().map(|pair| u16::from_be_bytes(*pair)).collect();

        Ok(String::from_utf16_lossy(&units))
    }

    fn greets_with_name(&self) -> bool {
        true
    }

    fn key_exchange(&self, online: bool) -> Option<KeyExchange> {
        const OFFLINE: &str = "-";

        let server_id = match online {
            true => format!("{:016x}", rand::random::<u64>()),
            false => OFFLINE.to_string(),
        };

        Some(KeyExchange {
            server_id,
            request: 0xfd,
            response: 0xfc,
            confirmed: true,
        })
    }

    fn accept(&self, _profile: &Profile) -> Bytes {
        Bytes::new()
    }

    fn refuse(&self, reason: &str) -> Bytes {
        old_kick(reason)
    }

    fn disconnect(&self, reason: &str) -> Bytes {
        old_kick(reason)
    }

    fn read(&self, data: &[u8]) -> Decoded<Serverbound> {
        incoming::read(data)
    }

    fn join_game(&self, join: &JoinGame) -> Bytes {
        const HEIGHT: u8 = 0;

        let writer = PacketWriter::new(0x01).i32(join.entity).string(join.level_type).u8(join.mode);

        writer.i8(join.dimension as i8).u8(join.difficulty).u8(HEIGHT).u8(join.max_players).finish()
    }

    fn raw_chat(&self, json: &str, position: i8) -> Bytes {
        const ABOVE_HOTBAR: i8 = 2;

        let value: Value = serde_json::from_str(json).unwrap_or_else(|_| json.into());

        match position {
            ABOVE_HOTBAR => Bytes::new(),
            _ => PacketWriter::new(0x02).string(&old_chat(&value).to_string()).finish(),
        }
    }

    fn respawn(&self, dimension: i32, difficulty: u8, mode: u8, level_type: &str) -> Bytes {
        let writer = PacketWriter::new(0x07).i32(dimension).u8(difficulty).u8(mode);

        writer.i16(WORLD_HEIGHT).string(level_type).finish()
    }

    fn position(&self, spot: Vec3, yaw: f32, pitch: f32) -> Bytes {
        let writer = PacketWriter::new(0x08).f64(spot.x).f64(spot.y + EYES).f64(spot.y).f64(spot.z);

        writer.f32(yaw).f32(pitch).bool(false).finish()
    }

    fn held_slot(&self, slot: usize) -> Bytes {
        PacketWriter::new(0x09).i16(slot as i16).finish()
    }

    fn use_bed(&self, entity: i32, pos: BlockPos) -> Bytes {
        write_block(PacketWriter::new(0x0a).i32(entity).u8(0), pos).finish()
    }

    fn animation(&self, entity: i32, animation: u8) -> Bytes {
        let old = match animation {
            LEAVE_BED => 3,
            CRITICAL => 6,
            MAGIC_CRITICAL => 7,
            _ => 1,
        };

        PacketWriter::new(0x0b).i32(entity).u8(old).finish()
    }

    fn spawn_player(&self, entity: i32, profile: &Profile, placed: &Placed, held: i16, metadata: &Metadata) -> Bytes {
        let writer = write_spot(PacketWriter::new(0x0c).i32(entity).string(&profile.name), placed.spot);
        let writer = writer.i8(angle(placed.yaw)).i8(angle(placed.pitch)).i16(held);

        write_metadata(writer, metadata).finish()
    }

    fn attributes(&self, entity: i32, attributes: &[Attribute]) -> Bytes {
        if self.sends_modifiers {
            return self.based_on().attributes(entity, attributes);
        }

        let writer = PacketWriter::new(0x20).i32(entity).i32(attributes.len() as i32);
        let write = |writer: PacketWriter, attribute: &Attribute| writer.string(attribute.name).f64(attribute.total());

        writer.each(attributes, write).finish()
    }

    fn block_change(&self, pos: BlockPos, state: BlockState) -> Bytes {
        write_block(PacketWriter::new(0x23), pos).u16(state.id()).u8(state.meta()).finish()
    }

    fn block_action(&self, pos: BlockPos, first: u8, second: u8, block: u16) -> Bytes {
        write_tall(PacketWriter::new(0x24), pos).u8(first).u8(second).u16(block).finish()
    }

    fn explosion(&self, spot: Vec3, radius: f32, broken: &[BlockPos], push: Vec3) -> Bytes {
        let writer = PacketWriter::new(0x27).f64(spot.x).f64(spot.y).f64(spot.z);

        write_blast(writer, spot, radius, broken, push).finish()
    }

    fn game_state(&self, reason: u8, value: f32) -> Bytes {
        const NEWEST: u8 = 6;
        const RAIN_STARTS: u8 = 1;
        const RAIN_ENDS: u8 = 2;

        let reason = match reason {
            1 => RAIN_ENDS,
            2 => RAIN_STARTS,
            _ => reason,
        };

        match reason {
            0..=NEWEST => PacketWriter::new(0x2b).u8(reason).u8(value as u8).finish(),
            _ => Bytes::new(),
        }
    }

    fn open_sign(&self, pos: BlockPos) -> Bytes {
        const SIGN: u8 = 0;

        if !self.opens_signs {
            return Bytes::new();
        }

        write_wide(PacketWriter::new(0x36).u8(SIGN), pos).finish()
    }

    fn tab_complete(&self, matches: &[String]) -> Bytes {
        PacketWriter::new(0x3a).string(&matches.join("\0")).finish()
    }

    fn statistics(&self, _stats: &[(&str, i32)]) -> Bytes {
        Bytes::new()
    }

    fn gained(&self, name: &str, amount: i32) -> Bytes {
        match stats::number(name) {
            Some(id) => PacketWriter::new(0x37).i32(id).i32(amount).finish(),
            None => Bytes::new(),
        }
    }

    fn sound(&self, name: &str, spot: Vec3, volume: f32, pitch: f32) -> Bytes {
        self.based_on().sound(old_sound(name), spot, volume, pitch)
    }

    fn map(&self, id: i16, scale: u8, icons: &[Icon], pixels: Option<(u8, u8, Vec<u8>)>) -> Vec<Bytes> {
        let write =
            |part: Vec<u8>| PacketWriter::new(0x34).i16(FILLED_MAP).i16(id).u16(part.len() as u16).raw(&part).finish();

        map_parts(scale, icons, pixels).into_iter().map(write).collect()
    }
}
