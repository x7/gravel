use super::Game;
use super::combat::{Cause, Damage};
use super::entity::EntityKind;
use super::physics::slide;
use crate::data::items;
use crate::item::{ItemStack, Slot};
use crate::nbt::{Compound, Tag};
use crate::net::packets::{Field, Meta, Metadata};
use crate::refused;
use crate::version::wire;
use crate::world::Dimension;
use crate::world::aabb::Aabb;
use crate::world::position::{BlockPos, Vec3};

const PARTS: [&str; 6] = ["Head", "Body", "LeftArm", "RightArm", "LeftLeg", "RightLeg"];
const REST: [[f32; 3]; 6] = [
    [0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0],
    [-10.0, 0.0, -10.0],
    [-15.0, 0.0, 10.0],
    [-1.0, 0.0, -1.0],
    [1.0, 0.0, 1.0],
];

pub struct Stand {
    pub small: bool,
    pub floats: bool,
    pub arms: bool,
    pub bare: bool,
    pub marker: bool,
    pub invisible: bool,
    pub gear: [Slot; 5],
    pub pose: [[f32; 3]; 6],
    pub locked: i32,
    pub hit_at: i64,
}

impl Default for Stand {
    fn default() -> Self {
        Stand {
            small: false,
            floats: false,
            arms: false,
            bare: false,
            marker: false,
            invisible: false,
            gear: Default::default(),
            pose: REST,
            locked: 0,
            hit_at: -100,
        }
    }
}

impl Stand {
    pub fn size(&self) -> (f64, f64) {
        match (self.marker, self.small) {
            (true, _) => (0.0, 0.0),
            (_, true) => (0.25, 0.9875),
            _ => (0.5, 1.975),
        }
    }

    pub fn metadata(&self) -> Metadata {
        let flags = [self.small, self.floats, self.arms, self.bare, self.marker];
        let flags = flags.iter().enumerate().map(|(bit, on)| (*on as i8) << bit).sum();
        let turns = self.pose.iter().enumerate().map(|(part, turn)| (Field::StandTurn(part as u8), Meta::Turn(*turn)));

        [(Field::StandFlags, Meta::Byte(flags))].into_iter().chain(turns).collect()
    }

    pub fn read(compound: &Compound) -> Self {
        let on = |name: &str| compound.int_or(name, 0) != 0;
        let mut ret = Stand {
            small: on("Small"),
            floats: on("NoGravity"),
            arms: on("ShowArms"),
            bare: on("NoBasePlate"),
            marker: on("Marker"),
            invisible: on("Invisible"),
            locked: compound.int_or("DisabledSlots", 0) as i32,
            ..Stand::default()
        };
        for (slot, item) in compound.list("Equipment").iter().take(5).enumerate() {
            ret.gear[slot] = item.as_compound().and_then(ItemStack::from_nbt);
        }

        let pose = compound.compound("Pose");
        for (part, name) in PARTS.iter().enumerate() {
            let turn: Vec<f32> = pose
                .map_or(&[][..], |pose| pose.list(name))
                .iter()
                .filter_map(Tag::as_f64)
                .map(|turn| turn as f32)
                .collect();
            if let [x, y, z] = turn[..] {
                ret.pose[part] = [x, y, z];
            }
        }

        ret
    }

    pub fn write(&self, ret: Compound) -> Compound {
        let gear = self
            .gear
            .iter()
            .map(|slot| Tag::Compound(slot.as_ref().map_or_else(Compound::new, ItemStack::to_nbt)));
        let pose = PARTS.iter().zip(&self.pose).fold(Compound::new(), |pose, (name, turn)| {
            pose.with(name, turn.iter().map(|turn| Tag::Float(*turn)).collect::<Vec<_>>())
        });

        ret.with("Small", self.small)
            .with("NoGravity", self.floats)
            .with("ShowArms", self.arms)
            .with("NoBasePlate", self.bare)
            .with("Marker", self.marker)
            .with("Invisible", self.invisible)
            .with("DisabledSlots", self.locked)
            .with("Equipment", gear.collect::<Vec<_>>())
            .with("Pose", pose)
    }

    fn slot_at(&self, height: f64) -> usize {
        let height = [height, height * 2.0][self.small as usize];
        let band = |low: f64, high: f64| (low..high).contains(&height);
        let found = [
            (1, band(0.1, 0.55)),
            (3, band(0.9, 1.6)),
            (2, band(0.4, 1.2)),
            (4, height >= 1.6),
        ];
        let worn = |slot: usize| self.gear[slot].is_some();

        found.into_iter().find(|(slot, hit)| *hit && worn(*slot)).map_or(0, |(slot, _)| slot)
    }
}

fn slot_for(item: i16) -> usize {
    items::armor_slot(item).map_or(0, |slot| 4 - slot)
}

impl Game {
    pub fn place_stand(&mut self, id: i32, pos: BlockPos) -> bool {
        let player = &self.players[&id];
        let (dimension, yaw) = (player.body.dimension, player.body.yaw);
        let spot = pos.middle();
        let area = Aabb::standing(spot, 0.5, 1.975);
        let world = self.world(dimension);
        let clear = world.block(pos).is_replaceable() && world.block(pos.up()).is_replaceable() && world.is_free(&area);
        let taken = self.entities.values().any(|entity| {
            entity.is_object() && entity.body.dimension == dimension && entity.body.aabb().intersects(&area)
        });
        if !clear || taken {
            return false;
        }

        let stand = self.spawn(dimension, spot, Vec3::ZERO, EntityKind::Stand(Box::default()));
        let turned = ((yaw - 180.0 + 22.5) / 45.0).floor() * 45.0;
        self.entities.get_mut(&stand).unwrap().body.yaw = turned;
        self.sound(dimension, spot, "dig.wood", 0.75, 0.8);

        true
    }

    pub fn tick_stand(&mut self, id: i32) {
        let (entity, world) = self.entity_and_world(id);
        let EntityKind::Stand(stand) = &entity.kind else {
            return;
        };

        if stand.floats || stand.marker || entity.body.vehicle.is_some() {
            return;
        }

        entity.body.motion.y = (entity.body.motion.y - 0.08) * 0.98;
        slide(world, entity, 0.0);
        let friction = [0.91, 0.546][entity.body.on_ground as usize];
        entity.body.motion.x *= friction;
        entity.body.motion.z *= friction;
    }

    pub fn use_stand(&mut self, id: i32, target: i32, height: f64) {
        let player = &self.players[&id];
        let held = player.inventory.held_item().clone();
        let Some(entity) = self.entities.get_mut(&target) else {
            return;
        };

        let EntityKind::Stand(stand) = &mut entity.kind else {
            return;
        };

        let named = held.as_ref().filter(|stack| stack.id == items::NAME_TAG).and_then(ItemStack::display_name);
        if stand.marker {
            return;
        }

        if let Some(name) = named {
            entity.body.name = Some(name.to_string());
            entity.body.name_shown = true;
            return self.players.get_mut(&id).unwrap().use_up_held();
        }

        let slot = match &held {
            Some(stack) => slot_for(stack.id),
            None => stand.slot_at(height),
        };
        let blocked = stand.locked & (1 << slot) != 0 || slot == 0 && !stand.arms;
        let same = held.is_none() && stand.gear[slot].is_none();
        if blocked || same {
            return;
        }

        let old = stand.gear[slot].clone();
        if refused!(self, "stand", id, target, &held, &old, slot as i32) {
            return self.resend_held(id);
        }

        let Some(EntityKind::Stand(stand)) = self.entities.get_mut(&target).map(|entity| &mut entity.kind) else {
            return;
        };

        let single = held.as_ref().map(|stack| stack.with_count(1));
        let old = std::mem::replace(&mut stand.gear[slot], single);
        let player = self.players.get_mut(&id).unwrap();
        player.use_up_held();
        let Some(old) = old else {
            return;
        };

        if player.inventory.held_item().is_none() {
            *player.inventory.held_mut() = Some(old);
            return;
        }

        self.give(id, old);
    }

    pub fn strike_stand(&mut self, id: i32, damage: &Damage, creative: bool) {
        let now = self.tick;
        let entity = self.entities.get_mut(&id).unwrap();
        let (dimension, pos, block) = (entity.body.dimension, entity.body.pos, entity.body.block());
        let EntityKind::Stand(stand) = &mut entity.kind else {
            return;
        };

        let twice = now - std::mem::replace(&mut stand.hit_at, now) <= 5;
        let shot = matches!(damage.cause, Cause::Arrow | Cause::Explosion | Cause::Kill);
        if stand.invisible && !creative && damage.cause != Cause::Kill {
            return;
        }

        if !twice && !shot && !creative {
            self.send_viewers(id, false, wire().status(id, 32));
            return self.sound(dimension, pos, "dig.wood", 1.0, 1.0);
        }

        let gear: Vec<ItemStack> = stand.gear.iter_mut().filter_map(Option::take).collect();
        entity.body.removed = true;
        let dust = wire().particles(37, pos.raised(1.3), Vec3::new(0.125, 0.5, 0.125), 0.05, 10, &[5]);
        self.send_near(dimension, pos, 32.0, None, dust);
        let shell = (!creative).then(|| ItemStack::new(items::ARMOR_STAND, 1, 0));
        self.drop_all(dimension, block, gear.into_iter().chain(shell));
    }

    pub fn drop_all(&mut self, dimension: Dimension, pos: BlockPos, loot: impl Iterator<Item = ItemStack>) {
        loot.for_each(|stack| self.scatter_item(dimension, pos, stack));
    }
}
