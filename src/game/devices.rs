use super::Game;
use super::block_entity::BlockEntity;
use super::commands::Source;
use super::entity::EntityKind;
use super::mob::{self, Mob, MobKind};
use super::window::WindowKind;
use crate::data::blocks::{self, BlockState};
use crate::data::effects::{self, Effect};
use crate::nbt::Compound;
use crate::net::codec::PacketReader;
use crate::version::{rules, wire};
use crate::world::Dimension;
use crate::world::aabb::Aabb;
use crate::world::position::{BlockPos, Vec3};

const BEACON_EFFECTS: [&[u8]; 3] = [
    &[effects::SPEED, effects::HASTE],
    &[effects::RESISTANCE, effects::JUMP_BOOST],
    &[effects::STRENGTH],
];

fn is_mineral(state: BlockState) -> bool {
    matches!(state.id(), blocks::IRON_BLOCK | blocks::GOLD_BLOCK | blocks::DIAMOND_BLOCK | blocks::EMERALD_BLOCK)
}

impl Game {
    fn device_data(&mut self, dimension: Dimension, pos: BlockPos) -> Option<&mut Compound> {
        match self.world_mut(dimension).block_entity_mut(pos)? {
            BlockEntity::Other { data, .. } => Some(data),
            _ => None,
        }
    }

    pub fn show_device(&mut self, dimension: Dimension, pos: BlockPos) {
        let packet = self.world(dimension).block_entity(pos).and_then(|entity| entity.packet(pos));
        packet.into_iter().for_each(|packet| self.send_later(dimension, pos, packet));
    }

    pub fn tick_device(&mut self, dimension: Dimension, pos: BlockPos) {
        match self.world(dimension).block(pos).id() {
            blocks::MOB_SPAWNER => self.tick_spawner_block(dimension, pos),
            blocks::BEACON if self.tick % 80 == 0 => self.tick_beacon(dimension, pos),
            blocks::DAYLIGHT_DETECTOR | blocks::DAYLIGHT_DETECTOR_INVERTED if self.tick % 20 == 0 => {
                self.measure_daylight(dimension, pos);
            }
            _ => {}
        }
    }

    fn tick_spawner_block(&mut self, dimension: Dimension, pos: BlockPos) {
        let Some(mut data) = self.device_data(dimension, pos).map(std::mem::take) else {
            return;
        };

        let spawned = self.run_spawner(dimension, pos.center(), &mut data);
        if let Some(slot) = self.device_data(dimension, pos) {
            *slot = data;
        }

        if spawned {
            let reset = wire().block_action(pos, 1, 0, blocks::MOB_SPAWNER);
            self.send_near(dimension, pos.center(), 64.0, None, reset);
        }
    }

    pub fn tick_cart_spawner(&mut self, id: i32) {
        let entity = self.entities.get_mut(&id).unwrap();
        let (dimension, spot) = (entity.body.dimension, entity.body.pos);
        let EntityKind::Cart(cart) = &mut entity.kind else {
            return;
        };

        let mut data = std::mem::take(&mut cart.data);
        self.run_spawner(dimension, spot, &mut data);
        if let EntityKind::Cart(cart) = &mut self.entities.get_mut(&id).unwrap().kind {
            cart.data = data;
        }
    }

    fn run_spawner(&mut self, dimension: Dimension, spot: Vec3, data: &mut Compound) -> bool {
        let number = |name: &str, fallback: i64| data.int_or(name, fallback) as i32;
        let reach = number("RequiredPlayerRange", 16) as f64;
        let awake = self.players.values().any(|player| {
            let near = player.body.dimension == dimension && player.body.pos.distance_squared(spot) < reach * reach;
            near && player.is_alive() && !player.is_spectator()
        });
        let delay = number("Delay", 20);
        if !awake {
            return false;
        }

        if delay > 0 {
            data.set("Delay", delay as i16 - 1);
            return false;
        }

        let (count, limit, range) =
            (number("SpawnCount", 4), number("MaxNearbyEntities", 6), number("SpawnRange", 4) as f64);
        let (low, high) = (number("MinSpawnDelay", 200), number("MaxSpawnDelay", 800));
        let kind = mob::by_name(data.string("EntityId").unwrap_or("Pig"));
        let extra = data.compound("SpawnData").cloned();
        let Some(kind) = kind else {
            return false;
        };

        let mut done = false;
        for _ in 0..count.min(64) {
            let area = Aabb::standing(spot, 1.0, 1.0).grown(range * 2.0, 4.0, range * 2.0);
            let crowd = self.entities.values().filter(|entity| {
                let same = entity.mob().is_some_and(|mob| mob.kind == kind);
                same && entity.body.dimension == dimension && entity.body.aabb().intersects(&area)
            });
            if crowd.count() as i32 >= limit {
                done = true;
                break;
            }

            done |= self.spawn_from_cage(dimension, spot, range, kind, extra.as_ref());
        }

        if !done {
            return false;
        }

        data.set("Delay", self.random.between(low.max(1), high.max(low).max(1)) as i16);
        self.world_event(dimension, BlockPos::containing(spot), 2004, 0, None);

        true
    }

    fn spawn_from_cage(
        &mut self,
        dimension: Dimension,
        spot: Vec3,
        range: f64,
        kind: MobKind,
        extra: Option<&Compound>,
    ) -> bool {
        let mut shift = || (self.random.double() - self.random.double()) * range;
        let (x, z) = (shift(), shift());
        let goal = Vec3::new(spot.x + x, spot.y.floor() + self.random.between(-1, 1) as f64, spot.z + z);
        let mob = self.wild_mob(dimension, goal, kind);
        let (width, height) = mob.size();
        let world = self.world(dimension);
        let pos = BlockPos::containing(goal);
        let dark =
            world.light_at(pos, self.sky_darkness()) < 8 || kind == MobKind::Blaze && dimension != Dimension::Overworld;
        let soil = world.block(pos.down()).id() == blocks::GRASS;
        let fits = match mob.info().hostile {
            true => dark && self.difficulty > 0,
            false => soil || !mob.is_animal(),
        };
        if !fits || !world.is_free(&Aabb::standing(goal, width, height)) {
            return false;
        }

        let id = self.spawn(dimension, goal, Vec3::ZERO, EntityKind::Mob(Box::new(mob)));
        let yaw = self.random.float() * 360.0;
        let body = &mut self.entities.get_mut(&id).unwrap().body;
        body.yaw = yaw;
        body.head = yaw;
        if let Some(extra) = extra {
            self.merge_entity(id, extra);
        }

        if !self.announce(id, "SPAWNER") {
            return true;
        }

        self.send_viewers(id, false, wire().status(id, 20));
        if extra.is_none() {
            self.add_jockey(id);
        }

        true
    }

    pub fn fill_spawner(&mut self, dimension: Dimension, pos: BlockPos, kind: MobKind) {
        if let Some(data) = self.device_data(dimension, pos) {
            data.set("EntityId", mob::info_of(kind).name);
            data.remove("SpawnData");
        }

        self.show_device(dimension, pos);
    }

    pub fn hatch(&mut self, dimension: Dimension, spot: Vec3, kind: MobKind, name: Option<String>, reason: &str) {
        let id = match rules().olden.eggs_hatch_plain {
            true => {
                let mut mob = Mob::with_variant(kind, 0, &mut self.random);
                mob.color = 0;
                self.spawn(dimension, spot, Vec3::ZERO, EntityKind::Mob(Box::new(mob)))
            }
            false => self.spawn_wild(dimension, spot, kind),
        };
        self.mob_of(id).persistent = name.is_some() && rules().handling.names_are_shown;
        self.entities.get_mut(&id).unwrap().body.name = name.filter(|_| rules().handling.names_are_shown);
        self.announce(id, reason);
        self.voice(id, "say");
    }

    fn beacon_levels(&self, dimension: Dimension, pos: BlockPos) -> i32 {
        let world = self.world(dimension);
        let open = (pos.y + 1..256).all(|y| {
            let state = world.block(BlockPos::new(pos.x, y, pos.z));
            !state.is_cube() || state.id() == blocks::BEDROCK
        });
        let full = |level: &i32| {
            let width = level * 2 + 1;
            (0..width * width)
                .all(|idx| is_mineral(world.block(pos.offset(idx % width - level, -level, idx / width - level))))
        };

        match open {
            true => (1..=4).take_while(full).count() as i32,
            false => 0,
        }
    }

    fn tick_beacon(&mut self, dimension: Dimension, pos: BlockPos) {
        let levels = self.beacon_levels(dimension, pos);
        let Some(data) = self.device_data(dimension, pos) else {
            return;
        };

        let changed = data.int_or("Levels", -1) as i32 != levels;
        data.set("Levels", levels);
        let (primary, secondary) = (data.int_or("Primary", 0) as u8, data.int_or("Secondary", 0) as u8);
        if changed {
            self.show_device(dimension, pos);
        }

        if levels == 4 && primary != 0 {
            self.award_near(dimension, pos.center(), 20.0, "fullBeacon");
        }

        if levels == 0 || primary == 0 {
            return;
        }

        let strong = levels >= 4 && primary == secondary;
        let second = Some(secondary).filter(|second| levels >= 4 && *second != primary && *second > 0);
        let reach = (levels + 1) as f64 * rules().handling.beacon_step;
        let area = Aabb::block(pos).grown(reach, reach, reach).stretched(Vec3::new(0.0, 256.0, 0.0));
        let near: Vec<i32> = self
            .players
            .values()
            .filter(|player| player.body.dimension == dimension && player.body.aabb().intersects(&area))
            .map(|player| player.id())
            .collect();
        let duration = 180 + levels * 40;
        for id in near {
            self.add_effect(id, Effect::new(primary, strong as u8, duration));
            if let Some(second) = second {
                self.add_effect(id, Effect::new(second, 0, duration));
            }
        }
    }

    pub fn set_beacon(&mut self, id: i32, primary: i32, secondary: i32) {
        let player = self.players.get_mut(&id).unwrap();
        let dimension = player.body.dimension;
        let window = player.window.as_mut().filter(|window| window.kind == WindowKind::Beacon);
        let Some(window) = window.filter(|window| window.own[0].is_some()) else {
            return;
        };

        let pos = window.blocks[0];
        let levels = match self.world(dimension).block_entity(pos) {
            Some(BlockEntity::Other { data, .. }) => data.int_or("Levels", 0) as usize,
            _ => 0,
        };
        let main = BEACON_EFFECTS.iter().take(levels).any(|list| list.contains(&(primary as u8)));
        let extra =
            secondary == 0 || levels >= 4 && (secondary == primary || secondary == effects::REGENERATION as i32);
        if !main || !extra {
            return;
        }

        self.players.get_mut(&id).unwrap().window.as_mut().unwrap().own[0] = None;
        if let Some(data) = self.device_data(dimension, pos) {
            data.set("Primary", primary);
            data.set("Secondary", secondary);
        }

        self.show_device(dimension, pos);
        self.tick_beacon(dimension, pos);
    }

    fn measure_daylight(&mut self, dimension: Dimension, pos: BlockPos) {
        let state = self.world(dimension).block(pos);
        if !dimension.has_sky() {
            return;
        }

        let sky = self.world(dimension).sky_light_at(pos) as f64 - self.sky_darkness() as f64;
        let angle = self.sun_angle() * std::f64::consts::TAU;
        let rest = [std::f64::consts::TAU, 0.0][(angle < std::f64::consts::PI) as usize];
        let level = (sky * (angle + (rest - angle) * 0.2).cos()).round().clamp(0.0, 15.0) as u8;
        let level = match state.id() {
            blocks::DAYLIGHT_DETECTOR => level,
            _ => 15 - level,
        };
        if level != state.meta() {
            self.switch(dimension, pos, state.with_meta(level));
        }
    }

    pub fn trigger_command(&mut self, dimension: Dimension, pos: BlockPos) {
        let powered = self.world(dimension).is_powered(pos);
        let Some(data) = self.device_data(dimension, pos) else {
            return;
        };

        let was = data.int_or("powered", 0) != 0;
        data.set("powered", powered);
        if powered && !was {
            self.world_mut(dimension).schedule(pos, blocks::COMMAND_BLOCK, 1);
        }
    }

    pub fn fire_command(&mut self, dimension: Dimension, pos: BlockPos) {
        let Some(data) = self.device_data(dimension, pos) else {
            return;
        };

        let command = data.string("Command").unwrap_or("").to_string();
        let (count, output) = self.run_block_command(dimension, pos, &command);
        if let Some(data) = self.device_data(dimension, pos) {
            data.set("SuccessCount", count);
            data.set("LastOutput", crate::text::json(&output));
        }

        self.containers_changed(dimension, pos);
    }

    pub fn run_block_command(&mut self, dimension: Dimension, pos: BlockPos, command: &str) -> (i32, String) {
        let source = Source {
            entity: None,
            name: "@".to_string(),
            dimension,
            pos: pos.center(),
            trusted: true,
            block: Some(pos),
        };
        if command.trim().is_empty() || !self.config.command_blocks {
            return (0, String::new());
        }

        self.affected = 1;
        let ret = self.run_as(&source, command);
        if let Ok(message) = &ret
            && self.level.rule("commandBlockOutput")
            && !message.is_empty()
        {
            self.tell_operators(&format!("§7§o[@: {message}]"));
        }

        match ret {
            Ok(message) => (self.affected, message),
            Err(problem) => (0, problem),
        }
    }

    pub fn edit_command_block(&mut self, id: i32, reader: &mut PacketReader) -> Option<()> {
        let trusted = self.is_operator(id) && self.players[&id].is_creative();
        let on_cart = reader.u8().ok()? == 1;
        let target = match on_cart {
            true => (reader.i32().ok()?, BlockPos::default()),
            false => (0, BlockPos::new(reader.i32().ok()?, reader.i32().ok()?, reader.i32().ok()?)),
        };
        let command = reader.string(32767).ok()?;
        let track = reader.bool().ok()?;
        if !trusted {
            return None;
        }

        let dimension = self.players[&id].body.dimension;
        let data = match self.entities.get_mut(&target.0).map(|entity| &mut entity.kind) {
            Some(EntityKind::Cart(cart)) if on_cart => Some(&mut cart.data),
            _ => self.device_data(dimension, target.1),
        }?;
        data.set("Command", command.as_str());
        data.set("TrackOutput", track);
        if !on_cart {
            self.show_device(dimension, target.1);
        }

        self.players[&id].tell(&format!("Command set: {command}"));

        Some(())
    }
}
