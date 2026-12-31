use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use super::Game;
use super::entity::EntityKind;
use super::player::Player;
use crate::data::items;
use crate::data::special::tag_of;
use crate::fire;
use crate::item::{ItemStack, Slot};
use crate::log;
use crate::nbt::{self, Compound, Tag};
use crate::random::Random;
use crate::version::{rules, wire};
use crate::world::Dimension;
use crate::world::colors::SIDE;
use crate::world::level::write_safely;
use crate::world::position::{ChunkPos, Vec3};

const SIGHT: i32 = 128;
const LARGEST: i32 = 4;
const UNKNOWN: i32 = 3;
const EVERY: i64 = 5;
const WHITE_ARROW: u8 = 0;
const GREEN_ARROW: u8 = 1;
const OUTSIDE_DOT: u8 = 6;

pub struct Map {
    pub scale: i32,
    pub x: i32,
    pub z: i32,
    pub dimension: Dimension,
    colors: Vec<u8>,
    changed: Vec<i64>,
    pub dirty: bool,
}

pub struct Icon {
    pub kind: u8,
    pub turn: u8,
    pub x: i8,
    pub z: i8,
}

impl Map {
    fn new(dimension: Dimension, x: i32, z: i32, scale: i32) -> Self {
        Map {
            scale,
            x,
            z,
            dimension,
            colors: vec![0; (SIDE * SIDE) as usize],
            changed: vec![0; SIDE as usize],
            dirty: true,
        }
    }

    pub fn around(dimension: Dimension, spot: Vec3, scale: i32) -> Self {
        let middle = |value: f64| (rules().handling.map_middle)(value, SIDE << scale);

        Map::new(dimension, middle(spot.x), middle(spot.z), scale)
    }

    fn read(root: &Compound) -> Option<Self> {
        let data = root.compound("data")?;
        let number = |name| data.int_or(name, 0) as i32;
        let colors = data.bytes("colors").filter(|colors| colors.len() == (SIDE * SIDE) as usize)?;
        let dimension = Dimension::from_id(number("dimension"));
        let mut ret = Map::new(dimension, number("xCenter"), number("zCenter"), number("scale").clamp(0, LARGEST));
        ret.colors = colors.to_vec();
        ret.dirty = false;

        Some(ret)
    }

    fn write(&self) -> Compound {
        let data = Compound::new()
            .with("scale", self.scale as i8)
            .with("dimension", self.dimension.id() as i8)
            .with("width", SIDE as i16)
            .with("height", SIDE as i16)
            .with("xCenter", self.x)
            .with("zCenter", self.z)
            .with("colors", Tag::ByteArray(self.colors.clone()));

        Compound::new().with("data", data)
    }

    fn enlarged(&self) -> Self {
        let middle = Vec3::new(self.x as f64, 0.0, self.z as f64);

        Map::around(self.dimension, middle, self.scale + 1)
    }

    fn corner(&self) -> (i32, i32) {
        let half = (SIDE / 2) << self.scale;

        (self.x - half, self.z - half)
    }

    fn icon(&self, kind: u8, spot: Vec3, yaw: f32) -> Option<Icon> {
        let shrink = (1 << self.scale) as f64;
        let (x, z) = ((spot.x - self.x as f64) / shrink, (spot.z - self.z as f64) / shrink);
        let inside = x.abs() <= 63.0 && z.abs() <= 63.0;
        let near = x.abs() < 320.0 && z.abs() < 320.0;
        let edge = |value: f64| (value * 2.0 + 0.5).clamp(-128.0, 127.0) as i8;
        if !near || !inside && kind != WHITE_ARROW {
            return None;
        }

        Some(Icon {
            kind: [OUTSIDE_DOT, kind][inside as usize],
            turn: [0, ((yaw * 16.0 / 360.0).round() as i32 & 15) as u8][inside as usize],
            x: edge(x),
            z: edge(z),
        })
    }
}

fn is_growing(stack: &ItemStack) -> bool {
    stack.id == items::FILLED_MAP && tag_of(stack).int_or("map_is_scaling", 0) != 0
}

fn map_id(slot: &Slot) -> Option<i16> {
    slot.as_ref().filter(|stack| stack.id == items::FILLED_MAP).map(|stack| stack.damage)
}

impl Game {
    fn map_file(&self, id: i16) -> PathBuf {
        self.folder.join("data").join(format!("map_{id}.dat"))
    }

    pub fn count_maps(&mut self) {
        let files = fs::read_dir(self.folder.join("data")).into_iter().flatten().flatten();
        let numbers = files.filter_map(|file| {
            let name = file.file_name().into_string().ok()?;
            name.strip_prefix("map_")?.strip_suffix(".dat")?.parse::<i16>().ok()
        });
        self.last_map = numbers.max().unwrap_or(-1);
    }

    pub fn save_maps(&mut self) {
        let dirty: Vec<i16> = self.maps.iter().filter(|(_, map)| map.dirty).map(|(id, _)| *id).collect();
        for id in &dirty {
            let map = self.maps.get_mut(id).unwrap();
            map.dirty = false;
            let saved = nbt::write_gzip(&map.write());
            if let Err(error) = saved.and_then(|data| write_safely(&self.map_file(*id), &data)) {
                log::error(&format!("Could not save map {id}: {error}"));
            }
        }

        if dirty.is_empty() {
            return;
        }

        let mut counts = Vec::new();
        nbt::write_root(&mut counts, &Compound::new().with("map", self.last_map));
        if let Err(error) = write_safely(&self.folder.join("data").join("idcounts.dat"), &counts) {
            log::error(&format!("Could not save the map count: {error}"));
        }
    }

    pub fn add_map(&mut self, map: Map) -> i16 {
        self.last_map += 1;
        self.maps.insert(self.last_map, map);
        fire!(self, "map", self.last_map as i32);

        self.last_map
    }

    pub fn saved_map(&mut self, id: i16) -> Option<&mut Map> {
        if !self.maps.contains_key(&id) {
            let saved = fs::read(self.map_file(id)).ok().and_then(|data| nbt::read_gzip(&data).ok());
            self.maps.insert(id, Map::read(&saved?)?);
            fire!(self, "map", id as i32);
        }

        self.maps.get_mut(&id)
    }

    fn known_map(&mut self, id: i16, dimension: Dimension) -> i16 {
        if self.saved_map(id).is_some() {
            return id;
        }

        let spawn = self.level.spawn.unwrap_or_default();

        self.add_map(Map::around(dimension, spawn.middle(), UNKNOWN))
    }

    pub fn map_holders(&self) -> Vec<(i32, i16)> {
        let held = |player: &Player| Some((player.id(), map_id(player.inventory.held_item())?));

        self.players.values().filter_map(held).collect()
    }

    fn know_carried_maps(&mut self, id: i32) -> Vec<i16> {
        let player = &self.players[&id];
        let dimension = player.body.dimension;
        let carried = player.inventory.slots.iter().enumerate();
        let carried: Vec<(usize, i16)> = carried.filter_map(|(idx, slot)| Some((idx, map_id(slot)?))).collect();
        let mut ret = Vec::new();
        for (idx, number) in carried {
            let known = self.known_map(number, dimension);
            if known != number {
                let slot = &mut self.players.get_mut(&id).unwrap().inventory.slots[idx];
                *slot = slot.take().map(|stack| ItemStack { damage: known, ..stack });
            }

            ret.push(known);
        }

        ret
    }

    pub fn draw_crafted(&mut self, id: i32, made: ItemStack) -> ItemStack {
        let grows = is_growing(&made);
        if made.id != items::FILLED_MAP || !grows && !rules().handling.compass_draws_map {
            return made;
        }

        let body = &self.players[&id].body;
        let map = match self.maps.get(&made.damage).filter(|_| grows) {
            Some(old) => old.enlarged(),
            None => Map::around(body.dimension, body.pos, UNKNOWN),
        };

        ItemStack {
            damage: self.add_map(map),
            ..made
        }
    }

    pub fn may_craft(&mut self, made: &ItemStack) -> bool {
        !is_growing(made) || self.saved_map(made.damage).is_some_and(|map| map.scale < LARGEST)
    }

    pub fn show_map(&mut self, id: i32, number: i16) {
        if self.saved_map(number).is_none() {
            return;
        }

        if let Some(player) = self.players.get_mut(&id) {
            player.maps.remove(&number);
            self.send_map(id, number, None);
        }
    }

    pub fn start_map(&mut self, id: i32) {
        let body = &self.players[&id].body;
        let map = Map::around(body.dimension, body.pos, 0);
        let number = self.add_map(map);
        self.fill_held_map(id, ItemStack::new(items::FILLED_MAP, 1, number));
        self.count_item(id, "useItem", items::MAP, 1);
    }

    fn fill_held_map(&mut self, id: i32, filled: ItemStack) {
        let player = self.players.get_mut(&id).unwrap();
        let held = player.inventory.held_mut();
        if held.as_ref().is_some_and(|stack| stack.count == 1) {
            *held = Some(filled);
            return;
        }

        if !player.is_creative() {
            player.inventory.take_held(1);
        }

        self.give(id, filled);
    }

    pub fn tick_maps(&mut self) {
        for id in self.players.keys().copied().collect::<Vec<_>>() {
            self.tick_carried_maps(id);
        }

        if self.tick % 10 == 0 {
            self.show_framed_maps();
        }
    }

    fn tick_carried_maps(&mut self, id: i32) {
        let carried = self.know_carried_maps(id);
        if let Some(number) = map_id(self.players[&id].inventory.held_item()) {
            self.explore(id, number);
        }

        if (self.tick + id as i64) % EVERY == 0 {
            carried.into_iter().for_each(|number| self.send_map(id, number, None));
        }
    }

    fn explore(&mut self, id: i32, number: i16) {
        let tick = self.tick;
        let body = &self.players[&id].body;
        let Game { maps, worlds, .. } = self;
        let map = maps.get_mut(&number).unwrap();
        if body.dimension != map.dimension {
            return;
        }

        let world = &worlds[map.dimension as usize];
        let ((left, top), step) = (map.corner(), 1 << map.scale);
        let sight = [SIGHT / 2, SIGHT][map.dimension.has_sky() as usize];
        for column in (tick % 16..SIDE as i64).step_by(16) {
            let x = left + column as i32 * step + step / 2;
            for row in 0..SIDE {
                let z = top + row * step + step / 2;
                let (dx, dz) = (x - body.pos.x as i32, z - body.pos.z as i32);
                if dx * dx + dz * dz >= sight * sight || world.chunk(ChunkPos::new(x >> 4, z >> 4)).is_none() {
                    continue;
                }

                let color = match map.dimension.has_sky() {
                    true => world.map_pixel(x, z, map.scale),
                    false => 41 + Random::for_chunk(0, x, z, 1).below(2) as u8 * 4,
                };
                let pixel = &mut map.colors[(row * SIDE) as usize + column as usize];
                if *pixel != color {
                    *pixel = color;
                    map.changed[column as usize] = tick;
                    map.dirty = true;
                }
            }
        }
    }

    fn icons(&self, number: i16, map: &Map, framed: Option<(Vec3, f32)>) -> Vec<Icon> {
        let carriers = self.players.values().filter(|player| {
            let mut carried = player.inventory.slots.iter().filter_map(map_id);
            player.body.dimension == map.dimension && carried.any(|carried| carried == number)
        });
        let mut ret: Vec<Icon> =
            carriers.filter_map(|player| map.icon(WHITE_ARROW, player.body.pos, player.body.yaw)).collect();
        ret.extend(framed.and_then(|(spot, yaw)| map.icon(GREEN_ARROW, spot, yaw)));

        ret
    }

    fn send_map(&mut self, id: i32, number: i16, framed: Option<(Vec3, f32)>) {
        if self.players[&id].custom.drawn_maps.contains(&number) {
            return;
        }

        let map = &self.maps[&number];
        let since = self.players[&id].maps.get(&number).copied().unwrap_or(-1);
        let fresh = |column: &usize| map.changed[*column] > since;
        let first = (0..SIDE as usize).find(fresh);
        let last = (0..SIDE as usize).rev().find(fresh);
        let area = first.zip(last);
        let pixels = area.map(|(first, last)| {
            let rows = map.colors.chunks(SIDE as usize).flat_map(|row| &row[first..=last]).copied();
            (first as u8, (last - first + 1) as u8, rows.collect::<Vec<u8>>())
        });
        let packets = wire().map(number, map.scale as u8, &self.icons(number, map, framed), pixels);
        let player = self.players.get_mut(&id).unwrap();
        player.maps.insert(number, self.tick);
        packets.into_iter().for_each(|packet| player.send(packet));
    }

    fn show_framed_maps(&mut self) {
        let framed = self.entities.values().filter_map(|entity| {
            let EntityKind::Frame { item, .. } = &entity.kind else {
                return None;
            };

            Some((entity.body.id, map_id(item)?))
        });
        for (frame, number) in framed.collect::<Vec<_>>() {
            let body = &self.entities[&frame].body;
            let (dimension, spot, yaw) = (body.dimension, body.pos, body.yaw);
            let near = |player: &&Player| player.body.pos.distance_squared(spot) < 1024.0;
            let viewers = body.tracker.viewers.iter().filter_map(|viewer| self.players.get(viewer)).filter(near);
            let viewers: Vec<i32> = viewers.map(|player| player.id()).collect();
            if viewers.is_empty() {
                continue;
            }

            let number = self.known_map(number, dimension);
            if let EntityKind::Frame { item: Some(stack), .. } = &mut self.entities.get_mut(&frame).unwrap().kind {
                stack.damage = number;
            }

            viewers.into_iter().for_each(|viewer| self.send_map(viewer, number, Some((spot, yaw))));
        }
    }
}

pub type Maps = BTreeMap<i16, Map>;
