use super::cats::Perch;
use super::enchanting;
use super::paths::Path;
use super::trading::Trades;
use crate::data::blocks::{self, BlockState};
use crate::data::items;
use crate::data::smelting;
use crate::game::people;
use crate::item::{ItemStack, Slot};
use crate::net::packets::{Field, Meta, Metadata};
use crate::random::Random;
use crate::version::{Gear, rules};
use crate::world::position::Vec3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MobKind {
    Creeper,
    Skeleton,
    Spider,
    Zombie,
    Slime,
    PigZombie,
    Enderman,
    CaveSpider,
    Blaze,
    MagmaCube,
    Witch,
    Pig,
    Sheep,
    Cow,
    Chicken,
    Wolf,
    Mooshroom,
    IronGolem,
    Rabbit,
    Villager,
    Giant,
    Ghast,
    Silverfish,
    Dragon,
    Wither,
    Bat,
    Endermite,
    Guardian,
    Squid,
    SnowMan,
    Ocelot,
    Horse,
}

pub struct MobInfo {
    pub kind: MobKind,
    pub id: u8,
    pub name: &'static str,
    pub health: f32,
    pub size: (f64, f64),
    pub speed: f64,
    pub damage: f32,
    pub hostile: bool,
}

const fn info(
    kind: MobKind,
    id: u8,
    name: &'static str,
    health: f32,
    size: (f64, f64),
    (speed, damage): (f64, f32),
    hostile: bool,
) -> MobInfo {
    MobInfo {
        kind,
        id,
        name,
        health,
        size,
        speed,
        damage,
        hostile,
    }
}

pub const MOBS: [MobInfo; 32] = [
    info(MobKind::Creeper, 50, "Creeper", 20.0, (0.6, 1.8), (0.25, 0.0), true),
    info(MobKind::Skeleton, 51, "Skeleton", 20.0, (0.6, 1.8), (0.25, 2.0), true),
    info(MobKind::Spider, 52, "Spider", 16.0, (1.4, 0.9), (0.3, 2.0), true),
    info(MobKind::Zombie, 54, "Zombie", 20.0, (0.6, 1.95), (0.23, 3.0), true),
    info(MobKind::Slime, 55, "Slime", 4.0, (1.02, 1.02), (0.3, 2.0), true),
    info(MobKind::PigZombie, 57, "PigZombie", 20.0, (0.6, 1.95), (0.23, 5.0), false),
    info(MobKind::Enderman, 58, "Enderman", 40.0, (0.6, 2.9), (0.3, 7.0), false),
    info(MobKind::CaveSpider, 59, "CaveSpider", 12.0, (0.7, 0.5), (0.3, 2.0), true),
    info(MobKind::Blaze, 61, "Blaze", 20.0, (0.6, 1.8), (0.23, 6.0), true),
    info(MobKind::MagmaCube, 62, "LavaSlime", 4.0, (1.02, 1.02), (0.3, 3.0), true),
    info(MobKind::Witch, 66, "Witch", 26.0, (0.6, 1.95), (0.25, 0.0), true),
    info(MobKind::Pig, 90, "Pig", 10.0, (0.9, 0.9), (0.25, 0.0), false),
    info(MobKind::Sheep, 91, "Sheep", 8.0, (0.9, 1.3), (0.23, 0.0), false),
    info(MobKind::Cow, 92, "Cow", 10.0, (0.9, 1.3), (0.2, 0.0), false),
    info(MobKind::Chicken, 93, "Chicken", 4.0, (0.4, 0.7), (0.25, 0.0), false),
    info(MobKind::Wolf, 95, "Wolf", 8.0, (0.6, 0.8), (0.3, 4.0), false),
    info(MobKind::Mooshroom, 96, "MushroomCow", 10.0, (0.9, 1.3), (0.2, 0.0), false),
    info(MobKind::IronGolem, 99, "VillagerGolem", 100.0, (1.4, 2.9), (0.25, 14.0), false),
    info(MobKind::Rabbit, 101, "Rabbit", 3.0, (0.6, 0.7), (0.3, 0.0), false),
    info(MobKind::Villager, 120, "Villager", 20.0, (0.6, 1.8), (0.25, 0.0), false),
    info(MobKind::Giant, 53, "Giant", 100.0, (3.6, 10.8), (0.5, 50.0), true),
    info(MobKind::Ghast, 56, "Ghast", 10.0, (4.0, 4.0), (0.1, 0.0), true),
    info(MobKind::Silverfish, 60, "Silverfish", 8.0, (0.4, 0.3), (0.25, 1.0), true),
    info(MobKind::Dragon, 63, "EnderDragon", 200.0, (10.0, 6.0), (0.7, 10.0), true),
    info(MobKind::Wither, 64, "WitherBoss", 300.0, (0.9, 3.5), (0.6, 8.0), true),
    info(MobKind::Bat, 65, "Bat", 6.0, (0.5, 0.9), (0.1, 0.0), false),
    info(MobKind::Endermite, 67, "Endermite", 8.0, (0.4, 0.3), (0.25, 2.0), true),
    info(MobKind::Guardian, 68, "Guardian", 30.0, (0.85, 0.85), (0.5, 6.0), true),
    info(MobKind::Squid, 94, "Squid", 10.0, (0.95, 0.95), (0.1, 0.0), false),
    info(MobKind::SnowMan, 97, "SnowMan", 4.0, (0.7, 1.9), (0.2, 0.0), false),
    info(MobKind::Ocelot, 98, "Ozelot", 10.0, (0.6, 0.7), (0.3, 3.0), false),
    info(MobKind::Horse, 100, "EntityHorse", 22.0, (1.4, 1.6), (0.225, 0.0), false),
];

#[derive(Clone, Copy)]
pub struct Aim {
    pub target: i32,
    pub spot: Vec3,
    pub left: i32,
}

pub struct Mob {
    pub kind: MobKind,
    pub growth: i32,
    pub color: u8,
    pub sheared: bool,
    pub target: Option<i32>,
    pub wander: Option<Vec3>,
    pub aim: Option<Aim>,
    pub cooldown: i32,
    pub watching: i32,
    pub fuse: i32,
    pub panic: i32,
    pub love: i32,
    pub breeding_pause: i32,
    pub lonely: i32,
    pub persistent: bool,
    pub size: i32,
    pub stuck: i32,
    pub egg_timer: i32,
    pub variant: i32,
    pub gear: [Slot; 5],
    pub owner: Option<u128>,
    pub sitting: bool,
    pub perch: Option<Perch>,
    pub perched: bool,
    pub perch_pause: i32,
    pub saddled: bool,
    pub timer: i32,
    pub begging: bool,
    pub phase: i32,
    pub leash: Option<i32>,
    pub horse: Option<Box<Horse>>,
    pub trades: Option<Box<Trades>>,
    pub carried: BlockState,
    pub path: Path,
    pub frozen: bool,
    pub feeder: Option<i32>,
    pub pace: Option<f64>,
    pub strength: Option<f64>,
    pub quiet: i32,
    pub grudge: i32,
    pub stared: i32,
    pub strayed: i32,
}

pub const WITHER_SKELETON: i32 = 1;
pub const ELDER: i32 = 1;
pub const ZOMBIE_VILLAGER: i32 = 1;
pub const KILLER_RABBIT: i32 = 99;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Moves {
    Walks,
    Flies,
    Swims,
}

pub struct Horse {
    pub breed: u8,
    pub temper: i32,
    pub tame: bool,
    pub chest: bool,
    pub rearing: i32,
    pub speed: f64,
    pub jump: f64,
    pub charge: f64,
    pub slots: Vec<Slot>,
}

impl Horse {
    pub fn new(random: &mut Random) -> Self {
        let mut part = |scale: f64| (random.double() + random.double() + random.double()) * scale;
        let (speed, jump) = (0.1125 + part(0.075), 0.4 + part(0.2));

        Horse {
            breed: [0, 1][(random.below(10) == 0) as usize],
            temper: 0,
            tame: false,
            chest: false,
            rearing: 0,
            speed,
            jump,
            charge: 0.0,
            slots: vec![None; 2],
        }
    }

    pub fn has_room(&self) -> bool {
        matches!(self.breed, 1 | 2)
    }

    pub fn add_chest(&mut self) {
        self.chest = true;
        self.slots.resize(17, None);
    }

    fn metadata(&self, variant: i32, owner: Option<u128>) -> Metadata {
        let flags = (self.tame as i32) << 1
            | (self.slots[0].is_some() as i32) << 2
            | (self.chest as i32) << 3
            | ((self.rearing > 0) as i32) << 6;
        let armor = match self.slots[1].as_ref().map(|stack| stack.id) {
            Some(items::IRON_HORSE_ARMOR) => 1,
            Some(items::GOLDEN_HORSE_ARMOR) => 2,
            Some(items::DIAMOND_HORSE_ARMOR) => 3,
            _ => 0,
        };

        vec![
            (Field::Horse(0), Meta::Int(flags)),
            (Field::Horse(3), Meta::Byte(self.breed as i8)),
            (Field::Horse(4), Meta::Int(variant)),
            (Field::Horse(5), Meta::Text(owner_text(owner))),
            (Field::Horse(6), Meta::Int(armor)),
        ]
    }
}

fn owner_text(owner: Option<u128>) -> String {
    owner.map_or(String::new(), people::label)
}

fn first_variant(kind: MobKind, random: &mut Random) -> i32 {
    match kind {
        MobKind::Rabbit => random.below(6),
        MobKind::Villager => random.below(5),
        MobKind::Horse => random.below(7) | random.below(5) << 8,
        MobKind::Zombie => (random.below(20) == 0) as i32,
        _ => 0,
    }
}

fn first_weapon(kind: MobKind, variant: i32) -> Slot {
    let id = match kind {
        MobKind::Skeleton if variant == WITHER_SKELETON => items::STONE_SWORD,
        MobKind::Skeleton => items::BOW,
        MobKind::PigZombie => items::GOLDEN_SWORD,
        _ => return None,
    };

    Some(ItemStack::new(id, 1, 0))
}

pub fn info_of(kind: MobKind) -> &'static MobInfo {
    MOBS.iter().find(|info| info.kind == kind).unwrap()
}

fn own_fact<T: Copy>(list: &[(MobKind, T)], kind: MobKind) -> Option<T> {
    list.iter().find(|(owner, _)| *owner == kind).map(|(_, fact)| *fact)
}

fn known_mobs() -> impl Iterator<Item = &'static MobInfo> {
    MOBS.iter().filter(|info| exists(info.kind))
}

pub fn exists(kind: MobKind) -> bool {
    !rules().missing_mobs.contains(&kind)
}

pub fn by_id(id: i64) -> Option<MobKind> {
    known_mobs().find(|info| info.id as i64 == id).map(|info| info.kind)
}

pub fn by_name(name: &str) -> Option<MobKind> {
    known_mobs().find(|info| info.name.eq_ignore_ascii_case(name)).map(|info| info.kind)
}

impl MobKind {
    pub fn is_animal(self) -> bool {
        let id = info_of(self).id;

        (90..=101).contains(&id) && !matches!(self, MobKind::IronGolem | MobKind::SnowMan | MobKind::Squid)
    }
}

impl Mob {
    pub fn new(kind: MobKind, random: &mut Random) -> Self {
        let colorful = !rules().dawn.sheep_come_in_gray;
        let color = match random.below(100) {
            _ if rules().crude.wool_is_white => 0,
            0..=4 => 15,
            5..=9 => 7,
            10..=14 => 8,
            15..=17 if colorful => 12,
            _ if colorful && random.below(500) == 0 => 6,
            _ => 0,
        };

        let variant = first_variant(kind, random);
        let mut gear: [Slot; 5] = Default::default();
        gear[0] = first_weapon(kind, variant);

        Mob {
            kind,
            growth: 0,
            color,
            sheared: false,
            target: None,
            wander: None,
            aim: None,
            cooldown: 0,
            watching: 0,
            fuse: -1,
            panic: 0,
            love: 0,
            breeding_pause: 0,
            lonely: 0,
            persistent: false,
            size: 1 << random.below(3),
            stuck: 0,
            egg_timer: 6000 + random.below(6000),
            variant,
            gear,
            owner: None,
            sitting: false,
            perch: None,
            perched: false,
            perch_pause: 0,
            saddled: false,
            timer: 0,
            begging: false,
            phase: 0,
            leash: None,
            horse: (kind == MobKind::Horse).then(|| Box::new(Horse::new(random))),
            trades: None,
            carried: BlockState::AIR,
            path: Path::default(),
            frozen: false,
            feeder: None,
            pace: None,
            strength: None,
            quiet: 0,
            grudge: 0,
            stared: 0,
            strayed: 0,
        }
    }

    pub fn with_variant(kind: MobKind, variant: i32, random: &mut Random) -> Self {
        let mut ret = Mob::new(kind, random);
        ret.variant = variant;
        ret.gear[0] = first_weapon(kind, variant);

        ret
    }

    pub fn moves(&self) -> Moves {
        match self.kind {
            MobKind::Ghast | MobKind::Bat | MobKind::Dragon | MobKind::Wither => Moves::Flies,
            MobKind::Squid | MobKind::Guardian => Moves::Swims,
            _ => Moves::Walks,
        }
    }

    pub fn is_boss(&self) -> bool {
        matches!(self.kind, MobKind::Dragon | MobKind::Wither)
    }

    pub fn is_wither_skeleton(&self) -> bool {
        self.kind == MobKind::Skeleton && self.variant == WITHER_SKELETON
    }

    pub fn is_fireproof(&self) -> bool {
        let burns_not = matches!(
            self.kind,
            MobKind::Blaze
                | MobKind::Ghast
                | MobKind::MagmaCube
                | MobKind::PigZombie
                | MobKind::Dragon
                | MobKind::Wither
        );

        burns_not || self.is_wither_skeleton()
    }

    pub fn needs_air(&self) -> bool {
        !self.is_undead() && !matches!(self.kind, MobKind::IronGolem | MobKind::Squid | MobKind::Guardian)
    }

    pub fn grows(&self) -> bool {
        !matches!(self.kind, MobKind::Zombie | MobKind::PigZombie)
    }

    pub fn armor_points(&self) -> i32 {
        if rules().wild.mobs_wear_nothing {
            return 0;
        }

        let base = match self.kind {
            MobKind::Zombie | MobKind::PigZombie => 2,
            MobKind::Wither => 4,
            MobKind::MagmaCube => self.size * 3,
            _ => 0,
        };
        let worn = self.gear[1..].iter().flatten().filter_map(|stack| items::armor(stack.id));
        let barding = self.horse.as_ref().and_then(|horse| horse.slots[1].as_ref()).map_or(0, |stack| match stack.id {
            items::IRON_HORSE_ARMOR => 5,
            items::GOLDEN_HORSE_ARMOR => 7,
            _ => 11,
        });

        (base + barding + worn.map(|armor| armor.points).sum::<i32>()).min(20)
    }

    pub fn is_monster(&self) -> bool {
        self.info().hostile || matches!(self.kind, MobKind::Enderman | MobKind::PigZombie)
    }

    pub fn may_mate(&self) -> bool {
        let ready = self.kind != MobKind::Wolf || self.owner.is_some() && !self.sitting;

        ready && self.love > 0 && !self.is_baby()
    }

    pub fn tame_food(&self) -> &'static [i16] {
        match self.kind {
            MobKind::Wolf => &[items::BONE],
            MobKind::Ocelot => &[items::FISH],
            _ => &[],
        }
    }

    pub fn info(&self) -> &'static MobInfo {
        info_of(self.kind)
    }

    pub fn is_slime(&self) -> bool {
        matches!(self.kind, MobKind::Slime | MobKind::MagmaCube)
    }

    pub fn is_baby(&self) -> bool {
        self.growth < 0
    }

    pub fn is_animal(&self) -> bool {
        self.kind.is_animal()
    }

    pub fn stroll_pace(&self) -> f64 {
        match self.kind {
            MobKind::Ocelot if rules().panic_speed.is_some() => 0.23 / self.info().speed,
            MobKind::Creeper | MobKind::Ocelot => 0.8,
            MobKind::Villager | MobKind::IronGolem => 0.6,
            _ => 1.0,
        }
    }

    pub fn panic_pace(&self) -> f64 {
        if let Some(speed) = rules().panic_speed {
            return speed / self.info().speed;
        }

        match self.kind {
            MobKind::Cow | MobKind::Mooshroom => 2.0,
            MobKind::Chicken => 1.4,
            _ => 1.25,
        }
    }

    pub fn bite_damage(&self) -> f32 {
        let own = own_fact(rules().wild.bites, self.kind).filter(|_| self.owner.is_none());

        own.unwrap_or(self.info().damage)
    }

    pub fn anger_speed(&self) -> f64 {
        match self.kind {
            MobKind::Enderman => rules().wild.enderman_rush[(self.stared > 0) as usize],
            MobKind::PigZombie => rules().wild.pigman_rush,
            _ => 0.0,
        }
    }

    pub fn is_undead(&self) -> bool {
        matches!(self.kind, MobKind::Zombie | MobKind::Skeleton | MobKind::PigZombie | MobKind::Giant | MobKind::Wither)
    }

    pub fn is_arthropod(&self) -> bool {
        matches!(self.kind, MobKind::Spider | MobKind::CaveSpider | MobKind::Silverfish | MobKind::Endermite)
    }

    pub fn size(&self) -> (f64, f64) {
        let wild = &rules().wild;
        if self.is_slime() {
            let size = wild.slime_width * self.size as f64;
            return (size, size);
        }

        if self.is_wither_skeleton() {
            return (0.72, wild.wither_skeleton_height);
        }

        if self.kind == MobKind::Guardian && self.variant == ELDER {
            return (1.9975, 1.9975);
        }

        let (width, height) = own_fact(wild.own_sizes, self.kind).unwrap_or(self.info().size);
        let stays_big = [wild.big_children, wild.big_babies][self.grows() as usize];
        match self.is_baby() && !stays_big {
            true => (width / 2.0, height / 2.0),
            false => (width, height),
        }
    }

    pub fn health_field(&self) -> Option<Field> {
        match self.kind {
            MobKind::Wolf => Some(Field::Third),
            MobKind::Dragon | MobKind::Wither => Some(Field::BossHealth),
            _ => None,
        }
    }

    pub fn max_health(&self) -> f32 {
        match self.kind {
            MobKind::Slime | MobKind::MagmaCube => (self.size * self.size) as f32,
            MobKind::Wolf if self.owner.is_some() => 20.0,
            MobKind::Guardian if self.variant == ELDER => 80.0,
            _ => own_fact(rules().wild.own_health, self.kind).unwrap_or(self.info().health),
        }
    }

    pub fn food(&self) -> &'static [i16] {
        match self.kind {
            _ if rules().wild.never_breeds && self.kind != MobKind::Wolf => &[],
            MobKind::Pig => rules().wild.pig_food,
            MobKind::Cow | MobKind::Sheep | MobKind::Mooshroom => &[items::WHEAT],
            MobKind::Chicken => rules().wild.chicken_food,
            MobKind::Rabbit => &[items::CARROT, items::GOLDEN_CARROT, blocks::YELLOW_FLOWER as i16],
            MobKind::Wolf => &[
                items::BEEF,
                items::COOKED_BEEF,
                items::PORKCHOP,
                items::COOKED_PORKCHOP,
                items::CHICKEN,
                items::COOKED_CHICKEN,
                items::MUTTON,
                items::COOKED_MUTTON,
                items::RABBIT,
                items::COOKED_RABBIT,
                items::ROTTEN_FLESH,
            ],
            MobKind::Ocelot if self.owner.is_some() => &[items::FISH],
            MobKind::Horse if self.horse.as_ref().is_some_and(|horse| horse.tame && horse.breed < 2) => {
                &[items::GOLDEN_CARROT, items::GOLDEN_APPLE]
            }
            _ => &[],
        }
    }

    pub fn metadata(&self) -> Metadata {
        let mut ret = Vec::new();
        let tamed = self.owner.is_some() as i8;
        let pet = (self.sitting || self.perched) as i8 | tamed << 2;
        match self.kind {
            MobKind::Zombie | MobKind::PigZombie => {
                ret.push((Field::Small, Meta::Byte(self.is_baby() as i8)));
                ret.push((Field::Infected, Meta::Byte((self.variant > 0) as i8)));
                ret.push((Field::Converting, Meta::Byte((self.timer > 0 && self.kind == MobKind::Zombie) as i8)));
            }
            _ if self.is_animal() || self.kind == MobKind::Villager => {
                ret.push((Field::Age, Meta::Byte(-(self.is_baby() as i8))));
            }
            _ => {}
        }

        match self.kind {
            MobKind::Sheep => ret.push((Field::Main, Meta::Byte((self.color | (self.sheared as u8) << 4) as i8))),
            MobKind::Creeper => {
                ret.push((Field::Fuse, Meta::Byte([-1, 1][(self.fuse >= 0) as usize])));
                ret.push((Field::Second, Meta::Byte(self.variant as i8)));
            }
            MobKind::Slime if rules().dawn.slimes_hide_their_size => {}
            MobKind::Slime | MobKind::MagmaCube => ret.push((Field::Main, Meta::Byte(self.size as i8))),
            MobKind::Skeleton => ret.push((Field::Bones, Meta::Byte(self.variant as i8))),
            MobKind::Rabbit => ret.push((Field::Third, Meta::Byte(self.variant as i8))),
            MobKind::Villager => ret.push((Field::Main, Meta::Int(self.variant))),
            MobKind::Pig => ret.push((Field::Main, Meta::Byte(self.saddled as i8))),
            MobKind::Bat | MobKind::Ghast | MobKind::Blaze => {
                ret.push((Field::Main, Meta::Byte((self.phase > 0) as i8)))
            }
            MobKind::Guardian => {
                ret.push((Field::Main, Meta::Int((self.variant << 2) | ((self.phase == 0) as i32 * 2))));
                ret.push((Field::Second, Meta::Int(self.target.filter(|_| self.phase > 0).unwrap_or(0))));
            }
            MobKind::Enderman => {
                let state = self.carried.id() as i32 | (self.carried.meta() as i32) << 12;
                ret.push((Field::Carried, Meta::Short(state as i16)));
                ret.push((Field::Screaming, Meta::Byte(self.target.is_some() as i8)));
            }
            MobKind::Wolf => {
                let angry = (self.target.is_some() && self.owner.is_none()) as i8;
                ret.push((Field::Main, Meta::Byte(pet | angry << 1)));
                ret.push((Field::Owner, Meta::Text(owner_text(self.owner))));
                ret.push((Field::Collar, Meta::Byte(self.color as i8)));
                ret.push((Field::Begging, Meta::Byte(self.begging as i8)));
            }
            MobKind::Ocelot => {
                ret.push((Field::Main, Meta::Byte(pet)));
                ret.push((Field::Owner, Meta::Text(owner_text(self.owner))));
                ret.push((Field::Third, Meta::Byte(self.variant as i8)));
            }
            MobKind::Wither => {
                ret.extend((0..3).map(|head| (Field::WitherHead(head), Meta::Int(self.target.unwrap_or(0)))));
                ret.push((Field::WitherTimer, Meta::Int(self.timer)));
            }
            MobKind::Horse => {
                let horse = self.horse.as_ref();
                ret.extend(horse.map_or(Vec::new(), |horse| horse.metadata(self.variant, self.owner)));
            }
            _ => {}
        }

        ret
    }

    pub fn drops(&self, looting: i32, burning: bool, random: &mut Random) -> Vec<ItemStack> {
        if self.is_baby() {
            return Vec::new();
        }

        let [least, most] = rules().wild.pork;
        let own = own_fact(rules().wild.own_drops, self.kind);
        let table: &[(i16, i32, i32)] = match self.kind {
            _ if own.is_some() => own.unwrap_or_default(),
            MobKind::Creeper => &[(items::GUNPOWDER, 0, 2)],
            MobKind::Skeleton if self.variant == WITHER_SKELETON => &[(items::COAL, -1, 1), (items::BONE, 0, 2)],
            MobKind::Skeleton => &[(items::ARROW, 0, 2), (items::BONE, 0, 2)],
            MobKind::Spider | MobKind::CaveSpider => &[(items::STRING, 0, 2), (items::SPIDER_EYE, -1, 1)],
            MobKind::Zombie => &[(items::ROTTEN_FLESH, 0, 2)],
            MobKind::Slime if self.size == 1 => &[(items::SLIME_BALL, 0, 2)],
            MobKind::MagmaCube if self.size > 1 && !rules().wild.magma_cubes_keep_cream => {
                &[(items::MAGMA_CREAM, -2, 1)]
            }
            MobKind::PigZombie => &[(items::ROTTEN_FLESH, 0, 1), (items::GOLD_NUGGET, 0, 1)],
            MobKind::Enderman => &[(items::ENDER_PEARL, 0, 1)],
            MobKind::Blaze => &[(items::BLAZE_ROD, 0, 1)],
            MobKind::Witch => &[
                (items::REDSTONE, 0, 2),
                (items::GLASS_BOTTLE, 0, 2),
                (items::STICK, 0, 2),
            ],
            MobKind::Pig => &[(items::PORKCHOP, least, most)],
            MobKind::Cow | MobKind::Mooshroom => &[(items::LEATHER, 0, 2), (items::BEEF, 1, 3)],
            MobKind::Chicken => &[(items::FEATHER, 0, 2), (items::CHICKEN, 1, 1)],
            MobKind::Sheep => &[(items::MUTTON, 1, 2)],
            MobKind::Rabbit => &[
                (items::RABBIT, 0, 1),
                (items::RABBIT_HIDE, 0, 1),
                (items::RABBIT_FOOT, -9, 1),
            ],
            MobKind::Ghast => &[(items::GHAST_TEAR, 0, 1), (items::GUNPOWDER, 0, 2)],
            MobKind::Squid => &[(items::DYE, 1, 3)],
            MobKind::SnowMan => &[(items::SNOWBALL, 0, 15)],
            MobKind::Horse if self.horse.as_ref().is_some_and(|horse| horse.breed == 3) => {
                &[(items::ROTTEN_FLESH, 0, 2)]
            }
            MobKind::Horse if self.horse.as_ref().is_some_and(|horse| horse.breed == 4) => &[(items::BONE, 0, 2)],
            MobKind::Horse => &[(items::LEATHER, 0, 2)],
            MobKind::Guardian => &[
                (items::PRISMARINE_SHARD, 0, 2),
                (items::PRISMARINE_CRYSTALS, -1, 1),
                (items::FISH, -1, 1),
            ],
            MobKind::Wither => &[(items::NETHER_STAR, 1, 1)],
            MobKind::IronGolem => &[(items::IRON_INGOT, 3, 5), (blocks::RED_FLOWER as i16, 0, 2)],
            _ => &[],
        };

        let mut ret: Vec<ItemStack> = table
            .iter()
            .filter_map(|(id, low, high)| {
                let count = random.between(*low, high + looting);
                let stack = (count > 0).then(|| ItemStack::new(*id, count as u8, 0))?;
                let raw = self.kind == MobKind::Pig && rules().wild.burning_pigs_stay_raw;
                let cooked = smelting::result(&stack).filter(|_| burning && !raw);
                Some(cooked.map_or(stack, |done| done.with_count(count as u8)))
            })
            .collect();
        if self.kind == MobKind::Sheep && !self.sheared && !rules().wild.hits_shear_sheep {
            ret.push(ItemStack::new(blocks::WOOL as i16, 1, self.color as i16));
        }

        ret.extend(self.rare_drops(looting, random));
        ret.retain(|stack| items::exists(stack.id));

        ret
    }

    fn treasure(&self, random: &mut Random) -> Option<ItemStack> {
        const GLOW_POWER: i32 = 5;

        if self.kind == MobKind::Skeleton && self.variant == WITHER_SKELETON {
            return Some(ItemStack::new(items::SKULL, 1, 1));
        }

        let rare = rules().wild.rare.iter().find(|rare| rare.mob == self.kind)?;
        if rare.may_glow && random.below(5) == 0 {
            let weapon = ItemStack::new(rare.items[0], 1, 0);
            let list = enchanting::choose(random, weapon.id, GLOW_POWER);
            return Some(enchanting::enchanted(&weapon, &list));
        }

        Some(ItemStack::new(rare.items[random.below(rare.items.len() as i32) as usize], 1, 0))
    }

    fn rare_drops(&self, looting: i32, random: &mut Random) -> Vec<ItemStack> {
        let lucky = random.float() < 0.025 + looting as f32 * 0.01;
        let mut ret = Vec::from_iter(self.treasure(random).filter(|_| lucky));
        let keeps = self.horse.iter().flat_map(|horse| &horse.slots).flatten().cloned();
        ret.extend(keeps);
        let saddle = self.saddled && rules().wild.saddles_drop;
        ret.extend(saddle.then(|| ItemStack::new(items::SADDLE, 1, 0)));
        if self.kind == MobKind::Guardian && self.variant == ELDER {
            ret.push(ItemStack::new(blocks::SPONGE as i16, 1, 1));
        }

        let held = match rules().wild.gear {
            Gear::Bare => &[],
            _ => &self.gear[..],
        };
        for stack in held.iter().flatten() {
            if random.float() >= 0.085 + looting as f32 * 0.01 {
                continue;
            }

            let mut worn = stack.clone();
            let life = items::durability(worn.id) as i32;
            worn.damage = (life > 0) as i16 * random.below(life.max(1)) as i16;
            ret.push(worn);
        }

        ret
    }

    pub fn experience(&self, random: &mut Random) -> i32 {
        if self.is_baby() && self.grows()
            || matches!(self.kind, MobKind::IronGolem | MobKind::Villager | MobKind::Bat | MobKind::SnowMan)
        {
            return 0;
        }

        if self.is_slime() {
            return self.size;
        }

        match self.kind {
            MobKind::Blaze | MobKind::Guardian => 10,
            MobKind::Wither => 50,
            MobKind::Dragon => 0,
            MobKind::Endermite => 3,
            MobKind::Squid => random.between(1, 3),
            _ if self.is_animal() => random.between(1, 3),
            _ => 5,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pink_sheep_are_rare() {
        let mut random = Random::new(7);
        let flock: Vec<u8> = (0..50_000).map(|_| Mob::new(MobKind::Sheep, &mut random).color).collect();
        let count = |color| flock.iter().filter(|own| **own == color).count();
        let (colorful, white) = (!rules().dawn.sheep_come_in_gray, rules().crude.wool_is_white);

        assert_eq!((2_300..2_700).contains(&count(15)), !white);
        assert_eq!((1_350..1_650).contains(&count(12)), colorful);
        assert_eq!((55..110).contains(&count(6)), colorful);
    }

    #[test]
    fn mobs_drop_only_known_items() {
        let mut random = Random::new(7);
        for info in MOBS {
            let mob = Mob::new(info.kind, &mut random);
            let drops: Vec<ItemStack> = (0..500).flat_map(|_| mob.drops(3, false, &mut random)).collect();
            let strange = drops.iter().find(|stack| !items::exists(stack.id));
            assert!(strange.is_none(), "{} drops {}", info.name, strange.unwrap().id);
        }
    }
}
