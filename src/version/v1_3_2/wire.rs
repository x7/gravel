use bytes::Bytes;

use super::incoming;
use crate::game::hanging::old_direction;
use crate::net::codec::{Decoded, PacketWriter};
use crate::net::packets::*;
use crate::net::serverbound::Serverbound;
use crate::version::v1_4_7::wire::Packets as Newer;
use crate::version::v1_6_4::wire::old_sound as newer_sound;
use crate::world::position::{BlockPos, Vec3};

const JOINED_NAMES: [&str; 8] = [
    "chicken", "cow", "creeper", "pig", "sheep", "skeleton", "spider", "zombie",
];

pub struct Packets;

fn old_sound(name: &str) -> String {
    let renamed = match newer_sound(name) {
        "damage.hit" => "damage.hurtflesh",
        "dig.glass" => "random.glass",
        "liquid.splash" | "liquid.swim" => "random.splash",
        "dig.snow" | "step.snow" => "step.cloth",
        "step.ladder" => "step.wood",
        "mob.slime.big" | "mob.slime.small" => "mob.slime",
        "mob.skeleton.death" => "mob.skeletonhurt",
        same => same,
    };
    if let Some(material) = renamed.strip_prefix("dig.") {
        return format!("step.{material}");
    }

    let joined = renamed.strip_prefix("mob.").and_then(|rest| rest.split_once('.'));

    match joined.filter(|(mob, _)| JOINED_NAMES.contains(mob)) {
        Some((mob, "say")) => format!("mob.{mob}"),
        Some((mob, event)) => format!("mob.{mob}{event}"),
        None => renamed.to_string(),
    }
}

impl Wire for Packets {
    fn based_on(&self) -> &dyn Wire {
        &Newer {
            turns_objects: false,
            wide_maps: false,
            tags_shown_items: false,
            tags_dropped_items: false,
        }
    }

    fn split(&self, data: &[u8]) -> Decoded<Option<(usize, usize)>> {
        Ok(incoming::measure(data)?.map(|len| (0, len)))
    }

    fn read(&self, data: &[u8]) -> Decoded<Serverbound> {
        incoming::read(data)
    }

    fn lists_plainly(&self) -> bool {
        true
    }

    fn field(&self, field: Field, value: &Meta) -> Vec<(u8, Meta)> {
        match field {
            Field::Small | Field::Infected | Field::Converting | Field::Bones | Field::Collar => Vec::new(),
            _ => self.based_on().field(field, value),
        }
    }

    fn spawn_painting(&self, entity: i32, art: &str, pos: BlockPos, facing: u8) -> Bytes {
        let full = self.based_on().spawn_painting(entity, art, pos, facing);
        let start = &full[..full.len() - size_of::<i32>()];

        [start, &(old_direction(facing) as i32).to_be_bytes()].concat().into()
    }

    fn time(&self, _age: i64, day_time: i64) -> Bytes {
        PacketWriter::new(0x03).i64(day_time).finish()
    }

    fn world_event(&self, event: i32, pos: BlockPos, data: i32) -> Bytes {
        let full = self.based_on().world_event(event, pos, data);

        full.slice(..full.len() - 1)
    }

    fn sound(&self, name: &str, spot: Vec3, volume: f32, pitch: f32) -> Bytes {
        self.based_on().sound(&old_sound(name), spot, volume, pitch)
    }
}
