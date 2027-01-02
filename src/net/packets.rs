use std::collections::BTreeSet;
use std::io;

use bytes::Bytes;

use super::Profile;
use super::codec::{Decoded, PacketReader, PacketWriter};
use super::login::{Greeting, KeyExchange};
use super::serverbound::Serverbound;
use crate::data::blocks::BlockState;
use crate::data::effects::Effect;
use crate::game::maps::Icon;
use crate::game::scores::{Objective, Team};
use crate::game::trading::Trade;
use crate::item::{ItemStack, Slot};
use crate::nbt::Compound;
use crate::version::wire;
use crate::world::chunk::Chunk;
use crate::world::level::Border;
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

pub const IN_LOVE: i8 = 18;
pub const OLD_ID: i32 = 0x100;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Flags,
    Air,
    Name,
    NameShown,
    Health,
    BossHealth,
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
    Fuse,
    Second,
    Third,
    Owner,
    Begging,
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
        Meta::Item(value) => wire().shown_item(writer.u8(5 << 5 | key), value),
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
        Field::Main | Field::Fuse | Field::Carried | Field::CartFuel | Field::BossHealth => 16,
        Field::Second | Field::Owner | Field::Absorption => 17,
        Field::Third | Field::Screaming | Field::Score => 18,
        Field::Begging => 19,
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
    pub seed: i64,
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

pub fn write_blast(writer: PacketWriter, spot: Vec3, radius: f32, broken: &[BlockPos], push: Vec3) -> PacketWriter {
    let middle = BlockPos::containing(spot);
    let writer = writer.f32(radius).i32(broken.len() as i32).each(broken, |writer, pos| {
        writer.i8((pos.x - middle.x) as i8).i8((pos.y - middle.y) as i8).i8((pos.z - middle.z) as i8)
    });

    writer.f32(push.x as f32).f32(push.y as f32).f32(push.z as f32)
}

pub struct Attribute {
    pub name: &'static str,
    pub base: f64,
    pub modifiers: Vec<(u128, f64, i8)>,
}

impl Attribute {
    pub fn total(&self) -> f64 {
        let of =
            |kind: i8| self.modifiers.iter().filter(move |(_, _, known)| *known == kind).map(|(_, amount, _)| *amount);
        let sum = self.base + of(0).sum::<f64>();
        let scaled = sum + sum * of(1).sum::<f64>();

        of(2).fold(scaled, |total, amount| total * (1.0 + amount))
    }
}

pub fn write_trade(writer: PacketWriter, trade: &Trade) -> PacketWriter {
    let writer = writer.slot(&Some(trade.buy.clone())).slot(&Some(trade.sell.clone())).bool(trade.extra.is_some());
    let writer = writer.each(&trade.extra, |writer, extra| writer.slot(&Some(extra.clone())));

    writer.bool(trade.uses >= trade.max)
}

macro_rules! packets {
    ($($name:ident($($arg:ident: $kind:ty),*) $(-> $ret:ty)?;)*) => {
        pub trait Wire: Sync {
            fn based_on(&self) -> &dyn Wire;

            $(fn $name(&self, $($arg: $kind),*) $(-> $ret)? {
                self.based_on().$name($($arg),*)
            })*
        }
    };
}

packets! {
    packet_id(id: i32) -> u8;
    split(data: &[u8]) -> Decoded<Option<(usize, usize)>>;
    write_length(out: &mut Vec<u8>, len: usize);
    write_number(out: &mut Vec<u8>, value: i32);
    write_text(out: &mut Vec<u8>, text: &str);
    read_text(packet: &mut PacketReader, max_chars: usize) -> Decoded<String>;
    greeting() -> Greeting;
    lists_plainly() -> bool;
    key_exchange(online: bool) -> Option<KeyExchange>;
    accept(profile: &Profile) -> Bytes;
    refuse(reason: &str) -> Bytes;
    compresses() -> bool;
    player_id(uuid: u128) -> String;
    key(writer: PacketWriter, bytes: &[u8]) -> PacketWriter;
    read_key(packet: &mut PacketReader) -> Decoded<Vec<u8>>;
    tags_item(id: i16) -> bool;
    write_tag(out: &mut Vec<u8>, tag: Option<&Compound>);
    read_tag(data: &mut &[u8]) -> io::Result<Option<Compound>>;
    read(data: &[u8]) -> Decoded<Serverbound>;
    field(field: Field, value: &Meta) -> Vec<(u8, Meta)>;
    shown_item(writer: PacketWriter, item: &Slot) -> PacketWriter;
    seal(packet: Bytes) -> Bytes;
    lift(object: u8) -> f64;
    chunk(chunk: &Chunk) -> Bytes;
    room_for_chunk(pos: ChunkPos) -> Bytes;
    unload_chunk(pos: ChunkPos) -> Bytes;
    trades(window: u8, offers: &[Trade]) -> Bytes;
    keep_alive(id: i32) -> Bytes;
    join_game(join: &JoinGame) -> Bytes;
    chat(message: &str) -> Bytes;
    raw_chat(json: &str, position: i8) -> Bytes;
    time(age: i64, day_time: i64) -> Bytes;
    equipment(entity: i32, slot: i16, item: &Slot) -> Bytes;
    spawn_point(pos: BlockPos) -> Bytes;
    health(health: f32, food: i32, saturation: f32) -> Bytes;
    respawn(dimension: i32, difficulty: u8, mode: u8, level_type: &str, seed: i64) -> Bytes;
    position(spot: Vec3, yaw: f32, pitch: f32) -> Bytes;
    held_slot(slot: usize) -> Bytes;
    use_bed(entity: i32, pos: BlockPos) -> Bytes;
    animation(entity: i32, animation: u8) -> Bytes;
    spawn_player(entity: i32, profile: &Profile, placed: &Placed, held: i16, metadata: &Metadata) -> Bytes;
    collect(item: i32, collector: i32) -> Bytes;
    spawn_object(entity: i32, kind: u8, placed: &Placed, data: i32) -> Bytes;
    spawn_item(entity: i32, placed: &Placed, item: &Slot, metadata: &Metadata) -> Vec<Bytes>;
    spawn_mob(entity: i32, kind: u8, placed: &Placed, metadata: &Metadata) -> Bytes;
    spawn_painting(entity: i32, art: &str, pos: BlockPos, facing: u8) -> Bytes;
    attach(entity: i32, to: Option<i32>, leash: bool) -> Bytes;
    spawn_orb(entity: i32, spot: Vec3, value: i16) -> Bytes;
    velocity(entity: i32, motion: Vec3) -> Bytes;
    destroy(entities: &[i32]) -> Bytes;
    moved(entity: i32, by: [i8; 3], on_ground: bool) -> Bytes;
    turned(entity: i32, yaw: i8, pitch: i8, on_ground: bool) -> Bytes;
    moved_and_turned(entity: i32, by: [i8; 3], yaw: i8, pitch: i8, on_ground: bool) -> Bytes;
    teleport(entity: i32, spot: [i32; 3], yaw: i8, pitch: i8, on_ground: bool) -> Bytes;
    head(entity: i32, yaw: i8) -> Bytes;
    status(entity: i32, status: i8) -> Bytes;
    metadata(entity: i32, metadata: &Metadata) -> Bytes;
    effect(entity: i32, effect: &Effect) -> Bytes;
    remove_effect(entity: i32, effect: u8) -> Bytes;
    experience(progress: f32, level: i32, total: i32) -> Bytes;
    attributes(entity: i32, attributes: &[Attribute]) -> Bytes;
    block_change(pos: BlockPos, state: BlockState) -> Bytes;
    multi_block_change(chunk: ChunkPos, changes: &[(BlockPos, BlockState)]) -> Bytes;
    block_action(pos: BlockPos, first: u8, second: u8, block: u16) -> Bytes;
    break_animation(entity: i32, pos: BlockPos, stage: i8) -> Bytes;
    explosion(spot: Vec3, radius: f32, broken: &[BlockPos], push: Vec3) -> Bytes;
    world_event(event: i32, pos: BlockPos, data: i32) -> Bytes;
    sound(name: &str, spot: Vec3, volume: f32, pitch: f32) -> Bytes;
    particles(kind: i32, spot: Vec3, spread: Vec3, speed: f32, count: i32, extra: &[i32]) -> Bytes;
    landing_dust(spot: Vec3, floor: BlockState, height: i32) -> Bytes;
    game_state(reason: u8, value: f32) -> Bytes;
    lightning(entity: i32, spot: Vec3) -> Bytes;
    open_window(window: u8, kind: &str, title: &str, slots: u8) -> Bytes;
    open_horse_window(window: u8, title: &str, slots: u8, horse: i32) -> Bytes;
    close_window(window: u8) -> Bytes;
    set_slot(window: i8, slot: i16, item: &Slot) -> Bytes;
    window_items(window: u8, items: &[Slot]) -> Bytes;
    hand_over(stack: &ItemStack) -> Bytes;
    window_property(window: u8, kind: &str, property: i16, value: i16) -> Bytes;
    confirm_click(window: u8, action: i16, accepted: bool) -> Bytes;
    sign(pos: BlockPos, lines: &[String; 4]) -> Bytes;
    block_entity(pos: BlockPos, action: u8, data: &Compound) -> Bytes;
    open_sign(pos: BlockPos) -> Bytes;
    list_add(player: &Listed) -> Bytes;
    list_name(old: &Listed, name: Option<&str>) -> Vec<Bytes>;
    list_mode(uuid: u128, mode: u8) -> Bytes;
    list_pings(players: &[Listed]) -> Vec<Bytes>;
    list_remove(player: &Listed) -> Bytes;
    abilities(flags: u8, fly_speed: f32, walk_speed: f32) -> Bytes;
    tab_complete(matches: &[String]) -> Bytes;
    plugin_message(channel: &str, data: &[u8]) -> Bytes;
    brand(name: &str) -> Bytes;
    disconnect(reason: &str) -> Bytes;
    difficulty(difficulty: u8) -> Bytes;
    camera(entity: i32) -> Bytes;
    resource_pack(url: &str, hash: &str) -> Bytes;
    border(border: &Border) -> Bytes;
    map(id: i16, scale: u8, icons: &[Icon], pixels: Option<(u8, u8, Vec<u8>)>) -> Vec<Bytes>;
    map_part(id: i16, part: &[u8]) -> Bytes;
    title_json(action: i32, json: &str) -> Bytes;
    title_times(fade_in: i32, stay: i32, fade_out: i32) -> Bytes;
    title_action(action: i32) -> Bytes;
    statistics(stats: &[(&str, i32)]) -> Bytes;
    gained(name: &str, amount: i32) -> Bytes;
    objective(name: &str, mode: u8, objective: &Objective) -> Bytes;
    score(holder: &str, objective: &str, value: Option<i32>) -> Bytes;
    show_objective(slot: u8, name: &str) -> Bytes;
    team(name: &str, mode: u8, team: &Team, members: &BTreeSet<String>) -> Bytes;
}
