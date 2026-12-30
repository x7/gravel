use std::collections::BTreeSet;
use std::io;

use bytes::Bytes;

use super::codec::{Decoded, PacketReader, PacketWriter};
use super::serverbound::{self, Serverbound};
use super::{Profile, Property, format_uuid};
use crate::data::blocks::BlockState;
use crate::data::effects::Effect;
use crate::game::maps::Icon;
use crate::game::scores::{Objective, Team, render_type};
use crate::game::trading::Trade;
use crate::item::Slot;
use crate::nbt::{self, Compound};
use crate::text;
use crate::version::wire;
use crate::world::chunk::Chunk;
use crate::world::position::{BlockPos, ChunkPos, Vec3};

pub const PARTICLES: [&str; 42] = [
    "explode",
    "largeexplode",
    "hugeexplosion",
    "fireworksSpark",
    "bubble",
    "splash",
    "wake",
    "suspended",
    "depthsuspend",
    "crit",
    "magicCrit",
    "smoke",
    "largesmoke",
    "spell",
    "instantSpell",
    "mobSpell",
    "mobSpellAmbient",
    "witchMagic",
    "dripWater",
    "dripLava",
    "angryVillager",
    "happyVillager",
    "townaura",
    "note",
    "portal",
    "enchantmenttable",
    "flame",
    "lava",
    "footstep",
    "cloud",
    "reddust",
    "snowballpoof",
    "snowshovel",
    "slime",
    "heart",
    "barrier",
    "iconcrack",
    "blockcrack",
    "blockdust",
    "droplet",
    "take",
    "mobappearance",
];

pub fn fixed(value: f64) -> i32 {
    (value * 32.0).floor() as i32
}

pub fn angle(degrees: f32) -> i8 {
    (degrees as f64 * 256.0 / 360.0).floor() as i64 as i8
}

pub fn speed(value: f64) -> i16 {
    (value.clamp(-3.9, 3.9) * 8000.0) as i16
}

pub fn write_motion(writer: PacketWriter, motion: Vec3) -> PacketWriter {
    writer.i16(speed(motion.x)).i16(speed(motion.y)).i16(speed(motion.z))
}

pub fn write_spot(writer: PacketWriter, spot: Vec3) -> PacketWriter {
    writer.i32(fixed(spot.x)).i32(fixed(spot.y)).i32(fixed(spot.z))
}

#[derive(Clone, PartialEq)]
pub enum Meta {
    Byte(i8),
    Short(i16),
    Int(i32),
    Float(f32),
    Text(String),
    Item(Slot),
    Turn([f32; 3]),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Flags,
    Air,
    Name,
    NameShown,
    Health,
    EffectColor,
    Arrows,
    Skin,
    Absorption,
    Score,
    Age,
    Small,
    Infected,
    Converting,
    Bones,
    Main,
    Second,
    Third,
    Owner,
    Carried,
    Screaming,
    Collar,
    WitherHead(u8),
    WitherTimer,
    Horse(u8),
    Wobble(u8),
    CartFuel,
    CartCommand,
    CartOutput,
    Stack,
    FrameItem,
    FrameTurn,
    Firework,
    Skull,
    StandFlags,
    StandTurn(u8),
}

pub type Metadata = Vec<(Field, Meta)>;

pub fn write_metadata(writer: PacketWriter, metadata: &Metadata) -> PacketWriter {
    let write =
        |writer: PacketWriter, (field, value): &(Field, Meta)| writer.each(wire().field(*field, value), write_field);

    writer.each(metadata, write).u8(127)
}

fn write_field(writer: PacketWriter, (key, value): (u8, Meta)) -> PacketWriter {
    match &value {
        Meta::Byte(value) => writer.u8(key).i8(*value),
        Meta::Short(value) => writer.u8(1 << 5 | key).i16(*value),
        Meta::Int(value) => writer.u8(2 << 5 | key).i32(*value),
        Meta::Float(value) => writer.u8(3 << 5 | key).f32(*value),
        Meta::Text(value) => writer.u8(4 << 5 | key).string(value),
        Meta::Item(value) => writer.u8(5 << 5 | key).slot(value),
        Meta::Turn(turn) => writer.u8(7 << 5 | key).each(turn, |writer, value| writer.f32(*value)),
    }
}

pub fn field_key(field: Field) -> u8 {
    match field {
        Field::Flags => 0,
        Field::Air => 1,
        Field::Name => 2,
        Field::NameShown => 3,
        Field::Health => 6,
        Field::EffectColor => 7,
        Field::Arrows => 9,
        Field::FrameItem | Field::Firework => 8,
        Field::FrameTurn => 9,
        Field::Skin | Field::Stack | Field::Skull | Field::StandFlags => 10,
        Field::StandTurn(part) => 11 + part,
        Field::Age | Field::Small => 12,
        Field::Infected | Field::Bones => 13,
        Field::Converting => 14,
        Field::Main | Field::Carried | Field::CartFuel => 16,
        Field::Second | Field::Owner | Field::Absorption => 17,
        Field::Third | Field::Screaming | Field::Score => 18,
        Field::Collar | Field::WitherTimer => 20,
        Field::WitherHead(head) => 17 + head,
        Field::Horse(part) => 16 + part,
        Field::Wobble(part) => 17 + part,
        Field::CartCommand => 23,
        Field::CartOutput => 24,
    }
}

pub struct JoinGame {
    pub entity: i32,
    pub mode: u8,
    pub dimension: i32,
    pub difficulty: u8,
    pub max_players: u8,
    pub level_type: &'static str,
    pub reduced_debug: bool,
}

pub const SWING: u8 = 0;
pub const LEAVE_BED: u8 = 2;
pub const CRITICAL: u8 = 4;
pub const MAGIC_CRITICAL: u8 = 5;

pub struct Placed {
    pub spot: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub head: f32,
    pub motion: Vec3,
}

pub struct Listed<'a> {
    pub profile: &'a Profile,
    pub mode: u8,
    pub ping: i32,
    pub name: Option<&'a str>,
}

pub struct Attribute {
    pub name: &'static str,
    pub base: f64,
    pub modifiers: Vec<(u128, f64, i8)>,
}

fn write_name(writer: PacketWriter, name: Option<&str>) -> PacketWriter {
    let writer = writer.bool(name.is_some());

    writer.each(name, |writer, name| writer.string(&text::json(name)))
}

pub fn write_trade(writer: PacketWriter, trade: &Trade) -> PacketWriter {
    let writer = writer.slot(&Some(trade.buy.clone())).slot(&Some(trade.sell.clone())).bool(trade.extra.is_some());
    let writer = writer.each(&trade.extra, |writer, extra| writer.slot(&Some(extra.clone())));

    writer.bool(trade.uses >= trade.max)
}

pub trait Wire: Sync {
    fn compresses(&self) -> bool {
        true
    }

    fn player_id(&self, uuid: u128) -> String {
        format_uuid(uuid)
    }

    fn key(&self, writer: PacketWriter, bytes: &[u8]) -> PacketWriter {
        writer.byte_array(bytes)
    }

    fn read_key<'a>(&self, packet: &mut PacketReader<'a>) -> Decoded<&'a [u8]> {
        packet.byte_array(256)
    }

    fn write_tag(&self, out: &mut Vec<u8>, tag: Option<&Compound>) {
        match tag {
            Some(tag) => nbt::write_root(out, tag),
            None => out.push(0),
        }
    }

    fn read_tag(&self, data: &mut &[u8]) -> io::Result<Option<Compound>> {
        if data.first() == Some(&0) {
            *data = &data[1..];
            return Ok(None);
        }

        nbt::read_root(data).map(Some)
    }

    fn read(&self, data: &[u8]) -> Decoded<Serverbound> {
        serverbound::read(data)
    }

    fn field(&self, field: Field, value: &Meta) -> Vec<(u8, Meta)> {
        vec![(field_key(field), value.clone())]
    }

    fn seal(&self, packet: Bytes) -> Bytes {
        packet
    }

    fn lift(&self, _object: u8) -> f64 {
        0.0
    }

    fn chunk(&self, chunk: &Chunk) -> Bytes {
        let mask = chunk.mask();
        let data = chunk.packed();
        let writer = PacketWriter::new(0x21).i32(chunk.pos.x).i32(chunk.pos.z).bool(true).u16(mask);

        writer.byte_array(&data).finish()
    }

    fn unload_chunk(&self, pos: ChunkPos) -> Bytes {
        PacketWriter::new(0x21).i32(pos.x).i32(pos.z).bool(true).u16(0).varint(0).finish()
    }

    fn trades(&self, window: u8, offers: &[Trade]) -> Bytes {
        let write = |writer: PacketWriter, trade: &Trade| write_trade(writer, trade).i32(trade.uses).i32(trade.max);
        let writer = PacketWriter::new(0).i32(window as i32).u8(offers.len() as u8);
        let list = writer.each(offers, write).finish();

        self.plugin_message("MC|TrList", &list[1..])
    }

    fn keep_alive(&self, id: i32) -> Bytes {
        PacketWriter::new(0x00).varint(id).finish()
    }

    fn join_game(&self, join: &JoinGame) -> Bytes {
        PacketWriter::new(0x01)
            .i32(join.entity)
            .u8(join.mode)
            .i8(join.dimension as i8)
            .u8(join.difficulty)
            .u8(join.max_players)
            .string(join.level_type)
            .bool(join.reduced_debug)
            .finish()
    }

    fn chat(&self, message: &str) -> Bytes {
        self.raw_chat(&text::json(message), 0)
    }

    fn raw_chat(&self, json: &str, position: i8) -> Bytes {
        PacketWriter::new(0x02).string(json).i8(position).finish()
    }

    fn time(&self, age: i64, day_time: i64) -> Bytes {
        PacketWriter::new(0x03).i64(age).i64(day_time).finish()
    }

    fn equipment(&self, entity: i32, slot: i16, item: &Slot) -> Bytes {
        PacketWriter::new(0x04).varint(entity).i16(slot).slot(item).finish()
    }

    fn spawn_point(&self, pos: BlockPos) -> Bytes {
        PacketWriter::new(0x05).position(pos).finish()
    }

    fn health(&self, health: f32, food: i32, saturation: f32) -> Bytes {
        PacketWriter::new(0x06).f32(health).varint(food).f32(saturation).finish()
    }

    fn respawn(&self, dimension: i32, difficulty: u8, mode: u8, level_type: &str) -> Bytes {
        PacketWriter::new(0x07).i32(dimension).u8(difficulty).u8(mode).string(level_type).finish()
    }

    fn position(&self, spot: Vec3, yaw: f32, pitch: f32) -> Bytes {
        PacketWriter::new(0x08).f64(spot.x).f64(spot.y).f64(spot.z).f32(yaw).f32(pitch).i8(0).finish()
    }

    fn held_slot(&self, slot: usize) -> Bytes {
        PacketWriter::new(0x09).i8(slot as i8).finish()
    }

    fn use_bed(&self, entity: i32, pos: BlockPos) -> Bytes {
        PacketWriter::new(0x0a).varint(entity).position(pos).finish()
    }

    fn animation(&self, entity: i32, animation: u8) -> Bytes {
        PacketWriter::new(0x0b).varint(entity).u8(animation).finish()
    }

    fn spawn_player(&self, entity: i32, profile: &Profile, placed: &Placed, held: i16, metadata: &Metadata) -> Bytes {
        let writer = write_spot(PacketWriter::new(0x0c).varint(entity).uuid(profile.uuid), placed.spot);

        write_metadata(writer.i8(angle(placed.yaw)).i8(angle(placed.pitch)).i16(held), metadata).finish()
    }

    fn collect(&self, item: i32, collector: i32) -> Bytes {
        PacketWriter::new(0x0d).varint(item).varint(collector).finish()
    }

    fn spawn_object(&self, entity: i32, kind: u8, placed: &Placed, data: i32) -> Bytes {
        let writer = write_spot(PacketWriter::new(0x0e).varint(entity).u8(kind), placed.spot);
        let writer = writer.i8(angle(placed.pitch)).i8(angle(placed.yaw)).i32(data);
        if data == 0 {
            return writer.finish();
        }

        write_motion(writer, placed.motion).finish()
    }

    fn spawn_mob(&self, entity: i32, kind: u8, placed: &Placed, metadata: &Metadata) -> Bytes {
        let writer = write_spot(PacketWriter::new(0x0f).varint(entity).u8(kind), placed.spot);
        let writer = writer.i8(angle(placed.yaw)).i8(angle(placed.pitch)).i8(angle(placed.head));

        write_metadata(write_motion(writer, placed.motion), metadata).finish()
    }

    fn spawn_painting(&self, entity: i32, art: &str, pos: BlockPos, facing: u8) -> Bytes {
        PacketWriter::new(0x10).varint(entity).string(art).position(pos).u8(facing).finish()
    }

    fn attach(&self, entity: i32, to: Option<i32>, leash: bool) -> Bytes {
        PacketWriter::new(0x1b).i32(entity).i32(to.unwrap_or(-1)).bool(leash).finish()
    }

    fn spawn_orb(&self, entity: i32, spot: Vec3, value: i16) -> Bytes {
        write_spot(PacketWriter::new(0x11).varint(entity), spot).i16(value).finish()
    }

    fn velocity(&self, entity: i32, motion: Vec3) -> Bytes {
        write_motion(PacketWriter::new(0x12).varint(entity), motion).finish()
    }

    fn destroy(&self, entities: &[i32]) -> Bytes {
        let writer = PacketWriter::new(0x13).varint(entities.len() as i32);

        writer.each(entities, |writer, entity| writer.varint(*entity)).finish()
    }

    fn moved(&self, entity: i32, by: [i8; 3], on_ground: bool) -> Bytes {
        PacketWriter::new(0x15).varint(entity).i8(by[0]).i8(by[1]).i8(by[2]).bool(on_ground).finish()
    }

    fn turned(&self, entity: i32, yaw: i8, pitch: i8, on_ground: bool) -> Bytes {
        PacketWriter::new(0x16).varint(entity).i8(yaw).i8(pitch).bool(on_ground).finish()
    }

    fn moved_and_turned(&self, entity: i32, by: [i8; 3], yaw: i8, pitch: i8, on_ground: bool) -> Bytes {
        let writer = PacketWriter::new(0x17).varint(entity).i8(by[0]).i8(by[1]).i8(by[2]);

        writer.i8(yaw).i8(pitch).bool(on_ground).finish()
    }

    fn teleport(&self, entity: i32, spot: [i32; 3], yaw: i8, pitch: i8, on_ground: bool) -> Bytes {
        let writer = PacketWriter::new(0x18).varint(entity).i32(spot[0]).i32(spot[1]).i32(spot[2]);

        writer.i8(yaw).i8(pitch).bool(on_ground).finish()
    }

    fn head(&self, entity: i32, yaw: i8) -> Bytes {
        PacketWriter::new(0x19).varint(entity).i8(yaw).finish()
    }

    fn status(&self, entity: i32, status: i8) -> Bytes {
        PacketWriter::new(0x1a).i32(entity).i8(status).finish()
    }

    fn metadata(&self, entity: i32, metadata: &Metadata) -> Bytes {
        write_metadata(PacketWriter::new(0x1c).varint(entity), metadata).finish()
    }

    fn effect(&self, entity: i32, effect: &Effect) -> Bytes {
        PacketWriter::new(0x1d)
            .varint(entity)
            .u8(effect.id)
            .u8(effect.amplifier)
            .varint(effect.duration.min(32767))
            .bool(!effect.particles)
            .finish()
    }

    fn remove_effect(&self, entity: i32, effect: u8) -> Bytes {
        PacketWriter::new(0x1e).varint(entity).u8(effect).finish()
    }

    fn experience(&self, progress: f32, level: i32, total: i32) -> Bytes {
        PacketWriter::new(0x1f).f32(progress).varint(level).varint(total).finish()
    }

    fn attributes(&self, entity: i32, attributes: &[Attribute]) -> Bytes {
        let writer = PacketWriter::new(0x20).varint(entity).i32(attributes.len() as i32);
        let write = |writer: PacketWriter, attribute: &Attribute| {
            let writer = writer.string(attribute.name).f64(attribute.base).varint(attribute.modifiers.len() as i32);
            writer.each(&attribute.modifiers, |writer, (uuid, amount, kind)| writer.uuid(*uuid).f64(*amount).i8(*kind))
        };

        writer.each(attributes, write).finish()
    }

    fn block_change(&self, pos: BlockPos, state: BlockState) -> Bytes {
        PacketWriter::new(0x23).position(pos).varint(state.0 as i32).finish()
    }

    fn multi_block_change(&self, chunk: ChunkPos, changes: &[(BlockPos, BlockState)]) -> Bytes {
        let writer = PacketWriter::new(0x22).i32(chunk.x).i32(chunk.z).varint(changes.len() as i32);
        let write = |writer: PacketWriter, (pos, state): &(BlockPos, BlockState)| {
            writer.u8(((pos.x & 15) << 4 | pos.z & 15) as u8).u8(pos.y as u8).varint(state.0 as i32)
        };

        writer.each(changes, write).finish()
    }

    fn block_action(&self, pos: BlockPos, first: u8, second: u8, block: u16) -> Bytes {
        PacketWriter::new(0x24).position(pos).u8(first).u8(second).varint(block as i32).finish()
    }

    fn break_animation(&self, entity: i32, pos: BlockPos, stage: i8) -> Bytes {
        PacketWriter::new(0x25).varint(entity).position(pos).i8(stage).finish()
    }

    fn explosion(&self, spot: Vec3, radius: f32, broken: &[BlockPos], push: Vec3) -> Bytes {
        let middle = BlockPos::containing(spot);
        let writer = PacketWriter::new(0x27).f32(spot.x as f32).f32(spot.y as f32).f32(spot.z as f32);
        let writer = writer.f32(radius).i32(broken.len() as i32).each(broken, |writer, pos| {
            writer.i8((pos.x - middle.x) as i8).i8((pos.y - middle.y) as i8).i8((pos.z - middle.z) as i8)
        });

        writer.f32(push.x as f32).f32(push.y as f32).f32(push.z as f32).finish()
    }

    fn world_event(&self, event: i32, pos: BlockPos, data: i32) -> Bytes {
        PacketWriter::new(0x28).i32(event).position(pos).i32(data).bool(false).finish()
    }

    fn sound(&self, name: &str, spot: Vec3, volume: f32, pitch: f32) -> Bytes {
        let axis = |value: f64| (value * 8.0) as i32;
        let writer = PacketWriter::new(0x29).string(name).i32(axis(spot.x)).i32(axis(spot.y)).i32(axis(spot.z));

        writer.f32(volume).u8((pitch * 63.0).clamp(0.0, 255.0) as u8).finish()
    }

    fn particles(&self, kind: i32, spot: Vec3, spread: Vec3, speed: f32, count: i32, extra: &[i32]) -> Bytes {
        let writer = PacketWriter::new(0x2a).i32(kind).bool(false);
        let writer = writer.f32(spot.x as f32).f32(spot.y as f32).f32(spot.z as f32);
        let writer = writer.f32(spread.x as f32).f32(spread.y as f32).f32(spread.z as f32);

        writer.f32(speed).i32(count).each(extra, |writer, value| writer.varint(*value)).finish()
    }

    fn game_state(&self, reason: u8, value: f32) -> Bytes {
        PacketWriter::new(0x2b).u8(reason).f32(value).finish()
    }

    fn lightning(&self, entity: i32, spot: Vec3) -> Bytes {
        write_spot(PacketWriter::new(0x2c).varint(entity).i8(1), spot).finish()
    }

    fn open_window(&self, window: u8, kind: &str, title: &str, slots: u8) -> Bytes {
        PacketWriter::new(0x2d).u8(window).string(kind).string(title).u8(slots).finish()
    }

    fn open_horse_window(&self, window: u8, title: &str, slots: u8, horse: i32) -> Bytes {
        PacketWriter::new(0x2d).u8(window).string("EntityHorse").string(title).u8(slots).i32(horse).finish()
    }

    fn close_window(&self, window: u8) -> Bytes {
        PacketWriter::new(0x2e).u8(window).finish()
    }

    fn set_slot(&self, window: i8, slot: i16, item: &Slot) -> Bytes {
        PacketWriter::new(0x2f).i8(window).i16(slot).slot(item).finish()
    }

    fn window_items(&self, window: u8, items: &[Slot]) -> Bytes {
        let writer = PacketWriter::new(0x30).u8(window).i16(items.len() as i16);

        writer.each(items, PacketWriter::slot).finish()
    }

    fn window_property(&self, window: u8, _kind: &str, property: i16, value: i16) -> Bytes {
        PacketWriter::new(0x31).u8(window).i16(property).i16(value).finish()
    }

    fn confirm_click(&self, window: u8, action: i16, accepted: bool) -> Bytes {
        PacketWriter::new(0x32).u8(window).i16(action).bool(accepted).finish()
    }

    fn sign(&self, pos: BlockPos, lines: &[String; 4]) -> Bytes {
        PacketWriter::new(0x33).position(pos).each(lines, |writer, line| writer.string(line)).finish()
    }

    fn block_entity(&self, pos: BlockPos, action: u8, data: &Compound) -> Bytes {
        PacketWriter::new(0x35).position(pos).u8(action).nbt(data).finish()
    }

    fn open_sign(&self, pos: BlockPos) -> Bytes {
        PacketWriter::new(0x36).position(pos).finish()
    }

    fn list_add(&self, player: &Listed) -> Bytes {
        let profile = player.profile;
        let writer = PacketWriter::new(0x38).varint(0).varint(1).uuid(profile.uuid).string(&profile.name);
        let write = |writer: PacketWriter, property: &Property| {
            let writer = writer.string(&property.name).string(&property.value).bool(property.signature.is_some());
            writer.each(&property.signature, |writer, signature| writer.string(signature))
        };
        let writer = writer.varint(profile.properties.len() as i32).each(&profile.properties, write);

        write_name(writer.varint(player.mode as i32).varint(player.ping), player.name).finish()
    }

    fn list_name(&self, old: &Listed, name: Option<&str>) -> Vec<Bytes> {
        let writer = PacketWriter::new(0x38).varint(3).varint(1).uuid(old.profile.uuid);

        vec![write_name(writer, name).finish()]
    }

    fn list_mode(&self, uuid: u128, mode: u8) -> Bytes {
        PacketWriter::new(0x38).varint(1).varint(1).uuid(uuid).varint(mode as i32).finish()
    }

    fn list_pings(&self, players: &[Listed]) -> Vec<Bytes> {
        let writer = PacketWriter::new(0x38).varint(2).varint(players.len() as i32);
        let write = |writer: PacketWriter, player: &Listed| writer.uuid(player.profile.uuid).varint(player.ping);

        vec![writer.each(players, write).finish()]
    }

    fn list_remove(&self, player: &Listed) -> Bytes {
        PacketWriter::new(0x38).varint(4).varint(1).uuid(player.profile.uuid).finish()
    }

    fn abilities(&self, flags: u8, fly_speed: f32, walk_speed: f32) -> Bytes {
        PacketWriter::new(0x39).u8(flags).f32(fly_speed).f32(walk_speed).finish()
    }

    fn tab_complete(&self, matches: &[String]) -> Bytes {
        let writer = PacketWriter::new(0x3a).varint(matches.len() as i32);

        writer.each(matches, |writer, found| writer.string(found)).finish()
    }

    fn plugin_message(&self, channel: &str, data: &[u8]) -> Bytes {
        PacketWriter::new(0x3f).string(channel).raw(data).finish()
    }

    fn disconnect(&self, reason: &str) -> Bytes {
        PacketWriter::new(0x40).string(&text::json(reason)).finish()
    }

    fn difficulty(&self, difficulty: u8) -> Bytes {
        PacketWriter::new(0x41).u8(difficulty).finish()
    }

    fn camera(&self, entity: i32) -> Bytes {
        PacketWriter::new(0x43).varint(entity).finish()
    }

    fn resource_pack(&self, url: &str, hash: &str) -> Bytes {
        PacketWriter::new(0x48).string(url).string(hash).finish()
    }

    fn border(&self, border: &crate::world::level::Border) -> Bytes {
        PacketWriter::new(0x44)
            .varint(3)
            .f64(border.x)
            .f64(border.z)
            .f64(border.size)
            .f64(border.target)
            .varlong(border.time_left * 50)
            .varint(29_999_984)
            .varint(border.warning_time)
            .varint(border.warning_blocks)
            .finish()
    }

    fn map(&self, id: i16, scale: u8, icons: &[Icon], pixels: Option<(u8, u8, Vec<u8>)>) -> Vec<Bytes> {
        let packet = PacketWriter::new(0x34).varint(id as i32).u8(scale).varint(icons.len() as i32);
        let packet = packet.each(icons, |packet, icon| packet.u8(icon.kind << 4 | icon.turn).i8(icon.x).i8(icon.z));

        let packet = match pixels {
            Some((first, columns, pixels)) => {
                packet.u8(columns).u8(128).u8(first).u8(0).varint(pixels.len() as i32).raw(&pixels)
            }
            None => packet.u8(0),
        };

        vec![packet.finish()]
    }

    fn title_json(&self, action: i32, json: &str) -> Bytes {
        PacketWriter::new(0x45).varint(action).string(json).finish()
    }

    fn title_times(&self, fade_in: i32, stay: i32, fade_out: i32) -> Bytes {
        PacketWriter::new(0x45).varint(2).i32(fade_in).i32(stay).i32(fade_out).finish()
    }

    fn title_action(&self, action: i32) -> Bytes {
        PacketWriter::new(0x45).varint(action).finish()
    }

    fn statistics(&self, stats: &[(&str, i32)]) -> Bytes {
        PacketWriter::new(0x37)
            .varint(stats.len() as i32)
            .each(stats, |packet, (name, value)| packet.string(name).varint(*value))
            .finish()
    }

    fn objective(&self, name: &str, mode: u8, objective: &Objective) -> Bytes {
        let packet = PacketWriter::new(0x3b).string(name).u8(mode);
        if mode == 1 {
            return packet.finish();
        }

        packet.string(&objective.title).string(render_type(objective)).finish()
    }

    fn score(&self, holder: &str, objective: &str, value: Option<i32>) -> Bytes {
        let packet = PacketWriter::new(0x3c).string(holder).u8(value.is_none() as u8).string(objective);

        match value {
            Some(value) => packet.varint(value).finish(),
            None => packet.finish(),
        }
    }

    fn show_objective(&self, slot: u8, name: &str) -> Bytes {
        PacketWriter::new(0x3d).u8(slot).string(name).finish()
    }

    fn team(&self, name: &str, mode: u8, team: &Team, members: &BTreeSet<String>) -> Bytes {
        let mut packet = PacketWriter::new(0x3e).string(name).u8(mode);
        if matches!(mode, 0 | 2) {
            packet = packet
                .string(&team.title)
                .string(&team.prefix)
                .string(&team.suffix)
                .u8(team.friendly_fire as u8 | (team.see_invisible as u8) << 1)
                .string(&team.name_tags)
                .i8(team.color);
        }

        if matches!(mode, 0 | 3 | 4) {
            packet = packet.varint(members.len() as i32).each(members, |packet, member| packet.string(member));
        }

        packet.finish()
    }
}
