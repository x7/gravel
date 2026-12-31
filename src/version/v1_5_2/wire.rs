use bytes::Bytes;

use super::incoming;
use crate::net::codec::{Decoded, PacketWriter};
use crate::net::packets::*;
use crate::net::serverbound::Serverbound;
use crate::text;
use crate::version::v1_6_4::{stats, wire::Packets as Newer};
use crate::world::position::Vec3;

const CHAT_LINE: usize = 119;

pub struct Packets;

fn split_line(line: &str) -> Vec<String> {
    let mut ret = vec![String::new()];
    let mut style = String::new();
    let mut letters = line.chars();
    while let Some(letter) = letters.next() {
        let code = letters.clone().next().filter(|_| letter == '§');
        let piece: String = [Some(letter), code].into_iter().flatten().collect();
        if let Some(code) = code {
            letters.next();
            style = match code {
                'k'..='o' => style + &piece,
                _ => piece.clone(),
            };
        }

        let last = ret.last_mut().unwrap();
        if last.chars().count() + piece.chars().count() > CHAT_LINE {
            ret.push(style.clone());
        }

        let last = ret.last_mut().unwrap();
        if code.is_none() || !last.ends_with(&style) {
            last.push_str(&piece);
        }
    }

    ret
}

fn write_speed(speed: f32) -> u8 {
    (speed * 255.0) as u8
}

fn old_sound(name: &str) -> &str {
    match name {
        "mob.villager.idle" => "mob.villager.default",
        "mob.villager.hit" => "mob.villager.defaulthurt",
        "mob.villager.death" => "mob.villager.defaultdeath",
        _ => name,
    }
}

impl Wire for Packets {
    fn based_on(&self) -> &dyn Wire {
        &Newer {
            sends_modifiers: false,
            opens_signs: false,
        }
    }

    fn split(&self, data: &[u8]) -> Decoded<Option<(usize, usize)>> {
        Ok(incoming::measure(data)?.map(|len| (0, len)))
    }

    fn read(&self, data: &[u8]) -> Decoded<Serverbound> {
        incoming::read(data)
    }

    fn field(&self, field: Field, value: &Meta) -> Vec<(u8, Meta)> {
        let whole = |value: &Meta| match value {
            Meta::Float(value) => Meta::Int(value.ceil() as i32),
            other => other.clone(),
        };
        let entry = match field {
            Field::Health | Field::Absorption => return Vec::new(),
            Field::BossHealth => (16, whole(value)),
            Field::Name => (5, value.clone()),
            Field::NameShown => (6, value.clone()),
            Field::EffectColor => (8, value.clone()),
            Field::Arrows => (10, value.clone()),
            Field::Wobble(_) | Field::Third => (field_key(field), whole(value)),
            _ => return self.based_on().field(field, value),
        };

        vec![entry]
    }

    fn raw_chat(&self, json: &str, position: i8) -> Bytes {
        const ABOVE_HOTBAR: i8 = 2;

        if position == ABOVE_HOTBAR {
            return Bytes::new();
        }

        let text = text::legacy_from_json(json);
        let lines = text.split('\n').flat_map(split_line);
        let packets = lines.map(|line| PacketWriter::new(0x02).string(&line).finish());

        packets.collect::<Vec<_>>().concat().into()
    }

    fn status(&self, entity: i32, status: i8) -> Bytes {
        match status {
            IN_LOVE => Bytes::new(),
            _ => self.based_on().status(entity, status),
        }
    }

    fn sound(&self, name: &str, spot: Vec3, volume: f32, pitch: f32) -> Bytes {
        self.based_on().sound(old_sound(name), spot, volume, pitch)
    }

    fn health(&self, health: f32, food: i32, saturation: f32) -> Bytes {
        PacketWriter::new(0x06).i16(health.ceil() as i16).i16(food as i16).f32(saturation).finish()
    }

    fn attach(&self, entity: i32, to: Option<i32>, leash: bool) -> Bytes {
        match leash {
            true => Bytes::new(),
            false => PacketWriter::new(0x1b).i32(entity).i32(to.unwrap_or(-1)).finish(),
        }
    }

    fn attributes(&self, _entity: i32, _attributes: &[Attribute]) -> Bytes {
        Bytes::new()
    }

    fn abilities(&self, flags: u8, fly_speed: f32, walk_speed: f32) -> Bytes {
        PacketWriter::new(0x39).u8(flags).u8(write_speed(fly_speed)).u8(write_speed(walk_speed)).finish()
    }

    fn gained(&self, name: &str, amount: i32) -> Bytes {
        const MOST: i32 = 100;
        const MOST_AT_ONCE: i32 = 2000;

        let Some(id) = stats::number(name) else {
            return Bytes::new();
        };

        let amount = amount.min(MOST_AT_ONCE);
        let whole = (0..amount / MOST).map(|_| MOST);
        let parts = whole.chain(Some(amount % MOST).filter(|rest| *rest > 0));
        let packets = parts.map(|part| PacketWriter::new(0x37).i32(id).u8(part as u8).finish());

        packets.collect::<Vec<_>>().concat().into()
    }
}
