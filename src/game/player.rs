use std::collections::{BTreeMap, VecDeque};
use std::net::SocketAddr;
use std::time::Instant;

use bytes::Bytes;
use tokio::sync::mpsc;

use super::entity::{Body, Living, Tracker, shared_flags};
use super::inventory::Inventory;
use super::plugins::person::{Custom, WALK_SPEED};
use super::window::{Drag, Window};
use crate::data::effects;
use crate::data::items;
use crate::item::Slot;
use crate::net::connection::PacketSender;
use crate::net::packets::{Attribute, Field, Listed, Meta, Metadata};
use crate::net::{Joined, Profile};
use crate::version::{rules, wire};
use crate::world::position::{BlockPos, ChunkPos, Vec3};
use crate::world::{Dimension, QuickSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GameMode {
    Survival,
    Creative,
    Adventure,
    Spectator,
}

impl GameMode {
    pub fn parse(text: &str) -> Option<GameMode> {
        match text.to_ascii_lowercase().as_str() {
            "0" | "s" | "survival" => Some(GameMode::Survival),
            "1" | "c" | "creative" if rules().basics.creative => Some(GameMode::Creative),
            "2" | "a" | "adventure" if !rules().olden.no_adventures => Some(GameMode::Adventure),
            "3" | "sp" | "spectator" if rules().spectators => Some(GameMode::Spectator),
            _ => None,
        }
    }

    pub fn from_id(id: i64) -> GameMode {
        GameMode::parse(&id.to_string()).unwrap_or(GameMode::Survival)
    }

    pub fn id(self) -> u8 {
        self as u8
    }

    pub fn name(self) -> &'static str {
        ["Survival", "Creative", "Adventure", "Spectator"][self as usize]
    }

    pub fn is_vulnerable(self) -> bool {
        matches!(self, GameMode::Survival | GameMode::Adventure)
    }
}

pub struct Digging {
    pub pos: BlockPos,
    pub started: i64,
    pub stage: i8,
    pub released: bool,
}

#[derive(Default)]
pub struct Chipping {
    pub pos: BlockPos,
    pub done: f32,
    pub pause: i32,
}

pub struct Player {
    pub body: Body,
    pub living: Living,
    pub profile: Profile,
    pub address: SocketAddr,
    pub incoming: mpsc::Receiver<Vec<u8>>,
    pub outgoing: PacketSender,
    pub mode: GameMode,
    pub inventory: Inventory,
    pub ender_chest: Vec<Slot>,
    pub cursor: Slot,
    pub crafting: [Slot; 4],
    pub result: Slot,
    pub drag: Drag,
    pub refused: Option<i16>,
    pub window: Option<Window>,
    pub window_counter: u8,
    pub shown: Vec<Slot>,
    pub shown_cursor: Slot,
    pub food: i32,
    pub saturation: f32,
    pub exhaustion: f32,
    pub food_timer: i32,
    pub level: i32,
    pub progress: f32,
    pub total_experience: i32,
    pub sneaking: bool,
    pub sprinting: bool,
    pub flying: bool,
    pub using: Option<i32>,
    pub digging: Option<Digging>,
    pub chipping: Chipping,
    pub sleeping: Option<BlockPos>,
    pub sleep_ticks: i32,
    pub bed: Option<BlockPos>,
    pub home: Option<BlockPos>,
    pub hook: Option<i32>,
    pub chunks: QuickSet<ChunkPos>,
    pub queue: VecDeque<ChunkPos>,
    pub center: Option<ChunkPos>,
    pub view_distance: i32,
    pub skin: u8,
    pub teleporting: Option<Vec3>,
    pub floating: i32,
    pub keep_alive: Option<(i32, Instant)>,
    pub ping: i32,
    pub open_sign: Option<BlockPos>,
    pub shown_health: (f32, i32, f32),
    pub shown_experience: (f32, i32, i32),
    pub shown_speed: (bool, i32, i32),
    pub kicked: Option<String>,
    pub chat_heat: i32,
    pub enchant_seed: u64,
    pub invulnerable: i32,
    pub last_message: Option<String>,
    pub steer: (f32, f32),
    pub stats: BTreeMap<String, i32>,
    pub active: i64,
    pub maps: BTreeMap<i16, i64>,
    pub ride: Option<(Vec3, Vec3)>,
    pub custom: Custom,
}

pub const SIZE: (f64, f64) = (0.6, 1.8);
const SPRINT_MODIFIER: u128 = 0x662a6b8d_da3e_4c1c_8813_96ea6097278d;
const SPEED_MODIFIER: u128 = 0x91aeaa56_376b_4498_935b_2f7f68070635;
const SLOWNESS_MODIFIER: u128 = 0x7107de5e_7ce8_4030_940e_514c1f160890;

pub fn points_into_level(progress: f32, level: i32) -> i32 {
    (progress * (rules().level_cost)(level) as f32).round() as i32
}

impl Player {
    pub fn new(id: i32, joined: Joined, pos: Vec3, mode: GameMode, view_distance: i32) -> Self {
        let mut body = Body::new(id, Dimension::Overworld, pos, SIZE, Tracker::new(128.0, 2));
        body.uuid = joined.profile.uuid;

        Player {
            body,
            living: Living::new(20.0),
            profile: joined.profile,
            address: joined.address,
            incoming: joined.incoming,
            outgoing: joined.outgoing,
            mode,
            inventory: Inventory::default(),
            ender_chest: vec![None; 27],
            cursor: None,
            crafting: Default::default(),
            result: None,
            drag: Drag::default(),
            refused: None,
            window: None,
            window_counter: 0,
            shown: Vec::new(),
            shown_cursor: None,
            food: 20,
            saturation: 5.0,
            exhaustion: 0.0,
            food_timer: 0,
            level: 0,
            progress: 0.0,
            total_experience: 0,
            sneaking: false,
            sprinting: false,
            flying: false,
            using: None,
            digging: None,
            chipping: Chipping::default(),
            sleeping: None,
            sleep_ticks: 0,
            bed: None,
            home: None,
            hook: None,
            chunks: QuickSet::default(),
            queue: VecDeque::new(),
            center: None,
            view_distance,
            skin: 127,
            teleporting: None,
            floating: 0,
            keep_alive: None,
            ping: 0,
            open_sign: None,
            shown_health: (-1.0, -1, -1.0),
            shown_experience: (-1.0, -1, -1),
            shown_speed: (false, 0, 0),
            kicked: None,
            chat_heat: 0,
            enchant_seed: rand::random(),
            invulnerable: rules().primal.safe_ticks,
            last_message: None,
            steer: (0.0, 0.0),
            stats: BTreeMap::new(),
            active: 0,
            maps: BTreeMap::new(),
            ride: None,
            custom: Custom::default(),
        }
    }

    pub fn id(&self) -> i32 {
        self.body.id
    }

    pub fn name(&self) -> &str {
        &self.profile.name
    }

    pub fn send(&self, packet: Bytes) {
        self.outgoing.send(packet);
    }

    pub fn tell(&self, message: &str) {
        self.send(wire().chat(message));
    }

    pub fn is_alive(&self) -> bool {
        !self.living.is_dead()
    }

    pub fn is_creative(&self) -> bool {
        self.mode == GameMode::Creative
    }

    pub fn is_spectator(&self) -> bool {
        self.mode == GameMode::Spectator
    }

    pub fn can_fly(&self) -> bool {
        self.custom.may_fly.unwrap_or(!self.mode.is_vulnerable())
    }

    pub fn is_blocking(&self) -> bool {
        self.using.is_some() && items::is_sword(self.inventory.held_id())
    }

    pub fn eye_height(&self) -> f64 {
        match self.sneaking {
            true => 1.54,
            false => 1.62,
        }
    }

    pub fn eyes(&self) -> Vec3 {
        self.body.pos.raised(self.eye_height())
    }

    pub fn look(&self) -> Vec3 {
        Vec3::looking(self.body.yaw, self.body.pitch)
    }

    pub fn exhaust(&mut self, amount: f32) {
        if self.mode.is_vulnerable() {
            self.exhaustion = (self.exhaustion + amount).min(40.0);
        }
    }

    pub fn use_up_held(&mut self) {
        if !self.is_creative() {
            self.inventory.take_held(1);
        }
    }

    pub fn send_abilities(&self) {
        let flags = !self.mode.is_vulnerable() as u8
            | (self.flying as u8) << 1
            | (self.can_fly() as u8) << 2
            | (self.is_creative() as u8) << 3;

        self.send(wire().abilities(flags, self.custom.fly_speed, self.custom.walk_speed));
    }

    pub fn metadata(&self) -> Metadata {
        let flags = (self.sneaking as i8) << 1
            | (self.sprinting as i8) << 3
            | (self.using.is_some() as i8) << 4
            | (self.is_spectator() as i8) << 5;
        let mut ret = vec![shared_flags(&self.body, Some(&self.living), flags)];
        ret.push((Field::Air, Meta::Short(self.living.air as i16)));
        ret.extend(self.living.metadata());
        ret.push((Field::Skin, Meta::Byte(self.skin as i8)));
        ret.push((Field::Absorption, Meta::Float(self.living.absorption)));
        ret.push((Field::Score, Meta::Int(self.total_experience)));

        ret
    }

    pub fn equipment(&self) -> [Slot; 5] {
        let armor = self.inventory.armor();

        [
            self.inventory.held_item().clone(),
            armor[3].clone(),
            armor[2].clone(),
            armor[1].clone(),
            armor[0].clone(),
        ]
    }

    pub fn speed_packet(&self) -> Bytes {
        let mut modifiers = Vec::new();
        if self.sprinting {
            modifiers.push((SPRINT_MODIFIER, 0.300_000_011_920_929, 2));
        }

        let (speed, slowness) = (self.living.level(effects::SPEED), self.living.level(effects::SLOWNESS));
        if speed > 0 {
            modifiers.push((SPEED_MODIFIER, 0.200_000_002_980_232 * speed as f64, 2));
        }

        if slowness > 0 {
            modifiers.push((SLOWNESS_MODIFIER, -0.150_000_005_960_464 * slowness as f64, 2));
        }

        let speed = Attribute {
            name: "generic.movementSpeed",
            base: 0.100_000_001_490_116 * (self.custom.walk_speed / WALK_SPEED) as f64,
            modifiers,
        };
        let health = Attribute {
            name: "generic.maxHealth",
            base: self.custom.health_scale.unwrap_or(self.living.max_health) as f64,
            modifiers: Vec::new(),
        };

        wire().attributes(self.id(), &[speed, health])
    }

    pub fn listed(&self) -> Listed<'_> {
        Listed {
            profile: &self.profile,
            mode: self.mode.id(),
            ping: self.ping,
            name: self.custom.listed_as.as_deref(),
        }
    }

    pub fn listing(&self) -> Bytes {
        wire().list_add(&self.listed())
    }

    pub fn shown_health(&self) -> f32 {
        let health = self.living.health.max(0.0);

        self.custom.health_scale.map_or(health, |scale| health / self.living.max_health * scale)
    }

    pub fn add_experience(&mut self, amount: i32) -> bool {
        let before = self.level;
        self.total_experience += amount;
        self.progress += amount as f32 / (rules().level_cost)(self.level) as f32;
        while self.progress >= 1.0 {
            let left = (self.progress - 1.0) * (rules().level_cost)(self.level) as f32;
            self.level += 1;
            self.progress = left / (rules().level_cost)(self.level) as f32;
        }

        self.level / 5 > before / 5
    }

    pub fn add_levels(&mut self, levels: i32) {
        self.level = (self.level + levels).max(0);
        if self.level == 0 && levels < 0 {
            self.progress = 0.0;
            self.total_experience = 0;
        }
    }

    pub fn holds(&self, id: i16) -> bool {
        self.inventory.held_id() == id
    }
}
