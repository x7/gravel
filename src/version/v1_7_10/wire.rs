use std::collections::BTreeSet;
use std::io::{self, Read, Write};

use bytes::Bytes;
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::{GzEncoder, ZlibEncoder};
use serde_json::Value;

use super::incoming;
use crate::data::blocks::BlockState;
use crate::data::effects::Effect;
use crate::game::maps::Icon;
use crate::game::scores::{Objective, Team};
use crate::game::stats;
use crate::game::trading::Trade;
use crate::item::Slot;
use crate::nbt::{self, Compound};
use crate::net::codec::{BadPacket, Decoded, PacketReader, PacketWriter};
use crate::net::packets::{
    Attribute, Field, JoinGame, Listed, Meta, Metadata, PARTICLES, Placed, Wire, angle, field_key, write_metadata,
    write_motion, write_spot, write_trade,
};
use crate::net::serverbound::Serverbound;
use crate::net::{Profile, Property, format_uuid};
use crate::text;
use crate::version::{v1_8_9, wire};
use crate::world::chunk::{BIOMES, Chunk};
use crate::world::level::Border;
use crate::world::position::{BlockPos, ChunkPos, Vec3};

pub const EYES: f64 = 1.62f32 as f64;
pub const CHUNK: i32 = 0x21;
const CHUNK_HEADER: usize = 14;
const SIGN_LINE: usize = 15;
const LISTED_NAME: usize = 16;
const ICON_CRACK: i32 = 36;
const HIDDEN_CAPE: i8 = 2;

const FRAME: u8 = 71;
const FALLING: u8 = 70;
const LIT_TNT: u8 = 50;

const WINDOWS: [&str; 12] = [
    "minecraft:chest",
    "minecraft:crafting_table",
    "minecraft:furnace",
    "minecraft:dispenser",
    "minecraft:enchanting_table",
    "minecraft:brewing_stand",
    "minecraft:villager",
    "minecraft:beacon",
    "minecraft:anvil",
    "minecraft:hopper",
    "minecraft:dropper",
    "EntityHorse",
];

pub struct Packets {
    pub sends_skins: bool,
}

pub fn wall(facing: i32) -> (i32, i32) {
    [(0, 1), (-1, 0), (0, -1), (1, 0)][facing as usize & 3]
}

pub fn write_block(writer: PacketWriter, pos: BlockPos) -> PacketWriter {
    writer.i32(pos.x).u8(pos.y as u8).i32(pos.z)
}

pub fn write_wide(writer: PacketWriter, pos: BlockPos) -> PacketWriter {
    writer.i32(pos.x).i32(pos.y).i32(pos.z)
}

pub fn write_tall(writer: PacketWriter, pos: BlockPos) -> PacketWriter {
    writer.i32(pos.x).i16(pos.y as i16).i32(pos.z)
}

fn window(id: u8, kind: &str, title: &str, slots: u8) -> PacketWriter {
    let kind = WINDOWS.iter().position(|known| *known == kind).unwrap_or(0);
    let value: Value = serde_json::from_str(title).unwrap_or_default();
    let writer = PacketWriter::new(0x2d).u8(id).u8(kind as u8);

    match value["translate"].as_str() {
        Some(key) => writer.string(key).u8(slots).bool(false),
        None => writer.string(&shortened(&text::legacy_from_json(title), 32)).u8(slots).bool(true),
    }
}

pub fn shortened(text: &str, limit: usize) -> String {
    text.chars().take(limit).collect()
}

fn map_parts(scale: u8, icons: &[Icon], pixels: Option<(u8, u8, Vec<u8>)>) -> Vec<Vec<u8>> {
    const PIXELS: u8 = 0;
    const ICONS: u8 = 1;
    const SCALE: u8 = 2;

    let marks = icons.iter().flat_map(|icon| [icon.turn << 4 | icon.kind, icon.x as u8, icon.z as u8]);
    let mut ret = vec![vec![SCALE, scale], std::iter::once(ICONS).chain(marks).collect()];
    let Some((first, columns, pixels)) = pixels else {
        return ret;
    };

    ret.extend((0..columns).map(|column| {
        let colors = pixels.iter().skip(column as usize).step_by(columns as usize).copied();
        [PIXELS, first + column, 0].into_iter().chain(colors).collect()
    }));

    ret
}

fn listed(name: &str, online: bool, ping: i32) -> Bytes {
    let ping = ping.clamp(0, i16::MAX as i32) as i16;

    PacketWriter::new(0x38).string(&shortened(name, LISTED_NAME)).bool(online).i16(ping).finish()
}

fn shown_name<'a>(player: &Listed<'a>) -> &'a str {
    player.name.unwrap_or(&player.profile.name)
}

fn squeezed(data: &[u8]) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(data).unwrap();

    encoder.finish().unwrap()
}

const CHILDHOOD: i32 = 24000;

impl Wire for Packets {
    fn based_on(&self) -> &dyn Wire {
        &v1_8_9::wire::Packets
    }

    fn compresses(&self) -> bool {
        false
    }

    fn player_id(&self, uuid: u128) -> String {
        match self.sends_skins {
            true => format_uuid(uuid),
            false => format!("{uuid:032x}"),
        }
    }

    fn key(&self, writer: PacketWriter, bytes: &[u8]) -> PacketWriter {
        writer.i16(bytes.len() as i16).raw(bytes)
    }

    fn read_key(&self, packet: &mut PacketReader) -> Decoded<Vec<u8>> {
        let len = packet.i16()?;
        if !(0..=256).contains(&len) {
            return Err(BadPacket("array is too long"));
        }

        packet.bytes(len as usize).map(<[u8]>::to_vec)
    }

    fn write_tag(&self, out: &mut Vec<u8>, tag: Option<&Compound>) {
        let Some(tag) = tag else {
            return out.extend((-1i16).to_be_bytes());
        };

        let mut raw = Vec::new();
        nbt::write_root(&mut raw, tag);
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(&raw).unwrap();
        let packed = encoder.finish().unwrap();
        out.extend((packed.len() as i16).to_be_bytes());
        out.extend(packed);
    }

    fn read_tag(&self, data: &mut &[u8]) -> io::Result<Option<Compound>> {
        const LIMIT: u64 = 1 << 21;

        let mut packet = PacketReader::new(data);
        let ended = |_| io::Error::from(io::ErrorKind::UnexpectedEof);
        let len = packet.i16().map_err(ended)?;
        let packed = packet.bytes(len.max(0) as usize).map_err(ended)?;
        *data = packet.rest();
        if len < 0 {
            return Ok(None);
        }

        let mut raw = Vec::new();
        GzDecoder::new(packed).take(LIMIT).read_to_end(&mut raw)?;

        nbt::read_root(&mut raw.as_slice()).map(Some)
    }

    fn read(&self, data: &[u8]) -> Decoded<Serverbound> {
        incoming::read(data)
    }

    fn field(&self, field: Field, value: &Meta) -> Vec<(u8, Meta)> {
        let entry = match (field, value) {
            (Field::BossHealth, _) => return Vec::new(),
            (Field::Name, _) => (10, value.clone()),
            (Field::NameShown, _) => (11, value.clone()),
            (Field::FrameItem, _) => (2, value.clone()),
            (Field::FrameTurn, Meta::Byte(turn)) => (3, Meta::Byte(turn / 2)),
            (Field::Age, Meta::Byte(age)) => (12, Meta::Int(*age as i32 * CHILDHOOD)),
            (Field::Collar, Meta::Byte(dye)) => (20, Meta::Byte(15 - dye)),
            (Field::Skin, Meta::Byte(parts)) => (16, Meta::Byte([HIDDEN_CAPE, 0][*parts as usize & 1])),
            (Field::Carried, Meta::Short(state)) => {
                let (id, meta) = (*state as i8, (*state >> 12) as i8 & 15);
                return vec![(16, Meta::Byte(id)), (17, Meta::Byte(meta))];
            }
            _ => (field_key(field), value.clone()),
        };

        vec![entry]
    }

    fn lift(&self, object: u8) -> f64 {
        match object {
            1 => 0.3,
            2 => 0.125,
            10 => 0.35,
            LIT_TNT | FALLING => 0.49,
            _ => 0.0,
        }
    }

    fn seal(&self, packet: Bytes) -> Bytes {
        if packet.first() != Some(&wire().packet_id(CHUNK)) {
            return packet;
        }

        let (header, data) = packet.split_at(CHUNK_HEADER);
        let packed = squeezed(data);
        let mut ret = header.to_vec();
        ret.extend((packed.len() as i32).to_be_bytes());
        ret.extend(packed);

        ret.into()
    }

    fn chunk(&self, chunk: &Chunk) -> Bytes {
        let sections = || chunk.sections.iter().flatten();
        let mut data: Vec<u8> = sections().flat_map(|part| part.blocks.iter().map(|state| state.id() as u8)).collect();
        for section in sections() {
            let pairs = section.blocks.as_chunks::<2>().0.iter();
            data.extend(pairs.map(|[low, high]| low.meta() | high.meta() << 4));
        }

        sections().for_each(|section| data.extend(section.block_light));
        sections().filter(|_| chunk.has_sky).for_each(|section| data.extend(section.sky_light));
        data.extend(chunk.biomes);
        let writer = PacketWriter::new(CHUNK).i32(chunk.pos.x).i32(chunk.pos.z).bool(true);

        writer.u16(chunk.mask()).u16(0).raw(&data).finish()
    }

    fn unload_chunk(&self, pos: ChunkPos) -> Bytes {
        let writer = PacketWriter::new(CHUNK).i32(pos.x).i32(pos.z).bool(true);

        writer.u16(0).u16(0).raw(&[0; BIOMES]).finish()
    }

    fn trades(&self, window: u8, offers: &[Trade]) -> Bytes {
        let writer = PacketWriter::new(0).i32(window as i32).u8(offers.len() as u8);
        let list = writer.each(offers, write_trade).finish();

        wire().plugin_message("MC|TrList", &list[1..])
    }

    fn keep_alive(&self, id: i32) -> Bytes {
        PacketWriter::new(0x00).i32(id).finish()
    }

    fn join_game(&self, join: &JoinGame) -> Bytes {
        let writer = PacketWriter::new(0x01).i32(join.entity).u8(join.mode).i8(join.dimension as i8);

        writer.u8(join.difficulty).u8(join.max_players).string(join.level_type).finish()
    }

    fn raw_chat(&self, json: &str, position: i8) -> Bytes {
        const ABOVE_HOTBAR: i8 = 2;

        match position {
            ABOVE_HOTBAR => Bytes::new(),
            _ => PacketWriter::new(0x02).string(json).finish(),
        }
    }

    fn equipment(&self, entity: i32, slot: i16, item: &Slot) -> Bytes {
        PacketWriter::new(0x04).i32(entity).i16(slot).slot(item).finish()
    }

    fn spawn_point(&self, pos: BlockPos) -> Bytes {
        write_wide(PacketWriter::new(0x05), pos).finish()
    }

    fn health(&self, health: f32, food: i32, saturation: f32) -> Bytes {
        PacketWriter::new(0x06).f32(health).i16(food as i16).f32(saturation).finish()
    }

    fn position(&self, spot: Vec3, yaw: f32, pitch: f32) -> Bytes {
        let writer = PacketWriter::new(0x08).f64(spot.x).f64(spot.y + EYES).f64(spot.z);

        writer.f32(yaw).f32(pitch).bool(false).finish()
    }

    fn use_bed(&self, entity: i32, pos: BlockPos) -> Bytes {
        write_block(PacketWriter::new(0x0a).i32(entity), pos).finish()
    }

    fn spawn_player(&self, entity: i32, profile: &Profile, placed: &Placed, held: i16, metadata: &Metadata) -> Bytes {
        let id = wire().player_id(profile.uuid);
        let mut writer = PacketWriter::new(0x0c).varint(entity).string(&id).string(&profile.name);
        let write = |writer: PacketWriter, property: &Property| {
            let signature = property.signature.as_deref().unwrap_or("");
            writer.string(&property.name).string(&property.value).string(signature)
        };
        if self.sends_skins {
            writer = writer.varint(profile.properties.len() as i32).each(&profile.properties, write);
        }

        let writer = write_spot(writer, placed.spot).i8(angle(placed.yaw)).i8(angle(placed.pitch)).i16(held);

        write_metadata(writer, metadata).finish()
    }

    fn collect(&self, item: i32, collector: i32) -> Bytes {
        PacketWriter::new(0x0d).i32(item).i32(collector).finish()
    }

    fn spawn_object(&self, entity: i32, kind: u8, placed: &Placed, data: i32) -> Bytes {
        let (x, z) = [(0, 0), wall(data)][(kind == FRAME) as usize];
        let spot = placed.spot + Vec3::new(-x as f64, 0.0, -z as f64);
        let data = match kind {
            FALLING => data & 0xfff | (data >> 12) << 16,
            LIT_TNT => 0,
            _ => data,
        };
        let writer = write_spot(PacketWriter::new(0x0e).varint(entity).u8(kind), spot);
        let writer = writer.i8(angle(placed.pitch)).i8(angle(placed.yaw)).i32(data);
        if data <= 0 {
            return writer.finish();
        }

        write_motion(writer, placed.motion).finish()
    }

    fn spawn_painting(&self, entity: i32, art: &str, pos: BlockPos, facing: u8) -> Bytes {
        let (x, z) = wall(facing as i32);
        let writer = PacketWriter::new(0x10).varint(entity).string(art);

        write_wide(writer, pos.offset(-x, 0, -z)).i32(facing as i32).finish()
    }

    fn velocity(&self, entity: i32, motion: Vec3) -> Bytes {
        write_motion(PacketWriter::new(0x12).i32(entity), motion).finish()
    }

    fn destroy(&self, entities: &[i32]) -> Bytes {
        let writer = PacketWriter::new(0x13).u8(entities.len() as u8);

        writer.each(entities, |writer, entity| writer.i32(*entity)).finish()
    }

    fn moved(&self, entity: i32, by: [i8; 3], _on_ground: bool) -> Bytes {
        PacketWriter::new(0x15).i32(entity).i8(by[0]).i8(by[1]).i8(by[2]).finish()
    }

    fn turned(&self, entity: i32, yaw: i8, pitch: i8, _on_ground: bool) -> Bytes {
        PacketWriter::new(0x16).i32(entity).i8(yaw).i8(pitch).finish()
    }

    fn moved_and_turned(&self, entity: i32, by: [i8; 3], yaw: i8, pitch: i8, _on_ground: bool) -> Bytes {
        PacketWriter::new(0x17).i32(entity).i8(by[0]).i8(by[1]).i8(by[2]).i8(yaw).i8(pitch).finish()
    }

    fn teleport(&self, entity: i32, spot: [i32; 3], yaw: i8, pitch: i8, _on_ground: bool) -> Bytes {
        PacketWriter::new(0x18)
            .i32(entity)
            .i32(spot[0])
            .i32(spot[1])
            .i32(spot[2])
            .i8(yaw)
            .i8(pitch)
            .finish()
    }

    fn head(&self, entity: i32, yaw: i8) -> Bytes {
        PacketWriter::new(0x19).i32(entity).i8(yaw).finish()
    }

    fn metadata(&self, entity: i32, metadata: &Metadata) -> Bytes {
        write_metadata(PacketWriter::new(0x1c).i32(entity), metadata).finish()
    }

    fn effect(&self, entity: i32, effect: &Effect) -> Bytes {
        let writer = PacketWriter::new(0x1d).i32(entity).u8(effect.id).u8(effect.amplifier);

        writer.i16(effect.duration.min(32767) as i16).finish()
    }

    fn remove_effect(&self, entity: i32, effect: u8) -> Bytes {
        PacketWriter::new(0x1e).i32(entity).u8(effect).finish()
    }

    fn experience(&self, progress: f32, level: i32, total: i32) -> Bytes {
        let short = |value: i32| value.min(i16::MAX as i32) as i16;

        PacketWriter::new(0x1f).f32(progress).i16(short(level)).i16(short(total)).finish()
    }

    fn attributes(&self, entity: i32, attributes: &[Attribute]) -> Bytes {
        let writer = PacketWriter::new(0x20).i32(entity).i32(attributes.len() as i32);
        let write = |writer: PacketWriter, attribute: &Attribute| {
            let writer = writer.string(attribute.name).f64(attribute.base).i16(attribute.modifiers.len() as i16);
            writer.each(&attribute.modifiers, |writer, (uuid, amount, kind)| writer.uuid(*uuid).f64(*amount).i8(*kind))
        };

        writer.each(attributes, write).finish()
    }

    fn block_change(&self, pos: BlockPos, state: BlockState) -> Bytes {
        write_block(PacketWriter::new(0x23), pos).varint(state.id() as i32).u8(state.meta()).finish()
    }

    fn multi_block_change(&self, chunk: ChunkPos, changes: &[(BlockPos, BlockState)]) -> Bytes {
        let writer = PacketWriter::new(0x22).i32(chunk.x).i32(chunk.z).i16(changes.len() as i16);
        let write = |writer: PacketWriter, (pos, state): &(BlockPos, BlockState)| {
            writer.u16(((pos.x & 15) << 12 | (pos.z & 15) << 8 | pos.y & 255) as u16).u16(state.0)
        };

        writer.i32(changes.len() as i32 * 4).each(changes, write).finish()
    }

    fn block_action(&self, pos: BlockPos, first: u8, second: u8, block: u16) -> Bytes {
        write_tall(PacketWriter::new(0x24), pos).u8(first).u8(second).varint(block as i32).finish()
    }

    fn break_animation(&self, entity: i32, pos: BlockPos, stage: i8) -> Bytes {
        write_wide(PacketWriter::new(0x25).varint(entity), pos).i8(stage).finish()
    }

    fn world_event(&self, event: i32, pos: BlockPos, data: i32) -> Bytes {
        write_block(PacketWriter::new(0x28).i32(event), pos).i32(data).bool(false).finish()
    }

    fn landing_dust(&self, spot: Vec3, _floor: BlockState, height: i32) -> Bytes {
        self.world_event(2006, BlockPos::containing(spot.raised(-0.2)), height)
    }

    fn particles(&self, kind: i32, spot: Vec3, spread: Vec3, speed: f32, count: i32, extra: &[i32]) -> Bytes {
        let name = PARTICLES[kind as usize];
        let name = match (kind, extra) {
            (ICON_CRACK, [id, damage, ..]) => format!("{name}_{id}_{damage}"),
            (_, [state, ..]) => format!("{name}_{}_{}", state & 0xfff, state >> 12),
            _ => name.to_string(),
        };
        let writer = PacketWriter::new(0x2a).string(&name);
        let writer = writer.f32(spot.x as f32).f32(spot.y as f32).f32(spot.z as f32);
        let writer = writer.f32(spread.x as f32).f32(spread.y as f32).f32(spread.z as f32);

        writer.f32(speed).i32(count).finish()
    }

    fn game_state(&self, reason: u8, value: f32) -> Bytes {
        const NEWEST: u8 = 8;

        match reason {
            0..=NEWEST => PacketWriter::new(0x2b).u8(reason).f32(value).finish(),
            _ => Bytes::new(),
        }
    }

    fn open_window(&self, id: u8, kind: &str, title: &str, slots: u8) -> Bytes {
        window(id, kind, title, slots).finish()
    }

    fn open_horse_window(&self, id: u8, title: &str, slots: u8, horse: i32) -> Bytes {
        window(id, "EntityHorse", title, slots).i32(horse).finish()
    }

    fn window_property(&self, window: u8, kind: &str, property: i16, value: i16) -> Bytes {
        let property = match (kind, property) {
            ("minecraft:furnace", 0..=2) => (property + 1) % 3,
            ("minecraft:furnace", _) | ("minecraft:enchanting_table", 3..) => return Bytes::new(),
            _ => property,
        };

        PacketWriter::new(0x31).u8(window).i16(property).i16(value).finish()
    }

    fn sign(&self, pos: BlockPos, lines: &[String; 4]) -> Bytes {
        let write =
            |writer: PacketWriter, line: &String| writer.string(&shortened(&text::legacy_from_json(line), SIGN_LINE));

        write_tall(PacketWriter::new(0x33), pos).each(lines, write).finish()
    }

    fn block_entity(&self, pos: BlockPos, action: u8, data: &Compound) -> Bytes {
        write_tall(PacketWriter::new(0x35), pos).u8(action).nbt(data).finish()
    }

    fn open_sign(&self, pos: BlockPos) -> Bytes {
        write_wide(PacketWriter::new(0x36), pos).finish()
    }

    fn list_add(&self, player: &Listed) -> Bytes {
        listed(shown_name(player), true, player.ping)
    }

    fn list_pings(&self, players: &[Listed]) -> Vec<Bytes> {
        players.iter().map(|player| wire().list_add(player)).collect()
    }

    fn list_name(&self, old: &Listed, name: Option<&str>) -> Vec<Bytes> {
        vec![
            wire().list_remove(old),
            listed(name.unwrap_or(&old.profile.name), true, old.ping),
        ]
    }

    fn list_mode(&self, _uuid: u128, _mode: u8) -> Bytes {
        Bytes::new()
    }

    fn list_remove(&self, player: &Listed) -> Bytes {
        listed(shown_name(player), false, player.ping)
    }

    fn plugin_message(&self, channel: &str, data: &[u8]) -> Bytes {
        PacketWriter::new(0x3f).string(channel).i16(data.len() as i16).raw(data).finish()
    }

    fn brand(&self, name: &str) -> Bytes {
        wire().plugin_message("MC|Brand", name.as_bytes())
    }

    fn difficulty(&self, _difficulty: u8) -> Bytes {
        Bytes::new()
    }

    fn camera(&self, _entity: i32) -> Bytes {
        Bytes::new()
    }

    fn resource_pack(&self, url: &str, _hash: &str) -> Bytes {
        wire().plugin_message("MC|RPack", url.as_bytes())
    }

    fn border(&self, _border: &Border) -> Bytes {
        Bytes::new()
    }

    fn map(&self, id: i16, scale: u8, icons: &[Icon], pixels: Option<(u8, u8, Vec<u8>)>) -> Vec<Bytes> {
        map_parts(scale, icons, pixels).iter().map(|part| wire().map_part(id, part)).collect()
    }

    fn map_part(&self, id: i16, part: &[u8]) -> Bytes {
        PacketWriter::new(0x34).varint(id as i32).i16(part.len() as i16).raw(part).finish()
    }

    fn title_json(&self, _action: i32, _json: &str) -> Bytes {
        Bytes::new()
    }

    fn title_times(&self, _fade_in: i32, _stay: i32, _fade_out: i32) -> Bytes {
        Bytes::new()
    }

    fn title_action(&self, _action: i32) -> Bytes {
        Bytes::new()
    }

    fn statistics(&self, stats: &[(&str, i32)]) -> Bytes {
        let write =
            |packet: PacketWriter, (name, value): &(&str, i32)| packet.string(&stats::saved_name(name)).varint(*value);

        PacketWriter::new(0x37).varint(stats.len() as i32).each(stats, write).finish()
    }

    fn objective(&self, name: &str, mode: u8, objective: &Objective) -> Bytes {
        PacketWriter::new(0x3b).string(name).string(&objective.title).u8(mode).finish()
    }

    fn score(&self, holder: &str, objective: &str, value: Option<i32>) -> Bytes {
        let packet = PacketWriter::new(0x3c).string(holder).u8(value.is_none() as u8);

        match value {
            Some(value) => packet.string(objective).i32(value).finish(),
            None => packet.finish(),
        }
    }

    fn team(&self, name: &str, mode: u8, team: &Team, members: &BTreeSet<String>) -> Bytes {
        let mut packet = PacketWriter::new(0x3e).string(name).u8(mode);
        if matches!(mode, 0 | 2) {
            let flags = team.friendly_fire as u8 | (team.see_invisible as u8) << 1;
            packet = packet.string(&team.title).string(&team.prefix).string(&team.suffix).u8(flags);
        }

        if matches!(mode, 0 | 3 | 4) {
            packet = packet.i16(members.len() as i16).each(members, |packet, member| packet.string(member));
        }

        packet.finish()
    }
}
