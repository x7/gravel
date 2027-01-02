use std::collections::BTreeSet;

use super::cart::Cart;
use super::hanging::Hung;
use super::mob::{Mob, MobKind};
use super::plugins::wire::Place;
use super::stand::Stand;
use crate::data::blocks::BlockState;
use crate::data::effects::{self, Effect};
use crate::data::items;
use crate::item::{ItemStack, Slot};
use crate::nbt::Compound;
use crate::net::packets::{Field, Meta, Metadata};
use crate::version::rules;
use crate::world::Dimension;
use crate::world::aabb::Aabb;
use crate::world::position::{BlockPos, Vec3};

pub const FULL_IMMUNITY: i32 = 20;

pub struct Tracker {
    pub range: f64,
    pub every: i64,
    pub viewers: BTreeSet<i32>,
    pub spot: [i32; 3],
    pub turn: [i8; 3],
    pub motion: Vec3,
    pub since_teleport: i32,
    pub metadata: Metadata,
    pub equipment: [Slot; 5],
}

pub struct Body {
    pub id: i32,
    pub uuid: u128,
    pub dimension: Dimension,
    pub pos: Vec3,
    pub motion: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub head: f32,
    pub on_ground: bool,
    pub fall_distance: f32,
    pub walked: f32,
    pub next_step: f32,
    pub was_wet: bool,
    pub width: f64,
    pub height: f64,
    pub fire: i32,
    pub age: i64,
    pub removed: bool,
    pub push_motion: bool,
    pub portal_ticks: i32,
    pub portal_cooldown: i32,
    pub vehicle: Option<i32>,
    pub rider: Option<i32>,
    pub name: Option<String>,
    pub name_shown: bool,
    pub silent: bool,
    pub invulnerable: bool,
    pub stats: Compound,
    pub tracker: Tracker,
}

#[derive(Clone, Default)]
pub struct Living {
    pub health: f32,
    pub max_health: f32,
    pub absorption: f32,
    pub unpaid: i32,
    pub resistant: i32,
    pub last_damage: f32,
    pub effects: Vec<Effect>,
    pub air: i32,
    pub death_ticks: i32,
    pub attacker: Option<i32>,
    pub attacked_ago: i32,
    pub arrows: u8,
    pub immunity: i32,
}

pub struct Arrow {
    pub damage: f64,
    pub punch: i32,
    pub critical: bool,
    pub can_pick_up: bool,
    pub stuck_in: Option<(BlockPos, BlockState)>,
    pub stuck_ticks: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Thrown {
    Snowball,
    Egg,
    Pearl,
    Potion,
    ExperienceBottle,
    SmallFireball,
    Fireball,
    WitherSkull,
}

#[derive(Clone, Default)]
pub struct Wobble {
    pub time: i32,
    pub direction: i32,
    pub damage: f32,
}

pub enum EntityKind {
    Item {
        stack: ItemStack,
        pickup_delay: i32,
    },
    Orb {
        value: i32,
        pickup_delay: i32,
    },
    Arrow(Arrow),
    Thrown {
        kind: Thrown,
        stack: ItemStack,
    },
    Hook {
        caught: Option<i32>,
        bite: i32,
        wait: i32,
        stuck_in: Option<BlockPos>,
    },
    Tnt {
        fuse: i32,
    },
    Falling {
        state: BlockState,
    },
    Mob(Box<Mob>),
    Boat {
        wobble: Wobble,
        power: f64,
    },
    Cart(Box<Cart>),
    Frame {
        hung: Hung,
        item: Slot,
        turn: u8,
    },
    Painting {
        hung: Hung,
        art: usize,
    },
    Stand(Box<Stand>),
    Knot {
        pos: BlockPos,
    },
    Crystal,
    Rocket {
        stack: ItemStack,
        life: i32,
    },
    Eye {
        goal: Vec3,
        life: i32,
        breaks: bool,
    },
}

pub struct Entity {
    pub body: Body,
    pub living: Option<Living>,
    pub owner: Option<i32>,
    pub blast: Option<f32>,
    pub kind: EntityKind,
}

impl Thrown {
    pub fn stack(self) -> ItemStack {
        let id = match self {
            Thrown::Snowball => items::SNOWBALL,
            Thrown::Egg => items::EGG,
            Thrown::Pearl => items::ENDER_PEARL,
            Thrown::Potion => items::POTION,
            Thrown::ExperienceBottle => items::EXPERIENCE_BOTTLE,
            _ => items::FIRE_CHARGE,
        };

        ItemStack::new(id, 1, 0)
    }

    fn name(self) -> &'static str {
        match self {
            Thrown::Snowball => "Snowball",
            Thrown::Egg => "ThrownEgg",
            Thrown::Pearl => "ThrownEnderpearl",
            Thrown::Potion => "ThrownPotion",
            Thrown::ExperienceBottle => "ThrownExpBottle",
            Thrown::SmallFireball => "SmallFireball",
            Thrown::Fireball => "Fireball",
            Thrown::WitherSkull => "WitherSkull",
        }
    }
}

impl Wobble {
    pub fn metadata(&self) -> Metadata {
        vec![
            (Field::Wobble(0), Meta::Int(self.time)),
            (Field::Wobble(1), Meta::Int([self.direction, 1][(self.direction == 0) as usize])),
            (Field::Wobble(2), Meta::Float(self.damage)),
        ]
    }

    pub fn hit(&mut self, amount: f32) -> bool {
        self.direction = [1, -1][(self.direction > 0) as usize];
        self.time = 10;
        self.damage += amount * 10.0;

        self.damage > 40.0
    }

    pub fn settle(&mut self) {
        self.time = (self.time - 1).max(0);
        self.damage = (self.damage - 1.0).max(0.0);
    }
}

impl Tracker {
    pub fn new(range: f64, every: i64) -> Self {
        Tracker {
            range,
            every,
            viewers: BTreeSet::new(),
            spot: [i32::MAX; 3],
            turn: [0; 3],
            motion: Vec3::ZERO,
            since_teleport: 0,
            metadata: Vec::new(),
            equipment: Default::default(),
        }
    }
}

impl Body {
    pub fn new(id: i32, dimension: Dimension, pos: Vec3, size: (f64, f64), tracker: Tracker) -> Self {
        Body {
            id,
            uuid: rand::random(),
            dimension,
            pos,
            motion: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            head: 0.0,
            on_ground: false,
            fall_distance: 0.0,
            walked: 0.0,
            next_step: 1.0,
            was_wet: false,
            width: size.0,
            height: size.1,
            fire: 0,
            age: 0,
            removed: false,
            push_motion: false,
            portal_ticks: 0,
            portal_cooldown: 0,
            vehicle: None,
            rider: None,
            name: None,
            name_shown: false,
            silent: false,
            invulnerable: false,
            stats: Compound::new(),
            tracker,
        }
    }

    pub fn place(&self) -> Place {
        Place {
            dimension: self.dimension,
            pos: self.pos,
            yaw: self.yaw,
            pitch: self.pitch,
        }
    }

    pub fn aabb(&self) -> Aabb {
        Aabb::standing(self.pos, self.width, self.height)
    }

    pub fn touched(&self) -> Aabb {
        self.aabb().grown(-0.001, -0.001, -0.001)
    }

    pub fn block(&self) -> BlockPos {
        BlockPos::containing(self.pos)
    }

    pub fn eyes(&self) -> Vec3 {
        self.pos.raised(self.height * 0.85)
    }
}

impl Living {
    pub fn new(health: f32) -> Self {
        Living {
            health,
            max_health: health,
            air: 300,
            immunity: FULL_IMMUNITY,
            ..Living::default()
        }
    }

    pub fn is_dead(&self) -> bool {
        self.health <= 0.0
    }

    pub fn effect(&self, id: u8) -> Option<Effect> {
        self.effects.iter().find(|effect| effect.id == id).copied()
    }

    pub fn level(&self, id: u8) -> i32 {
        self.effect(id).map_or(0, |effect| effect.amplifier as i32 + 1)
    }

    pub fn metadata(&self) -> Metadata {
        vec![
            (Field::Health, Meta::Float(self.health.max(0.0))),
            (Field::EffectColor, Meta::Int(effects::mixed_color(self.effects.iter().copied()))),
            (Field::Arrows, Meta::Byte(self.arrows as i8)),
        ]
    }
}

pub fn shared_flags(body: &Body, living: Option<&Living>, extra: i8) -> (Field, Meta) {
    let burning = (body.fire > 0) as i8;
    let invisible = living.is_some_and(|living| living.effect(effects::INVISIBILITY).is_some()) as i8;
    let riding = (rules().crude.riders_are_marked && body.vehicle.is_some()) as i8;

    (Field::Flags, Meta::Byte(burning | riding << 2 | invisible << 5 | extra))
}

impl EntityKind {
    pub fn name(&self) -> &'static str {
        match self {
            EntityKind::Item { .. } => "Item",
            EntityKind::Orb { .. } => "XPOrb",
            EntityKind::Arrow(_) => "Arrow",
            EntityKind::Thrown { kind, .. } => kind.name(),
            EntityKind::Hook { .. } => "Hook",
            EntityKind::Tnt { .. } => "PrimedTnt",
            EntityKind::Falling { .. } => "FallingSand",
            EntityKind::Mob(mob) => mob.info().name,
            EntityKind::Boat { .. } => "Boat",
            EntityKind::Cart(cart) => cart.kind.name(),
            EntityKind::Frame { .. } => "ItemFrame",
            EntityKind::Painting { .. } => "Painting",
            EntityKind::Stand(_) => "ArmorStand",
            EntityKind::Knot { .. } => "LeashKnot",
            EntityKind::Crystal => "EnderCrystal",
            EntityKind::Rocket { .. } => "FireworksRocketEntity",
            EntityKind::Eye { .. } => "EyeOfEnderSignal",
        }
    }

    pub fn size(&self) -> (f64, f64) {
        match self {
            EntityKind::Orb { .. } | EntityKind::Arrow(_) => (0.5, 0.5),
            EntityKind::Tnt { .. } | EntityKind::Falling { .. } => (0.98, 0.98),
            EntityKind::Mob(mob) => mob.size(),
            EntityKind::Boat { .. } => (1.5, 0.6),
            EntityKind::Cart(_) => (0.98, 0.7),
            EntityKind::Frame { .. } | EntityKind::Painting { .. } | EntityKind::Knot { .. } => (0.5, 0.5),
            EntityKind::Stand(stand) => stand.size(),
            EntityKind::Crystal => (2.0, 2.0),
            EntityKind::Thrown {
                kind: Thrown::Fireball, ..
            } => (1.0, 1.0),
            _ => (0.25, 0.25),
        }
    }

    pub fn tracker(&self) -> Tracker {
        let pace = &rules().pace;
        match self {
            EntityKind::Item { .. } | EntityKind::Orb { .. } => Tracker::new(64.0, 20),
            EntityKind::Arrow(_) => Tracker::new(64.0, pace.arrows),
            EntityKind::Hook { .. } => Tracker::new(64.0, 5),
            EntityKind::Mob(mob) if mob.is_boss() => Tracker::new(160.0, 1),
            EntityKind::Mob(_) => Tracker::new(pace.mob_range, 3),
            EntityKind::Boat { .. } | EntityKind::Cart(_) => Tracker::new(pace.vehicles.0, pace.vehicles.1),
            EntityKind::Frame { .. } | EntityKind::Painting { .. } | EntityKind::Knot { .. } => {
                Tracker::new(160.0, 1200)
            }
            EntityKind::Stand(_) => Tracker::new(160.0, 3),
            EntityKind::Crystal => Tracker::new(256.0, 1200),
            EntityKind::Eye { .. } => Tracker::new(64.0, 4),
            EntityKind::Thrown { .. } => Tracker::new(64.0, pace.thrown),
            EntityKind::Falling { .. } => Tracker::new(160.0, 20),
            _ => Tracker::new(160.0, 10),
        }
    }
}

impl Entity {
    pub fn metadata(&self) -> Metadata {
        let mut ret = vec![shared_flags(&self.body, self.living.as_ref(), 0)];
        if let Some(living) = &self.living {
            ret.extend(living.metadata());
        }

        if let Some(name) = &self.body.name {
            ret.push((Field::Name, Meta::Text(name.clone())));
            ret.push((Field::NameShown, Meta::Byte(self.body.name_shown as i8)));
        }

        match &self.kind {
            EntityKind::Item { stack, .. } => ret.push((Field::Stack, Meta::Item(Some(stack.clone())))),
            EntityKind::Arrow(arrow) => ret.push((Field::Main, Meta::Byte(arrow.critical as i8))),
            EntityKind::Mob(mob) => {
                let health = Meta::Float(self.living.as_ref().map_or(0.0, |living| living.health.max(0.0)));
                ret.extend(mob.metadata());
                ret.extend(mob.health_field().map(|field| (field, health)));
            }
            EntityKind::Boat { wobble, .. } => ret.extend(wobble.metadata()),
            EntityKind::Cart(cart) => ret.extend(cart.metadata()),
            EntityKind::Frame { item, turn, .. } => {
                ret.push((Field::FrameItem, Meta::Item(item.clone())));
                ret.push((Field::FrameTurn, Meta::Byte(*turn as i8)));
            }
            EntityKind::Stand(stand) => {
                ret[0] = shared_flags(&self.body, None, (stand.invisible as i8) << 5);
                ret.extend(stand.metadata());
            }
            EntityKind::Rocket { stack, .. } => ret.push((Field::Firework, Meta::Item(Some(stack.clone())))),
            EntityKind::Thrown {
                kind: Thrown::WitherSkull,
                stack,
            } => ret.push((Field::Skull, Meta::Byte(stack.damage as i8))),
            _ => {}
        }

        ret
    }

    pub fn mob(&self) -> Option<&Mob> {
        match &self.kind {
            EntityKind::Mob(mob) => Some(mob),
            _ => None,
        }
    }

    pub fn mob_mut(&mut self) -> Option<&mut Mob> {
        match &mut self.kind {
            EntityKind::Mob(mob) => Some(mob),
            _ => None,
        }
    }

    pub fn slots(&self) -> Option<&Vec<Slot>> {
        match &self.kind {
            EntityKind::Cart(cart) => Some(&cart.slots),
            EntityKind::Mob(mob) => mob.horse.as_ref().map(|horse| &horse.slots),
            _ => None,
        }
    }

    pub fn slots_mut(&mut self) -> Option<&mut Vec<Slot>> {
        match &mut self.kind {
            EntityKind::Cart(cart) => Some(&mut cart.slots),
            EntityKind::Mob(mob) => mob.horse.as_mut().map(|horse| &mut horse.slots),
            _ => None,
        }
    }

    pub fn gear(&self) -> Option<&[Slot; 5]> {
        match &self.kind {
            EntityKind::Mob(mob) => Some(&mob.gear),
            EntityKind::Stand(stand) => Some(&stand.gear),
            _ => None,
        }
    }

    pub fn gear_mut(&mut self) -> Option<&mut [Slot; 5]> {
        match &mut self.kind {
            EntityKind::Mob(mob) => Some(&mut mob.gear),
            EntityKind::Stand(stand) => Some(&mut stand.gear),
            _ => None,
        }
    }

    pub fn stack(&self) -> Option<&ItemStack> {
        match &self.kind {
            EntityKind::Item { stack, .. } | EntityKind::Thrown { stack, .. } | EntityKind::Rocket { stack, .. } => {
                Some(stack)
            }
            _ => None,
        }
    }

    pub fn stack_mut(&mut self) -> Option<&mut ItemStack> {
        match &mut self.kind {
            EntityKind::Item { stack, .. } | EntityKind::Thrown { stack, .. } | EntityKind::Rocket { stack, .. } => {
                Some(stack)
            }
            _ => None,
        }
    }

    pub fn default_blast(&self) -> Option<f32> {
        match &self.kind {
            EntityKind::Tnt { .. } => Some(4.0),
            EntityKind::Crystal => Some(6.0),
            EntityKind::Thrown {
                kind: Thrown::Fireball | Thrown::WitherSkull,
                ..
            } => Some(1.0),
            EntityKind::Mob(mob) if mob.kind == MobKind::Creeper => Some(3.0 * (1 + mob.variant.min(1)) as f32),
            EntityKind::Mob(mob) if mob.kind == MobKind::Wither => Some(7.0),
            _ => None,
        }
    }

    pub fn is_vehicle(&self) -> bool {
        let steered = self.mob().is_some_and(|mob| matches!(mob.kind, MobKind::Pig | MobKind::Horse));

        steered || matches!(self.kind, EntityKind::Boat { .. } | EntityKind::Cart(_))
    }

    pub fn is_object(&self) -> bool {
        matches!(
            self.kind,
            EntityKind::Boat { .. }
                | EntityKind::Cart(_)
                | EntityKind::Frame { .. }
                | EntityKind::Painting { .. }
                | EntityKind::Stand(_)
                | EntityKind::Knot { .. }
                | EntityKind::Crystal
                | EntityKind::Thrown {
                    kind: Thrown::Fireball,
                    ..
                }
        )
    }

    pub fn is_hung(&self) -> bool {
        matches!(self.kind, EntityKind::Frame { .. } | EntityKind::Painting { .. } | EntityKind::Knot { .. })
    }

    pub fn is_projectile(&self) -> bool {
        matches!(self.kind, EntityKind::Arrow(_) | EntityKind::Thrown { .. } | EntityKind::Hook { .. })
    }
}
