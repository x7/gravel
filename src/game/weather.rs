use super::Game;
use super::combat::{Cause, Damage};
use super::player::Player;
use super::plugins::wire::{Place, Spot};
use crate::data::blocks::{self, BlockState};
use crate::net::packets;
use crate::version::{rules, wire};
use crate::world::Dimension;
use crate::world::generator::climate;
use crate::world::level::Border;
use crate::world::position::{BlockPos, ChunkPos, Vec3};
use crate::{fire, refused};

const DAY: i64 = 24000;
const SNOW_WARMTH: f32 = 0.15;

fn warmth_at(biome: u8, y: i32) -> f32 {
    climate(biome).0 - (y - 64).max(0) as f32 * 0.05 / 30.0
}

fn pours(biome: u8, y: i32) -> bool {
    warmth_at(biome, y) >= SNOW_WARMTH && climate(biome).1 > 0.0
}

impl Game {
    pub fn tick_time_and_weather(&mut self) {
        self.level.age += 1;
        let daylight = self.level.rule("doDaylightCycle");
        self.level.day_time += daylight as i64;
        let age = self.level.age;
        self.worlds.iter_mut().for_each(|world| world.age = age);
        if self.tick % 20 == 0 {
            self.send_time();
        }

        self.skip_night();
        self.tick_border();
        self.level.weather_left -= 1;
        if self.level.weather_left <= 0 {
            let raining = !self.level.raining;
            let left = match raining {
                true => 12000 + self.random.below(12000),
                false => 12000 + self.random.below(168_000),
            };
            let thunder = raining && self.random.below(4) == 0;
            self.set_weather(raining, thunder, left as i64);
        }
    }

    pub fn send_time(&self) {
        self.players.values().for_each(|player| self.send_time_to(player));
    }

    pub fn send_time_to(&self, player: &Player) {
        let (now, offset) = (self.level.day_time, player.custom.time_offset);
        let time = match player.custom.time_relative {
            true => now + offset,
            false => now - now.rem_euclid(DAY) + offset,
        };
        let shown = match self.level.rule("doDaylightCycle") && player.custom.time_relative {
            true => time,
            false => -time.max(1),
        };

        player.send(wire().time(self.level.age, shown));
    }

    pub fn send_weather_to(&self, player: &Player) {
        const RAIN: i32 = 0;

        let raining = player.custom.weather.map_or(self.level.raining, |weather| weather == RAIN);
        let thundering = raining && self.level.thundering;
        player.send(wire().game_state([1, 2][raining as usize], 0.0));
        player.send(wire().game_state(7, raining as i32 as f32));
        player.send(wire().game_state(8, thundering as i32 as f32));
    }

    pub fn set_weather(&mut self, raining: bool, thundering: bool, ticks: i64) {
        self.level.weather_left = ticks;
        if self.level.raining == raining || !refused!(self, "weather", raining) {
            self.level.raining = raining;
        }

        if self.level.thundering == thundering || !refused!(self, "thunder", thundering) {
            self.level.thundering = thundering;
        }

        self.players.values().for_each(|player| self.send_weather_to(player));
    }

    pub fn change_difficulty(&mut self, difficulty: u8) {
        self.difficulty = difficulty;
        self.send_all(wire().difficulty(difficulty));
    }

    pub fn move_spawn(&mut self, pos: BlockPos) {
        let old = Place {
            dimension: Dimension::Overworld,
            pos: self.level.spawn.unwrap_or(pos).corner(),
            yaw: 0.0,
            pitch: 0.0,
        };
        self.level.spawn = Some(pos);
        fire!(self, "spawn_change", old);
        let usual = self.players.values().filter(|player| player.custom.compass.is_none());
        usual.for_each(|player| player.send(wire().spawn_point(pos)));
    }

    pub fn sun_angle(&self) -> f64 {
        let time = self.level.day_time.rem_euclid(DAY) as f64 / DAY as f64 - 0.25;
        let time = time.rem_euclid(1.0);
        let eased = 1.0 - ((time * std::f64::consts::PI).cos() + 1.0) / 2.0;

        time + (eased - time) / 3.0
    }

    pub fn sky_darkness(&self) -> u8 {
        let light = ((self.sun_angle() * std::f64::consts::TAU).cos() * 2.0 + 0.5).clamp(0.0, 1.0);
        let light = light * (1.0 - self.level.raining as i32 as f64 * 5.0 / 16.0);
        let light = light * (1.0 - self.level.thundering as i32 as f64 * 5.0 / 16.0);

        ((1.0 - light) * 11.0) as u8
    }

    pub fn is_night(&self) -> bool {
        self.sky_darkness() >= 4
    }

    pub fn rains_on(&self, dimension: Dimension, pos: BlockPos) -> bool {
        let world = self.world(dimension);
        if !self.level.raining || !world.sees_sky(pos) || !pours(world.biome(pos.x, pos.z), pos.y) {
            return false;
        }

        world.rain_height(pos.x, pos.z) <= pos.y
    }

    pub fn weather_tick(&mut self, dimension: Dimension, chunk: ChunkPos) {
        if dimension != Dimension::Overworld || !self.level.raining {
            return;
        }

        if self.level.thundering && self.random.below(100_000) == 0 {
            self.strike_chunk(chunk);
        }

        if self.random.below(16) != 0 {
            return;
        }

        let (x, z) = (chunk.x * 16 + self.random.below(16), chunk.z * 16 + self.random.below(16));
        let world = self.world(dimension);
        let pos = BlockPos::new(x, world.rain_height(x, z), z);
        let biome = world.biome(x, z);
        let below = world.block(pos.down());
        if below.id() == blocks::CAULDRON {
            let fills = pours(biome, pos.y) && !rules().olden.cauldrons_ignore_rain;
            return self.rain_into(dimension, pos.down(), below, fills);
        }

        if warmth_at(biome, pos.y) >= SNOW_WARMTH {
            return;
        }

        if below == BlockState::new(blocks::WATER, 0) {
            let ice = BlockState::new(blocks::ICE, 0);
            if self.may_form(dimension, pos.down(), ice, None) {
                self.change_block(dimension, pos.down(), ice);
            }

            return;
        }

        let snow = BlockState::new(blocks::SNOW_LAYER, 0);
        let settles = world.block(pos).is_air() && world.is_supported(pos, snow);
        if settles && self.may_form(dimension, pos, snow, None) {
            self.change_block(dimension, pos, snow);
        }
    }

    fn rain_into(&mut self, dimension: Dimension, pos: BlockPos, cauldron: BlockState, fills: bool) {
        if fills && cauldron.meta() < 3 && self.random.below(20) == 0 {
            self.change_block(dimension, pos, cauldron.with_meta(cauldron.meta() + 1));
        }
    }

    fn strike_chunk(&mut self, chunk: ChunkPos) {
        let (x, z) = (chunk.x * 16 + self.random.below(16), chunk.z * 16 + self.random.below(16));
        let pos = BlockPos::new(x, self.world(Dimension::Overworld).rain_height(x, z), z);
        if self.rains_on(Dimension::Overworld, pos) {
            self.lightning(Dimension::Overworld, pos);
        }
    }

    pub fn show_lightning(&mut self, dimension: Dimension, pos: BlockPos) {
        let id = self.take_entity_id();
        let spot = pos.middle();
        self.send_near(dimension, spot, 512.0, None, wire().lightning(id, spot));
        self.sound(dimension, spot, "ambient.weather.thunder", 100.0, 0.9);
        self.sound(dimension, spot, "random.explode", 2.0, 0.6);
    }

    pub fn lightning(&mut self, dimension: Dimension, pos: BlockPos) {
        let spot = pos.middle();
        let place = Place {
            dimension,
            pos: spot,
            yaw: 0.0,
            pitch: 0.0,
        };
        if refused!(self, "lightning", place) {
            return;
        }

        self.show_lightning(dimension, pos);
        let burns = self.world(dimension).block(pos).is_air() && self.level.rule("doFireTick");
        if burns && self.may_ignite(dimension, pos, "LIGHTNING", None, None) {
            self.change_block(dimension, pos, BlockState::new(blocks::FIRE, 0));
        }

        for target in self.living_in(dimension, |body| body.pos.distance_squared(spot) < 9.0) {
            self.hurt(target, Damage::plain(Cause::Lightning, 5.0));
            self.ignite(target, 160, None);
            self.strike_by_lightning(target);
        }
    }

    fn tick_border(&mut self) {
        let border = &mut self.level.border;
        if border.time_left > 0 {
            border.size += (border.target - border.size) / border.time_left as f64;
            border.time_left -= 1;
        }

        let Border {
            x,
            z,
            size,
            damage,
            buffer,
            ..
        } = *border;
        let outside: Vec<(i32, f64)> = self
            .players
            .values()
            .filter(|player| player.mode.is_vulnerable() && player.is_alive())
            .map(|player| {
                let gap = (player.body.pos.x - x).abs().max((player.body.pos.z - z).abs()) - size / 2.0;
                (player.id(), gap - buffer)
            })
            .filter(|(_, gap)| *gap > 0.0 && damage > 0.0)
            .collect();
        for (id, gap) in outside {
            self.hurt(id, Damage::plain(Cause::Suffocation, (gap * damage).max(1.0) as f32));
        }
    }

    fn skip_night(&mut self) {
        let awake = |player: &Player| {
            let counts = !player.is_spectator() && !player.custom.sleepless;
            counts && player.sleep_ticks < 100
        };
        let sleeping = self.players.values().any(|player| player.sleeping.is_some());
        if !sleeping || self.players.values().any(awake) {
            return;
        }

        if self.level.rule("doDaylightCycle") {
            self.level.day_time += DAY - self.level.day_time.rem_euclid(DAY);
        }

        let ids: Vec<i32> = self.players.keys().copied().collect();
        ids.into_iter().for_each(|id| self.wake_up(id));
        if self.level.raining {
            let left = 12000 + self.random.below(168_000) as i64;
            self.set_weather(false, false, left);
        }

        self.send_time();
    }

    pub fn wake_up(&mut self, id: i32) {
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };

        let Some(bed) = player.sleeping.take() else {
            return;
        };

        player.sleep_ticks = 0;
        let (dimension, yaw) = (player.body.dimension, player.body.yaw);
        fire!(self, "bed_leave", id, Spot(dimension, bed));
        self.send_viewers(id, true, wire().animation(id, packets::LEAVE_BED));
        let state = self.world(dimension).block(bed);
        if state.id() == blocks::BED {
            self.set_quietly(dimension, bed, state.with_meta(state.meta() & !4));
        }

        let spot = self.bed_exit(bed).unwrap_or(bed.corner() + Vec3::new(0.5, 0.6, 0.5));
        self.teleport(id, spot, yaw, 0.0);
    }

    pub fn tick_sleep(&mut self, id: i32) {
        let player = self.players.get_mut(&id).unwrap();
        let Some(bed) = player.sleeping else {
            return;
        };

        player.sleep_ticks = (player.sleep_ticks + 1).min(100);
        let dimension = player.body.dimension;
        let gone = self.world(dimension).block(bed).id() != blocks::BED;
        if gone || !self.is_night() && !self.level.thundering {
            self.wake_up(id);
        }
    }
}
