use std::time::{Duration, Instant};

use tokio::sync::oneshot;

use super::Game;
use super::access::{self, List};
use super::entity::EntityKind;
use super::player::{GameMode, Player, points_into_level};
use super::saving::{attribute, read_effects, write_effects};
use crate::fire;
use crate::game::people;
use crate::item::{slots_from_nbt, slots_to_nbt};
use crate::log;
use crate::nbt::{Compound, Tag};
use crate::net::packets::{JoinGame, Listed};
use crate::net::{self, Joined, PacketSender, Profile, Question, Status, format_uuid};
use crate::text;
use crate::version::{rules, wire};
use crate::world::Dimension;
use crate::world::level::{double_list, read_player, write_player};
use crate::world::position::{BlockPos, Vec3};

const KEEP_ALIVE_EVERY: i64 = 40;
const KEEP_ALIVE_LIMIT: Duration = Duration::from_secs(30);

pub struct Check(oneshot::Sender<Option<String>>);

impl Game {
    pub fn answer_questions(&mut self) {
        while let Ok(question) = self.questions.try_recv() {
            match question {
                Question::Login { profile, ip, reply } => self.check_login(&profile, ip, reply),
                Question::Ping { ip, reply } => {
                    let _ = reply.send(self.status_for(ip));
                }
            }
        }
    }

    fn check_login(&mut self, profile: &Profile, ip: String, reply: oneshot::Sender<Option<String>>) {
        if !self.wants("prelogin") {
            let _ = reply.send(None);
            return;
        }

        let token = self.take_entity_id();
        self.checks.insert(token, Check(reply));
        fire!(self, "prelogin", token, profile.name.as_str(), format_uuid(profile.uuid), ip);
    }

    pub fn finish_check(&mut self, token: i32, refusal: Option<String>) {
        if let Some(Check(reply)) = self.checks.remove(&token) {
            let _ = reply.send(refusal);
        }
    }

    fn status_for(&mut self, ip: String) -> Status {
        let mut status = self.gate.status.lock().unwrap().clone();
        let reply = fire!(self, "ping", ip, status.motd.as_str(), status.online as i32, status.max_players as i32);
        if let Some(reply) = reply.as_ref().and_then(Tag::as_compound) {
            status.motd = reply.string("motd").unwrap_or(&status.motd).to_string();
            status.max_players = reply.int_or("max", status.max_players as i64).max(0) as usize;
            status.favicon = reply.string("icon").map(str::to_string).or(status.favicon);
        }

        status
    }

    pub fn skin_of(&self, name: &str) -> Option<Profile> {
        let mut skins = self.skins.lock().unwrap();
        let name = name.to_lowercase();
        if let Some(known) = skins.get(&name) {
            return known.clone();
        }

        skins.insert(name.clone(), None);
        if self.config.online_mode || self.config.bungeecord {
            let skins = self.skins.clone();
            std::thread::spawn(move || {
                let found = net::skin_of(&name);
                skins.lock().unwrap().insert(name, found);
            });
        }

        None
    }

    pub fn accept_players(&mut self) {
        self.answer_questions();
        while let Ok(joined) = self.joined.try_recv() {
            self.join(joined);
        }
    }

    fn refusal(&self, joined: &Joined) -> Option<(String, i32)> {
        const FULL: i32 = 1;
        const BANNED: i32 = 2;
        const NOT_LISTED: i32 = 3;

        let Profile { uuid, .. } = joined.profile;
        let ip = joined.address.ip().to_string();
        if let Some(ban) = self.access.ban(uuid, &ip) {
            return Some((format!("§cYou are banned from this server.\n§7{}", ban.reason), BANNED));
        }

        let operator = self.access.contains(List::Operators, uuid);
        let listed = operator || self.access.contains(List::Whitelist, uuid);
        if self.config.whitelist && !listed {
            return Some(("You are not whitelisted on this server!".into(), NOT_LISTED));
        }

        if self.players.len() >= self.config.max_players && !operator {
            return Some(("The server is full!".into(), FULL));
        }

        None
    }

    fn hail(&self, id: i32, line: &str) {
        if self.has_plugins() {
            return self.broadcast(line);
        }

        log::info(line);
        let others = self.players.values().filter(|player| player.id() != id);
        others.for_each(|player| player.tell(line));
    }

    fn join(&mut self, joined: Joined) {
        let refusal = self.refusal(&joined);
        if let Some((reason, _)) = refusal.as_ref().filter(|_| !self.has_plugins()) {
            return turn_away(&joined.profile.name, &joined.outgoing, reason);
        }

        let twin = self.players.values().find(|player| player.profile.uuid == joined.profile.uuid);
        if let Some(id) = twin.map(Player::id) {
            self.kick(id, "You logged in from another location");
            self.remove_player(id);
        }

        let host = joined.host.clone();
        let id = self.take_entity_id();
        let mode = GameMode::parse(&self.config.gamemode).unwrap_or(GameMode::Survival);
        let spawn = self.landing_spot();
        let mut player = Player::new(id, joined, spawn, mode, self.config.view_distance);
        people::remember(player.profile.uuid, &player.profile.name);
        if let Some(saved) = read_player(&self.folder, player.profile.uuid) {
            load(&mut player, &saved);
        }

        player.custom.first = [access::now(), player.custom.first][(player.custom.first > 0) as usize];
        player.stats = self.load_stats(&player);
        self.players.insert(id, player);
        if let Some(reason) = self.ask_login(id, &host, refusal) {
            let player = self.players.remove(&id).unwrap();
            return turn_away(player.name(), &player.outgoing, &reason);
        }

        let player = &self.players[&id];
        log::info(&format!("{} joined from {} with entity id {id}", player.name(), player.address));
        self.choose_spot(id);
        self.greet(id);
        self.send_all(self.players[&id].listing());
        for other in self.players.values() {
            self.players[&id].send(other.listing());
        }

        self.send_scores(id);
        self.settle(id);
        let line = self.travel_line(id, "joined");
        if let Some(line) = self.line_for("join", id, line) {
            self.hail(id, &line);
        }

        self.update_status();
    }

    fn choose_spot(&mut self, id: i32) {
        let place = self.players[&id].body.place();
        let chosen = fire!(self, "spawn_spot", id, place).and_then(|reply| reply.as_place()).unwrap_or(place);
        let body = &mut self.players.get_mut(&id).unwrap().body;
        body.dimension = chosen.dimension;
        (body.pos, body.yaw, body.pitch) = (chosen.pos, chosen.yaw, chosen.pitch);
    }

    fn greet(&self, id: i32) {
        let player = &self.players[&id];
        player.send(wire().join_game(&JoinGame {
            entity: player.id(),
            mode: player.mode.id() | (self.config.hardcore as u8) << 3,
            dimension: player.body.dimension.id(),
            difficulty: self.difficulty,
            max_players: self.config.max_players.min(100) as u8,
            level_type: self.level_type(),
            seed: self.level.seed,
            reduced_debug: self.level.rule("reducedDebugInfo"),
        }));
        player.send(wire().brand("Gravel"));
        player.send(wire().difficulty(self.difficulty));
        player.send_abilities();
        player.send(wire().held_slot(player.inventory.held));
    }

    pub fn level_type(&self) -> &'static str {
        match self.config.world.generator.as_str() {
            "normal" => "default",
            _ => "flat",
        }
    }

    pub fn settle(&mut self, id: i32) {
        let spawn = self.level.spawn.unwrap_or_default();
        let player = &self.players[&id];
        player.send(wire().border(&self.level.border));
        player.send(wire().spawn_point(player.custom.compass.unwrap_or(spawn)));
        self.send_time_to(player);
        self.send_weather_to(player);
        let player = self.players.get_mut(&id).unwrap();
        player.shown.clear();
        player.shown_health = (-1.0, -1, -1.0);
        player.shown_experience = (-1.0, -1, -1);
        player.chunks.clear();
        player.queue.clear();
        player.center = None;
        player.send(player.speed_packet());
        for effect in &player.living.effects {
            player.send(wire().effect(id, effect));
        }

        let (pos, yaw, pitch) = (player.body.pos, player.body.yaw, player.body.pitch);
        self.teleport(id, pos, yaw, pitch);
    }

    pub fn spawn_spot(&mut self) -> Vec3 {
        let spawn = self.level.spawn.unwrap_or(BlockPos::new(0, 64, 0));
        self.load_now(Dimension::Overworld, spawn.chunk(), 1);

        self.free_above(spawn)
    }

    fn free_above(&self, spot: BlockPos) -> Vec3 {
        let world = self.world(Dimension::Overworld);
        let blocked = |pos: BlockPos| world.block(pos).blocks_movement() || world.block(pos.up()).blocks_movement();
        let free = (spot.y..256).map(|y| BlockPos::new(spot.x, y, spot.z)).find(|pos| !blocked(*pos));

        free.unwrap_or(spot).middle()
    }

    pub fn landing_spot(&mut self) -> Vec3 {
        let spot = self.spawn_spot();
        if GameMode::parse(&self.config.gamemode) == Some(GameMode::Adventure) {
            return spot;
        }

        let room = self.level.border.room(spot).floor().max(1.0) as i32;
        let reach = (rules().handling.spawn_reach)(self.config.spawn_protection).min(room);
        let mut stray = || self.random.below(reach * 2) - reach;
        let column = BlockPos::containing(spot).offset(stray(), 0, stray());
        self.load_now(Dimension::Overworld, column.chunk(), 1);
        let world = self.world(Dimension::Overworld);
        let holds = |pos: &BlockPos| {
            let state = world.block(*pos);
            let leafy = state.is_leaves() && !rules().basics.people_land_on_leaves;

            state.blocks_movement() && !leafy || state.is_liquid() && rules().bare.people_land_on_water
        };
        let ground = (0..256).rev().map(|y| BlockPos::new(column.x, y, column.z)).find(holds);

        ground.map_or(spot, |pos| self.free_above(pos.up()))
    }

    fn travel_line(&self, id: i32, verb: &str) -> String {
        let end = ["", "."][rules().handling.joins_end_with_dot as usize];

        format!("§e{} {verb} the game{end}", self.styled_name(id))
    }

    pub fn kick(&mut self, id: i32, reason: &str) {
        if self.players.get(&id).is_none_or(|player| player.kicked.is_some()) {
            return;
        }

        let reply = match self.wants("kick") {
            true => fire!(self, "kick", id, reason, self.travel_line(id, "left")),
            false => None,
        };
        if reply.as_ref().is_some_and(Tag::is_refusal) {
            return;
        }

        let changed = reply.as_ref().and_then(Tag::as_compound).and_then(|reply| reply.string("reason"));
        let reason = changed.unwrap_or(reason);
        let player = self.players.get_mut(&id).unwrap();
        player.send(wire().disconnect(reason));
        player.kicked = Some(text::strip(reason));
    }

    pub fn remove_player(&mut self, id: i32) {
        let line = match self.players.contains_key(&id) {
            true => self.travel_line(id, "left"),
            false => return,
        };
        let line = self.line_for("quit", id, line);
        self.release_riders(id);
        self.close_window(id, false);
        self.stop_riding_hook(id);
        self.count_stat(id, "stat.leaveGame", 1);
        let Some(mut player) = self.players.remove(&id) else {
            return;
        };

        player.body.removed = true;
        for viewer in &player.body.tracker.viewers {
            if let Some(viewer) = self.players.get(viewer) {
                viewer.send(wire().destroy(&[id]));
            }
        }

        self.players.values_mut().for_each(|other| {
            other.body.tracker.viewers.remove(&id);
        });
        self.entities.values_mut().for_each(|entity| {
            entity.body.tracker.viewers.remove(&id);
        });
        self.save_player(&player);
        self.send_all(wire().list_remove(&player.listed()));
        if let Some(reason) = &player.kicked {
            log::info(&format!("{} was kicked: {reason}", player.name()));
        }

        line.into_iter().for_each(|line| self.broadcast(&line));
        self.update_status();
    }

    fn stop_riding_hook(&mut self, id: i32) {
        let hook = self.players.get(&id).and_then(|player| player.hook);
        if let Some(hook) = hook.and_then(|hook| self.entities.get_mut(&hook)) {
            hook.body.removed = matches!(hook.kind, EntityKind::Hook { .. });
        }
    }

    pub fn save_player(&self, player: &Player) {
        if let Err(error) = write_player(&self.folder, player.profile.uuid, &save(player)) {
            log::error(&format!("Could not save {}: {error}", player.name()));
        }

        self.save_stats(player);
    }

    pub fn keep_connections(&mut self) {
        let (tick, now) = (self.tick, Instant::now());
        let mut gone = Vec::new();
        for player in self.players.values_mut() {
            if player.outgoing.is_overflowing() {
                player.kicked = Some("connection is too slow".into());
            }

            let silent = player.keep_alive.is_some_and(|(_, sent)| now - sent > KEEP_ALIVE_LIMIT);
            if silent {
                player.kicked = Some("timed out".into());
            }

            let idle = self.config.idle_minutes * 1200;
            if idle > 0 && tick - player.active > idle as i64 {
                player.kicked = Some("was idle for too long".into());
            }

            if player.kicked.is_some() || player.outgoing.is_closed() {
                gone.push(player.id());
                continue;
            }

            if player.keep_alive.is_none() && (tick + player.id() as i64) % KEEP_ALIVE_EVERY == 0 {
                player.keep_alive = Some((tick as i32, now));
                player.send(wire().keep_alive(tick as i32));
            }
        }

        gone.into_iter().for_each(|id| self.remove_player(id));
        if tick % 100 == 0 && !self.players.is_empty() {
            let listed: Vec<Listed> = self.players.values().map(Player::listed).collect();
            wire().list_pings(&listed).into_iter().for_each(|packet| self.send_all(packet));
        }
    }
}

fn turn_away(name: &str, outgoing: &PacketSender, reason: &str) {
    outgoing.send(wire().disconnect(reason));
    log::info(&format!("{name} was turned away: {}", text::strip(reason)));
}

fn load(player: &mut Player, saved: &Compound) {
    let number = |name: &str, fallback: f64| saved.number(name).unwrap_or(fallback);
    let dimension = Dimension::from_id(number("Dimension", 0.0) as i32);
    let stranded = rules().early.one_world && dimension != Dimension::Overworld;
    player.body.dimension = [dimension, Dimension::Overworld][stranded as usize];
    if let Some([x, y, z]) = saved.doubles("Pos").filter(|_| !stranded) {
        player.body.pos = Vec3::new(x, y, z);
    }

    if let Some([yaw, pitch]) = saved.doubles("Rotation") {
        player.body.yaw = yaw as f32;
        player.body.pitch = pitch as f32;
    }

    player.body.fire = number("Fire", 0.0).max(0.0) as i32;
    player.body.fall_distance = number("FallDistance", 0.0) as f32;
    player.living.max_health = attribute(saved, "generic.maxHealth").unwrap_or(20.0) as f32;
    player.living.health = number("HealF", number("Health", 20.0)) as f32;
    player.living.absorption = number("AbsorptionAmount", 0.0) as f32;
    player.living.air = number("Air", 300.0) as i32;
    player.mode = GameMode::from_id(number("playerGameType", 0.0) as i64);
    player.food = number("foodLevel", 20.0) as i32;
    player.saturation = number("foodSaturationLevel", 5.0) as f32;
    player.exhaustion = number("foodExhaustionLevel", 0.0) as f32;
    player.level = number("XpLevel", 0.0) as i32;
    let points = number("Xp", 0.0) / (rules().level_cost)(player.level) as f64;
    player.progress = number("XpP", points) as f32;
    player.total_experience = number("XpTotal", 0.0) as i32;
    let held = number("SelectedItemSlot", 0.0) as usize;
    player.inventory.held = [0, held.min(8)][rules().handling.remembers_held_slot as usize];
    player.inventory.read_nbt(saved.list("Inventory"));
    for (index, stack) in slots_from_nbt(saved.list("EnderItems")) {
        if let Some(slot) = player.ender_chest.get_mut(index as usize) {
            *slot = Some(stack);
        }
    }

    if saved.int("SpawnX").is_some() && !rules().dawn.beds_forget {
        let axis = |name| saved.int_or(name, 0) as i32;
        let pos = Some(BlockPos::new(axis("SpawnX"), axis("SpawnY"), axis("SpawnZ")));
        match saved.int_or("SpawnForced", 0) {
            0 => player.bed = pos,
            _ => player.home = pos,
        }
    }

    player.living.effects = read_effects(saved);
    let played = saved.compound("bukkit");
    let moment = |name: &str| played.map_or(0, |played| played.int_or(name, 0));
    player.custom.known = true;
    player.custom.first = moment("firstPlayed");
    player.custom.last = moment("lastPlayed");
}

pub fn save(player: &Player) -> Compound {
    let ender = player.ender_chest.iter().enumerate().map(|(idx, slot)| (idx as i8, slot));
    let (pos, uuid) = (player.body.pos, player.profile.uuid);
    let health = Compound::new().with("Name", "generic.maxHealth").with("Base", player.living.max_health as f64);
    let played = Compound::new().with("firstPlayed", player.custom.first).with("lastPlayed", access::now());
    let mut ret = Compound::new()
        .with("Pos", double_list(&[pos.x, pos.y, pos.z]))
        .with("Rotation", vec![Tag::Float(player.body.yaw), Tag::Float(player.body.pitch)])
        .with("Motion", double_list(&[0.0; 3]))
        .with("Dimension", player.body.dimension.id())
        .with("Fire", player.body.fire as i16)
        .with("FallDistance", player.body.fall_distance)
        .with("Air", player.living.air as i16)
        .with("HealF", player.living.health)
        .with("Health", player.living.health.ceil() as i16)
        .with("AbsorptionAmount", player.living.absorption)
        .with("playerGameType", player.mode.id() as i32)
        .with("foodLevel", player.food)
        .with("foodSaturationLevel", player.saturation)
        .with("foodExhaustionLevel", player.exhaustion)
        .with("XpLevel", player.level)
        .with("XpP", player.progress)
        .with("Xp", points_into_level(player.progress, player.level))
        .with("XpTotal", player.total_experience)
        .with("SelectedItemSlot", player.inventory.held as i32)
        .with("Inventory", player.inventory.to_nbt())
        .with("EnderItems", slots_to_nbt(ender))
        .with("ActiveEffects", write_effects(&player.living.effects))
        .with("Attributes", vec![Tag::Compound(health)])
        .with("bukkit", played)
        .with("UUIDMost", (uuid >> 64) as i64)
        .with("UUIDLeast", uuid as i64);
    if let Some(spot) = player.bed.or(player.home) {
        ret = ret.with("SpawnX", spot.x).with("SpawnY", spot.y).with("SpawnZ", spot.z);
        ret.set("SpawnForced", player.bed.is_none());
    }

    ret
}
