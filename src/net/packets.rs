use std::collections::BTreeSet;

use bytes::Bytes;

use super::codec::PacketWriter;
use super::{Profile, Property};
use crate::data::blocks::BlockState;
use crate::data::effects::Effect;
use crate::game::maps::Icon;
use crate::game::scores::{Objective, Team, render_type};
use crate::item::Slot;
use crate::nbt::Compound;
use crate::text;
use crate::world::position::{BlockPos, ChunkPos, Vec3};

pub fn fixed(value: f64) -> i32 {
    (value * 32.0).floor() as i32
}

pub fn angle(degrees: f32) -> i8 {
    (degrees as f64 * 256.0 / 360.0).floor() as i64 as i8
}

fn speed(value: f64) -> i16 {
    (value.clamp(-3.9, 3.9) * 8000.0) as i16
}

fn write_motion(writer: PacketWriter, motion: Vec3) -> PacketWriter {
    writer.i16(speed(motion.x)).i16(speed(motion.y)).i16(speed(motion.z))
}

fn write_spot(writer: PacketWriter, spot: Vec3) -> PacketWriter {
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

pub type Metadata = Vec<(u8, Meta)>;

fn write_metadata(writer: PacketWriter, metadata: &Metadata) -> PacketWriter {
    let write = |writer: PacketWriter, (key, value): &(u8, Meta)| match value {
        Meta::Byte(value) => writer.u8(*key).i8(*value),
        Meta::Short(value) => writer.u8(1 << 5 | key).i16(*value),
        Meta::Int(value) => writer.u8(2 << 5 | key).i32(*value),
        Meta::Float(value) => writer.u8(3 << 5 | key).f32(*value),
        Meta::Text(value) => writer.u8(4 << 5 | key).string(value),
        Meta::Item(value) => writer.u8(5 << 5 | key).slot(value),
        Meta::Turn(turn) => writer.u8(7 << 5 | key).each(turn, |writer, value| writer.f32(*value)),
    };

    writer.each(metadata, write).u8(127)
}

pub fn keep_alive(id: i32) -> Bytes {
    PacketWriter::new(0x00).varint(id).finish()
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

pub fn join_game(join: &JoinGame) -> Bytes {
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

pub fn chat(message: &str) -> Bytes {
    raw_chat(&text::json(message), 0)
}

pub fn raw_chat(json: &str, position: i8) -> Bytes {
    PacketWriter::new(0x02).string(json).i8(position).finish()
}

pub fn time(age: i64, day_time: i64) -> Bytes {
    PacketWriter::new(0x03).i64(age).i64(day_time).finish()
}

pub fn equipment(entity: i32, slot: i16, item: &Slot) -> Bytes {
    PacketWriter::new(0x04).varint(entity).i16(slot).slot(item).finish()
}

pub fn spawn_point(pos: BlockPos) -> Bytes {
    PacketWriter::new(0x05).position(pos).finish()
}

pub fn health(health: f32, food: i32, saturation: f32) -> Bytes {
    PacketWriter::new(0x06).f32(health).varint(food).f32(saturation).finish()
}

pub fn respawn(dimension: i32, difficulty: u8, mode: u8, level_type: &str) -> Bytes {
    PacketWriter::new(0x07).i32(dimension).u8(difficulty).u8(mode).string(level_type).finish()
}

pub fn position(spot: Vec3, yaw: f32, pitch: f32) -> Bytes {
    PacketWriter::new(0x08).f64(spot.x).f64(spot.y).f64(spot.z).f32(yaw).f32(pitch).i8(0).finish()
}

pub fn held_slot(slot: usize) -> Bytes {
    PacketWriter::new(0x09).i8(slot as i8).finish()
}

pub fn use_bed(entity: i32, pos: BlockPos) -> Bytes {
    PacketWriter::new(0x0a).varint(entity).position(pos).finish()
}

pub const SWING: u8 = 0;
pub const LEAVE_BED: u8 = 2;
pub const CRITICAL: u8 = 4;
pub const MAGIC_CRITICAL: u8 = 5;

pub fn animation(entity: i32, animation: u8) -> Bytes {
    PacketWriter::new(0x0b).varint(entity).u8(animation).finish()
}

pub struct Placed {
    pub spot: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub head: f32,
    pub motion: Vec3,
}

pub fn spawn_player(entity: i32, uuid: u128, placed: &Placed, held: i16, metadata: &Metadata) -> Bytes {
    let writer = write_spot(PacketWriter::new(0x0c).varint(entity).uuid(uuid), placed.spot);

    write_metadata(writer.i8(angle(placed.yaw)).i8(angle(placed.pitch)).i16(held), metadata).finish()
}

pub fn collect(item: i32, collector: i32) -> Bytes {
    PacketWriter::new(0x0d).varint(item).varint(collector).finish()
}

pub fn spawn_object(entity: i32, kind: u8, placed: &Placed, data: i32) -> Bytes {
    let writer = write_spot(PacketWriter::new(0x0e).varint(entity).u8(kind), placed.spot);
    let writer = writer.i8(angle(placed.pitch)).i8(angle(placed.yaw)).i32(data);
    if data == 0 {
        return writer.finish();
    }

    write_motion(writer, placed.motion).finish()
}

pub fn spawn_mob(entity: i32, kind: u8, placed: &Placed, metadata: &Metadata) -> Bytes {
    let writer = write_spot(PacketWriter::new(0x0f).varint(entity).u8(kind), placed.spot);
    let writer = writer.i8(angle(placed.yaw)).i8(angle(placed.pitch)).i8(angle(placed.head));

    write_metadata(write_motion(writer, placed.motion), metadata).finish()
}

pub fn spawn_painting(entity: i32, art: &str, pos: BlockPos, facing: u8) -> Bytes {
    PacketWriter::new(0x10).varint(entity).string(art).position(pos).u8(facing).finish()
}

pub fn attach(entity: i32, to: Option<i32>, leash: bool) -> Bytes {
    PacketWriter::new(0x1b).i32(entity).i32(to.unwrap_or(-1)).bool(leash).finish()
}

pub fn spawn_orb(entity: i32, spot: Vec3, value: i16) -> Bytes {
    write_spot(PacketWriter::new(0x11).varint(entity), spot).i16(value).finish()
}

pub fn velocity(entity: i32, motion: Vec3) -> Bytes {
    write_motion(PacketWriter::new(0x12).varint(entity), motion).finish()
}

pub fn destroy(entities: &[i32]) -> Bytes {
    let writer = PacketWriter::new(0x13).varint(entities.len() as i32);

    writer.each(entities, |writer, entity| writer.varint(*entity)).finish()
}

pub fn moved(entity: i32, by: [i8; 3], on_ground: bool) -> Bytes {
    PacketWriter::new(0x15).varint(entity).i8(by[0]).i8(by[1]).i8(by[2]).bool(on_ground).finish()
}

pub fn turned(entity: i32, yaw: i8, pitch: i8, on_ground: bool) -> Bytes {
    PacketWriter::new(0x16).varint(entity).i8(yaw).i8(pitch).bool(on_ground).finish()
}

pub fn moved_and_turned(entity: i32, by: [i8; 3], yaw: i8, pitch: i8, on_ground: bool) -> Bytes {
    let writer = PacketWriter::new(0x17).varint(entity).i8(by[0]).i8(by[1]).i8(by[2]);

    writer.i8(yaw).i8(pitch).bool(on_ground).finish()
}

pub fn teleport(entity: i32, spot: [i32; 3], yaw: i8, pitch: i8, on_ground: bool) -> Bytes {
    let writer = PacketWriter::new(0x18).varint(entity).i32(spot[0]).i32(spot[1]).i32(spot[2]);

    writer.i8(yaw).i8(pitch).bool(on_ground).finish()
}

pub fn head(entity: i32, yaw: i8) -> Bytes {
    PacketWriter::new(0x19).varint(entity).i8(yaw).finish()
}

pub fn status(entity: i32, status: i8) -> Bytes {
    PacketWriter::new(0x1a).i32(entity).i8(status).finish()
}

pub fn metadata(entity: i32, metadata: &Metadata) -> Bytes {
    write_metadata(PacketWriter::new(0x1c).varint(entity), metadata).finish()
}

pub fn effect(entity: i32, effect: &Effect) -> Bytes {
    PacketWriter::new(0x1d)
        .varint(entity)
        .u8(effect.id)
        .u8(effect.amplifier)
        .varint(effect.duration.min(32767))
        .bool(!effect.particles)
        .finish()
}

pub fn remove_effect(entity: i32, effect: u8) -> Bytes {
    PacketWriter::new(0x1e).varint(entity).u8(effect).finish()
}

pub fn experience(progress: f32, level: i32, total: i32) -> Bytes {
    PacketWriter::new(0x1f).f32(progress).varint(level).varint(total).finish()
}

pub struct Attribute {
    pub name: &'static str,
    pub base: f64,
    pub modifiers: Vec<(u128, f64, i8)>,
}

pub fn attributes(entity: i32, attributes: &[Attribute]) -> Bytes {
    let writer = PacketWriter::new(0x20).varint(entity).i32(attributes.len() as i32);
    let write = |writer: PacketWriter, attribute: &Attribute| {
        let writer = writer.string(attribute.name).f64(attribute.base).varint(attribute.modifiers.len() as i32);
        writer.each(&attribute.modifiers, |writer, (uuid, amount, kind)| writer.uuid(*uuid).f64(*amount).i8(*kind))
    };

    writer.each(attributes, write).finish()
}

pub fn block_change(pos: BlockPos, state: BlockState) -> Bytes {
    PacketWriter::new(0x23).position(pos).varint(state.0 as i32).finish()
}

pub fn multi_block_change(chunk: ChunkPos, changes: &[(BlockPos, BlockState)]) -> Bytes {
    let writer = PacketWriter::new(0x22).i32(chunk.x).i32(chunk.z).varint(changes.len() as i32);
    let write = |writer: PacketWriter, (pos, state): &(BlockPos, BlockState)| {
        writer.u8(((pos.x & 15) << 4 | pos.z & 15) as u8).u8(pos.y as u8).varint(state.0 as i32)
    };

    writer.each(changes, write).finish()
}

pub fn block_action(pos: BlockPos, first: u8, second: u8, block: u16) -> Bytes {
    PacketWriter::new(0x24).position(pos).u8(first).u8(second).varint(block as i32).finish()
}

pub fn break_animation(entity: i32, pos: BlockPos, stage: i8) -> Bytes {
    PacketWriter::new(0x25).varint(entity).position(pos).i8(stage).finish()
}

pub fn explosion(spot: Vec3, radius: f32, broken: &[BlockPos], push: Vec3) -> Bytes {
    let middle = BlockPos::containing(spot);
    let writer = PacketWriter::new(0x27).f32(spot.x as f32).f32(spot.y as f32).f32(spot.z as f32);
    let writer = writer.f32(radius).i32(broken.len() as i32).each(broken, |writer, pos| {
        writer.i8((pos.x - middle.x) as i8).i8((pos.y - middle.y) as i8).i8((pos.z - middle.z) as i8)
    });

    writer.f32(push.x as f32).f32(push.y as f32).f32(push.z as f32).finish()
}

pub fn world_event(event: i32, pos: BlockPos, data: i32) -> Bytes {
    PacketWriter::new(0x28).i32(event).position(pos).i32(data).bool(false).finish()
}

pub fn sound(name: &str, spot: Vec3, volume: f32, pitch: f32) -> Bytes {
    let axis = |value: f64| (value * 8.0) as i32;
    let writer = PacketWriter::new(0x29).string(name).i32(axis(spot.x)).i32(axis(spot.y)).i32(axis(spot.z));

    writer.f32(volume).u8((pitch * 63.0).clamp(0.0, 255.0) as u8).finish()
}

pub fn particles(kind: i32, spot: Vec3, spread: Vec3, speed: f32, count: i32, extra: &[i32]) -> Bytes {
    let writer = PacketWriter::new(0x2a).i32(kind).bool(false);
    let writer = writer.f32(spot.x as f32).f32(spot.y as f32).f32(spot.z as f32);
    let writer = writer.f32(spread.x as f32).f32(spread.y as f32).f32(spread.z as f32);

    writer.f32(speed).i32(count).each(extra, |writer, value| writer.varint(*value)).finish()
}

pub fn game_state(reason: u8, value: f32) -> Bytes {
    PacketWriter::new(0x2b).u8(reason).f32(value).finish()
}

pub fn lightning(entity: i32, spot: Vec3) -> Bytes {
    write_spot(PacketWriter::new(0x2c).varint(entity).i8(1), spot).finish()
}

pub fn open_window(window: u8, kind: &str, title: &str, slots: u8) -> Bytes {
    PacketWriter::new(0x2d).u8(window).string(kind).string(title).u8(slots).finish()
}

pub fn open_horse_window(window: u8, title: &str, slots: u8, horse: i32) -> Bytes {
    PacketWriter::new(0x2d).u8(window).string("EntityHorse").string(title).u8(slots).i32(horse).finish()
}

pub fn close_window(window: u8) -> Bytes {
    PacketWriter::new(0x2e).u8(window).finish()
}

pub fn set_slot(window: i8, slot: i16, item: &Slot) -> Bytes {
    PacketWriter::new(0x2f).i8(window).i16(slot).slot(item).finish()
}

pub fn window_items(window: u8, items: &[Slot]) -> Bytes {
    let writer = PacketWriter::new(0x30).u8(window).i16(items.len() as i16);

    writer.each(items, PacketWriter::slot).finish()
}

pub fn window_property(window: u8, property: i16, value: i16) -> Bytes {
    PacketWriter::new(0x31).u8(window).i16(property).i16(value).finish()
}

pub fn confirm_click(window: u8, action: i16, accepted: bool) -> Bytes {
    PacketWriter::new(0x32).u8(window).i16(action).bool(accepted).finish()
}

pub fn sign(pos: BlockPos, lines: &[String; 4]) -> Bytes {
    PacketWriter::new(0x33).position(pos).each(lines, |writer, line| writer.string(line)).finish()
}

pub fn block_entity(pos: BlockPos, action: u8, data: &Compound) -> Bytes {
    PacketWriter::new(0x35).position(pos).u8(action).nbt(data).finish()
}

pub fn open_sign(pos: BlockPos) -> Bytes {
    PacketWriter::new(0x36).position(pos).finish()
}

fn write_name(writer: PacketWriter, name: Option<&str>) -> PacketWriter {
    let writer = writer.bool(name.is_some());

    writer.each(name, |writer, name| writer.string(&text::json(name)))
}

pub fn list_add(profile: &Profile, mode: u8, ping: i32, name: Option<&str>) -> Bytes {
    let writer = PacketWriter::new(0x38).varint(0).varint(1).uuid(profile.uuid).string(&profile.name);
    let write = |writer: PacketWriter, property: &Property| {
        let writer = writer.string(&property.name).string(&property.value).bool(property.signature.is_some());
        writer.each(&property.signature, |writer, signature| writer.string(signature))
    };
    let writer = writer.varint(profile.properties.len() as i32).each(&profile.properties, write);

    write_name(writer.varint(mode as i32).varint(ping), name).finish()
}

pub fn list_name(uuid: u128, name: Option<&str>) -> Bytes {
    write_name(PacketWriter::new(0x38).varint(3).varint(1).uuid(uuid), name).finish()
}

pub fn list_mode(uuid: u128, mode: u8) -> Bytes {
    PacketWriter::new(0x38).varint(1).varint(1).uuid(uuid).varint(mode as i32).finish()
}

pub fn list_pings(pings: &[(u128, i32)]) -> Bytes {
    let writer = PacketWriter::new(0x38).varint(2).varint(pings.len() as i32);

    writer.each(pings, |writer, (uuid, ping)| writer.uuid(*uuid).varint(*ping)).finish()
}

pub fn list_remove(uuid: u128) -> Bytes {
    PacketWriter::new(0x38).varint(4).varint(1).uuid(uuid).finish()
}

pub fn abilities(flags: u8, fly_speed: f32, walk_speed: f32) -> Bytes {
    PacketWriter::new(0x39).u8(flags).f32(fly_speed).f32(walk_speed).finish()
}

pub fn tab_complete(matches: &[String]) -> Bytes {
    let writer = PacketWriter::new(0x3a).varint(matches.len() as i32);

    writer.each(matches, |writer, found| writer.string(found)).finish()
}

pub fn plugin_message(channel: &str, data: &[u8]) -> Bytes {
    PacketWriter::new(0x3f).string(channel).raw(data).finish()
}

pub fn disconnect(reason: &str) -> Bytes {
    PacketWriter::new(0x40).string(&text::json(reason)).finish()
}

pub fn difficulty(difficulty: u8) -> Bytes {
    PacketWriter::new(0x41).u8(difficulty).finish()
}

pub fn camera(entity: i32) -> Bytes {
    PacketWriter::new(0x43).varint(entity).finish()
}

pub fn resource_pack(url: &str, hash: &str) -> Bytes {
    PacketWriter::new(0x48).string(url).string(hash).finish()
}

pub fn border(border: &crate::world::level::Border) -> Bytes {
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

pub fn map(id: i16, scale: u8, icons: &[Icon], pixels: Option<(u8, u8, Vec<u8>)>) -> Bytes {
    let packet = PacketWriter::new(0x34).varint(id as i32).u8(scale).varint(icons.len() as i32);
    let packet = packet.each(icons, |packet, icon| packet.u8(icon.kind << 4 | icon.turn).i8(icon.x).i8(icon.z));

    match pixels {
        Some((first, columns, pixels)) => {
            packet.u8(columns).u8(128).u8(first).u8(0).varint(pixels.len() as i32).raw(&pixels).finish()
        }
        None => packet.u8(0).finish(),
    }
}

pub fn title_json(action: i32, json: &str) -> Bytes {
    PacketWriter::new(0x45).varint(action).string(json).finish()
}

pub fn title_times(fade_in: i32, stay: i32, fade_out: i32) -> Bytes {
    PacketWriter::new(0x45).varint(2).i32(fade_in).i32(stay).i32(fade_out).finish()
}

pub fn title_action(action: i32) -> Bytes {
    PacketWriter::new(0x45).varint(action).finish()
}

pub fn statistics<'a>(stats: impl ExactSizeIterator<Item = (&'a str, i32)>) -> Bytes {
    PacketWriter::new(0x37)
        .varint(stats.len() as i32)
        .each(stats, |packet, (name, value)| packet.string(name).varint(value))
        .finish()
}

pub fn objective(name: &str, mode: u8, objective: &Objective) -> Bytes {
    let packet = PacketWriter::new(0x3b).string(name).u8(mode);
    if mode == 1 {
        return packet.finish();
    }

    packet.string(&objective.title).string(render_type(objective)).finish()
}

pub fn score(holder: &str, objective: &str, value: Option<i32>) -> Bytes {
    let packet = PacketWriter::new(0x3c).string(holder).u8(value.is_none() as u8).string(objective);

    match value {
        Some(value) => packet.varint(value).finish(),
        None => packet.finish(),
    }
}

pub fn show_objective(slot: u8, name: &str) -> Bytes {
    PacketWriter::new(0x3d).u8(slot).string(name).finish()
}

pub fn team(name: &str, mode: u8, team: &Team, members: &BTreeSet<String>) -> Bytes {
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
