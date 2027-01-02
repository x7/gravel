pub mod access;
pub mod anvil;
pub mod block_entity;
mod blocks;
mod bosses;
mod cart;
pub mod cats;
mod chat;
mod chunks;
pub mod combat;
mod commands;
mod containers;
mod creatures;
mod devices;
mod digging;
mod drops;
pub mod enchanting;
pub mod entity;
mod explosion;
pub mod fight;
mod fluids;
mod flyers;
mod growth;
pub mod hanging;
pub mod herds;
mod incoming;
mod inventory;
mod join;
mod leaves;
pub mod maps;
pub mod mob;
mod mobs;
mod movement;
mod noises;
mod objects;
mod paths;
pub mod people;
mod pets;
mod physics;
mod pistons;
mod placing;
pub mod player;
mod plugins;
mod portals;
mod profile;
mod projectiles;
mod rails;
mod redstone;
mod riding;
mod saving;
pub mod scores;
mod siege;
mod stand;
pub mod stats;
mod survival;
mod tracking;
pub mod trading;
mod tripwire;
mod trust;
mod using;
mod weather;
mod window;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::Bytes;
use crossbeam_channel::Receiver;

use crate::config::Config;
use crate::data::items;
use crate::fire;
use crate::item::{ItemStack, Slot};
use crate::log;
use crate::net::{Gate, Joined, Question, Skins};
use crate::random::Random;
use crate::text;
use crate::version::{rules, wire};
use crate::world::level::Level;
use crate::world::position::{BlockPos, Vec3};
use crate::world::{Dimension, World};
use access::Access;
use entity::{Body, Entity, EntityKind, Living};
use join::Check;
use maps::Maps;
use pistons::Moving;
use player::Player;
use plugins::Plugins;
use profile::Profile;
use scores::Scoreboard;
use siege::Siege;

const TICK: Duration = Duration::from_millis(50);

pub struct Setup {
    pub config: Config,
    pub gate: Arc<Gate>,
    pub joined: Receiver<Joined>,
    pub console: Receiver<String>,
    pub questions: Receiver<Question>,
    pub folder: PathBuf,
    pub level: Level,
    pub worlds: Vec<World>,
}

pub struct Game {
    pub config: Config,
    pub gate: Arc<Gate>,
    joined: Receiver<Joined>,
    console: Receiver<String>,
    questions: Receiver<Question>,
    checks: HashMap<i32, Check>,
    pub folder: PathBuf,
    pub level: Level,
    pub worlds: Vec<World>,
    pub players: BTreeMap<i32, Player>,
    pub entities: BTreeMap<i32, Entity>,
    pub access: Access,
    pub difficulty: u8,
    pub random: Random,
    next_entity: i32,
    tick: i64,
    stopping: bool,
    tick_times: [f32; 100],
    torches: Vec<(BlockPos, i64)>,
    block_updates: usize,
    searches: usize,
    struck_part: i32,
    affected: i32,
    results: Vec<(&'static str, i32)>,
    profile: Option<Profile>,
    siege: Option<Siege>,
    saves: bool,
    pub boards: BTreeMap<i32, Scoreboard>,
    maps: Maps,
    moving: Vec<Moving>,
    last_map: i16,
    boxes: BTreeMap<i32, Vec<Slot>>,
    last_box: i32,
    limits: [i32; 4],
    skins: Skins,
    plugins: Option<Plugins>,
}

impl Game {
    pub fn new(setup: Setup) -> Self {
        let [monsters, animals] = rules().wild.fauna.crowds;

        Game {
            difficulty: setup.config.difficulty_id(),
            access: Access::load(),
            config: setup.config,
            gate: setup.gate,
            joined: setup.joined,
            console: setup.console,
            questions: setup.questions,
            checks: HashMap::new(),
            folder: setup.folder,
            level: setup.level,
            worlds: setup.worlds,
            players: BTreeMap::new(),
            entities: BTreeMap::new(),
            random: Random::from_entropy(),
            next_entity: 1,
            tick: 0,
            stopping: false,
            tick_times: [0.0; 100],
            torches: Vec::new(),
            block_updates: 0,
            searches: 0,
            struck_part: 0,
            affected: 0,
            results: Vec::new(),
            profile: None,
            siege: None,
            saves: true,
            boards: BTreeMap::from([(scores::MAIN, Scoreboard::default())]),
            maps: Maps::new(),
            moving: Vec::new(),
            last_map: -1,
            boxes: BTreeMap::new(),
            last_box: 0,
            limits: [monsters, animals, 5, 12],
            skins: Skins::default(),
            plugins: None,
        }
    }

    pub fn prepare(&mut self) {
        self.load_scores();
        self.count_maps();
        self.prepare_spawn();
        self.start_plugins();
    }

    pub fn run(&mut self) {
        let mut next = Instant::now();
        while !self.stopping {
            let started = Instant::now();
            self.tick();
            self.tick_times[self.tick as usize % 100] = started.elapsed().as_secs_f32() * 1000.0;
            next += TICK;
            let now = Instant::now();
            if next > now {
                self.pause(next - now);
                continue;
            }

            if now - next > Duration::from_secs(2) {
                let behind = (now - next).as_millis();
                log::warn(&format!("Can't keep up! Running {behind} ms behind"));
                next = now;
            }
        }

        self.shut_down();
    }

    fn tick(&mut self) {
        self.tick += 1;
        self.block_updates = 0;
        self.searches = 0;
        self.run_phases();
    }

    fn run_console(&mut self) {
        while let Ok(line) = self.console.try_recv() {
            let line = line.trim().trim_start_matches('/').to_string();
            let line = match fire!(self, "console_command", line.as_str()) {
                Some(reply) if reply.is_refusal() => continue,
                Some(reply) => reply.as_str().map_or(line, str::to_string),
                None => line,
            };
            self.run_command(None, &line);
        }
    }

    pub fn world(&self, dimension: Dimension) -> &World {
        &self.worlds[dimension as usize]
    }

    pub fn world_mut(&mut self, dimension: Dimension) -> &mut World {
        &mut self.worlds[dimension as usize]
    }

    pub fn body(&self, id: i32) -> Option<&Body> {
        let player = self.players.get(&id).map(|player| &player.body);

        player.or_else(|| self.entities.get(&id).map(|entity| &entity.body))
    }

    pub fn body_mut(&mut self, id: i32) -> Option<&mut Body> {
        if let Some(player) = self.players.get_mut(&id) {
            return Some(&mut player.body);
        }

        self.entities.get_mut(&id).map(|entity| &mut entity.body)
    }

    pub fn living(&self, id: i32) -> Option<&Living> {
        if let Some(player) = self.players.get(&id) {
            return Some(&player.living);
        }

        self.entities.get(&id)?.living.as_ref()
    }

    pub fn living_mut(&mut self, id: i32) -> Option<&mut Living> {
        if let Some(player) = self.players.get_mut(&id) {
            return Some(&mut player.living);
        }

        self.entities.get_mut(&id)?.living.as_mut()
    }

    pub fn player_by_name(&self, name: &str) -> Option<i32> {
        let found = self.players.values().find(|player| player.name().eq_ignore_ascii_case(name));

        found.map(Player::id)
    }

    fn take_entity_id(&mut self) -> i32 {
        self.next_entity += 1;

        self.next_entity
    }

    pub fn spawn(&mut self, dimension: Dimension, pos: Vec3, motion: Vec3, kind: EntityKind) -> i32 {
        let id = self.take_entity_id();
        self.next_entity += matches!(&kind, EntityKind::Mob(mob) if mob.is_boss()) as i32 * 7;
        let mut body = Body::new(id, dimension, pos, kind.size(), kind.tracker());
        body.motion = motion;
        body.push_motion = true;
        let living = match &kind {
            EntityKind::Mob(mob) => Some(Living::new(mob.max_health())),
            _ => None,
        };
        self.entities.insert(
            id,
            Entity {
                body,
                living,
                owner: None,
                blast: None,
                kind,
            },
        );

        id
    }

    pub fn drop_item(&mut self, dimension: Dimension, spot: Vec3, motion: Vec3, stack: ItemStack) -> i32 {
        let id = self.spawn(
            dimension,
            spot,
            motion,
            EntityKind::Item {
                stack,
                pickup_delay: 10,
            },
        );
        self.keep_unless("item_spawn", id, "");

        id
    }

    pub fn scatter_item(&mut self, dimension: Dimension, pos: BlockPos, stack: ItemStack) {
        if !items::exists(stack.id) {
            return;
        }

        let mut spread = || self.random.double() * 0.5 + 0.25;
        let spot = pos.corner() + Vec3::new(spread(), spread(), spread());
        self.toss_item(dimension, spot, stack);
    }

    pub fn toss_item(&mut self, dimension: Dimension, spot: Vec3, stack: ItemStack) -> i32 {
        let mut push = || self.random.double() * 0.2 - 0.1;
        let motion = Vec3::new(push(), 0.2, push());

        self.drop_item(dimension, spot, motion, stack)
    }

    pub fn drop_orb(&mut self, dimension: Dimension, spot: Vec3, value: i32) {
        let mut push = |scale: f64| self.random.double() * scale;
        let motion = Vec3::new(push(0.4) - 0.2, push(0.4), push(0.4) - 0.2);
        self.spawn(dimension, spot, motion, EntityKind::Orb { value, pickup_delay: 0 });
    }

    pub fn drop_experience(&mut self, dimension: Dimension, spot: Vec3, mut amount: i32) {
        const SIZES: [i32; 11] = [2477, 1237, 617, 307, 149, 73, 37, 17, 7, 3, 1];

        if !rules().basics.experience {
            return;
        }

        while amount > 0 {
            let value = SIZES.into_iter().find(|size| *size <= amount).unwrap();
            amount -= value;
            self.drop_orb(dimension, spot, value);
        }
    }

    pub fn send_all(&self, packet: Bytes) {
        self.players.values().for_each(|player| player.send(packet.clone()));
    }

    pub fn send_near(&self, dimension: Dimension, spot: Vec3, range: f64, except: Option<i32>, packet: Bytes) {
        let close = self.players.values().filter(|player| {
            let same = player.body.dimension == dimension && Some(player.id()) != except;
            same && player.body.pos.distance_squared(spot) < range * range
        });

        close.for_each(|player| player.send(packet.clone()));
    }

    pub fn send_viewers(&self, id: i32, include_self: bool, packet: Bytes) {
        let Some(body) = self.body(id) else {
            return;
        };

        let viewers = body.tracker.viewers.iter().filter_map(|viewer| self.players.get(viewer));
        viewers.for_each(|viewer| viewer.send(packet.clone()));
        if let Some(player) = self.players.get(&id).filter(|_| include_self) {
            player.send(packet);
        }
    }

    pub fn sound(&self, dimension: Dimension, spot: Vec3, name: &str, volume: f32, pitch: f32) {
        self.sound_except(dimension, spot, name, volume, pitch, None);
    }

    pub fn sound_except(
        &self,
        dimension: Dimension,
        spot: Vec3,
        name: &str,
        volume: f32,
        pitch: f32,
        except: Option<i32>,
    ) {
        let range = 16.0 * volume.max(1.0) as f64;

        self.send_near(dimension, spot, range, except, wire().sound(name, spot, volume, pitch));
    }

    pub fn world_event(&self, dimension: Dimension, pos: BlockPos, event: i32, data: i32, except: Option<i32>) {
        self.send_near(dimension, pos.center(), 64.0, except, wire().world_event(event, pos, data));
    }

    pub fn broadcast(&self, message: &str) {
        log::info(message);
        self.send_all(wire().chat(message));
    }

    pub fn tps(&self) -> f32 {
        let average = self.average_tick();

        (1000.0 / average.max(50.0)).min(20.0)
    }

    pub fn average_tick(&self) -> f32 {
        self.tick_times.iter().sum::<f32>() / self.tick_times.len() as f32
    }

    pub fn stop(&mut self) {
        self.stopping = true;
    }

    fn update_status(&self) {
        let mut status = self.gate.status.lock().unwrap();
        status.motd = text::colorize(&self.config.motd);
        status.online = self.players.len();
        status.max_players = self.config.max_players;
        status.sample = self
            .players
            .values()
            .take(12)
            .map(|player| (player.name().to_string(), player.profile.uuid))
            .collect();
    }
}
