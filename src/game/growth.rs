use super::Game;
use super::plugins::wire::{Place, Spot, replaced_tag};
use crate::data::blocks::{self, BlockState};
use crate::data::items;
use crate::nbt::Tag;
use crate::random::JavaRandom;
use crate::version::{current, rules};
use crate::world::chunk::SECTION_BLOCKS;
use crate::world::generator::{Ground, TreeKind, climate, grow};
use crate::world::position::{BlockPos, FACES, Face, SIDES};
use crate::world::{Dimension, World};
use crate::{fire, refused};

const HASTE: [usize; 2] = [7, 3];
const DAMP: f32 = 0.85;

struct Sprout<'a> {
    world: &'a mut World,
    before: Vec<(BlockPos, BlockState)>,
}

fn read_placed(tag: &Tag) -> Option<(BlockPos, BlockState)> {
    match tag.as_ints() {
        [_, x, y, z, state] => Some((BlockPos::new(*x, *y, *z), BlockState(*state as u16))),
        _ => None,
    }
}

impl Ground for Sprout<'_> {
    fn block(&self, pos: BlockPos) -> BlockState {
        self.world.block(pos)
    }

    fn set(&mut self, pos: BlockPos, state: BlockState) {
        self.before.push((pos, self.world.block(pos)));
        self.world.set_block(pos, state);
    }
}

fn grows(state: BlockState) -> bool {
    matches!(
        state.id(),
        blocks::GRASS
            | blocks::MYCELIUM
            | blocks::WHEAT
            | blocks::CARROTS
            | blocks::POTATOES
            | blocks::PUMPKIN_STEM
            | blocks::MELON_STEM
            | blocks::NETHER_WART
            | blocks::PORTAL
            | blocks::COCOA
            | blocks::CACTUS
            | blocks::REEDS
            | blocks::VINE
            | blocks::BROWN_MUSHROOM
            | blocks::RED_MUSHROOM
            | blocks::SAPLING
            | blocks::LEAVES
            | blocks::LEAVES2
            | blocks::FARMLAND
            | blocks::LIT_REDSTONE_ORE
            | blocks::ICE
            | blocks::SNOW_LAYER
            | blocks::SNOW
            | blocks::LAVA
            | blocks::FLOWING_LAVA
    )
}

fn leaf_may_rot(state: BlockState) -> bool {
    rules().bare.leaves_wait_marked || state.meta() & 4 == 0
}

fn flammability(state: BlockState) -> (i32, i32) {
    if current().data.never_burns.contains(&state.id()) {
        return (0, 0);
    }

    match state.id() {
        blocks::PLANKS | blocks::FENCE | 188..=192 | blocks::FENCE_GATE | 183..=187 => (5, 20),
        53 | 134..=136 | blocks::WOODEN_SLAB | blocks::DOUBLE_WOODEN_SLAB => (5, 20),
        blocks::LOG | blocks::LOG2 | 173 => (5, 5),
        blocks::LEAVES | blocks::LEAVES2 | blocks::WOOL => (30, 60),
        blocks::BOOKSHELF => (30, 20),
        blocks::TNT => (15, 100),
        blocks::TALL_GRASS | blocks::DEAD_BUSH | blocks::DOUBLE_PLANT => (60, 100),
        blocks::YELLOW_FLOWER | blocks::RED_FLOWER => (60, 100),
        blocks::VINE => (15, 100),
        blocks::HAY_BLOCK | blocks::CARPET => (60, 20),
        _ => (0, 0),
    }
}

fn fire_odds(encouraged: i32, difficulty: i32, age: u8, damp: bool) -> i32 {
    if rules().early.hasty_fires {
        return encouraged;
    }

    let risk = [difficulty * 7, 0][rules().olden.fires_ignore_difficulty as usize];

    (encouraged + 40 + risk) / (age as i32 + 30) / [1, 2][damp as usize]
}

fn smothers_grass(state: BlockState) -> bool {
    let thin = matches!(
        state.id(),
        blocks::AIR
            | blocks::SAPLING
            | blocks::GOLDEN_RAIL
            | blocks::DETECTOR_RAIL
            | blocks::YELLOW_FLOWER..=blocks::RED_MUSHROOM
            | blocks::TORCH
            | blocks::FIRE
            | blocks::REDSTONE_WIRE
            | blocks::WHEAT
            | blocks::LADDER
            | blocks::RAIL
            | blocks::LEVER
            | blocks::UNLIT_REDSTONE_TORCH..=blocks::SNOW_LAYER
            | blocks::REEDS
            | blocks::UNPOWERED_REPEATER
            | blocks::POWERED_REPEATER
    );

    match rules().early.grass_needs_open_air {
        true => !thin,
        false => state.opacity() > 2,
    }
}

impl World {
    pub fn burnable_near(&self, pos: BlockPos) -> bool {
        FACES.iter().any(|face| flammability(self.block(pos.side(*face))).0 > 0)
    }

    fn count_near(&self, pos: BlockPos, counts: impl Fn(BlockState) -> bool) -> usize {
        let near = (0..9 * 3 * 9).map(|idx| pos.offset(idx % 9 - 4, idx / 81 - 1, idx / 9 % 9 - 4));

        near.filter(|spot| counts(self.block(*spot))).count()
    }

    fn crop_speed(&self, pos: BlockPos) -> f32 {
        let soil = |x: i32, z: i32| {
            let below = self.block(pos.offset(x, -1, z));
            let quality = match (below.id() == blocks::FARMLAND, below.meta() > 0) {
                (false, _) => 0.0,
                (true, false) => 1.0,
                (true, true) => 3.0,
            };

            match (x, z) {
                (0, 0) => quality,
                _ => quality / 4.0,
            }
        };
        let total: f32 = (0..9).map(|idx| soil(idx % 3 - 1, idx / 3 - 1)).sum();
        let id = self.block(pos).id();
        let same = |x: i32, z: i32| self.block(pos.offset(x, 0, z)).id() == id;
        let (row, column) = (same(1, 0) || same(-1, 0), same(0, 1) || same(0, -1));
        let diagonal = same(1, 1) || same(1, -1) || same(-1, 1) || same(-1, -1);
        let crowded = diagonal || row && column;

        (1.0 + total) / [1.0, 2.0][crowded as usize]
    }
}

impl Game {
    pub fn random_ticks(&mut self, dimension: Dimension) {
        let speed = self.level.rules.get("randomTickSpeed").and_then(|value| value.parse().ok()).unwrap_or(3);
        let mut chunks = crate::world::QuickSet::default();
        for player in self.players.values().filter(|player| player.body.dimension == dimension) {
            let center = player.body.block().chunk();
            chunks.extend(center.around(rules().olden.growth_radius.min(player.view_distance)));
        }

        for chunk in &chunks {
            self.worlds[dimension as usize].live_in(*chunk);
        }

        let hasty = rules().olden.hasty_blocks;
        let extra = [0, speed * HASTE[0] / HASTE[1]][!hasty.is_empty() as usize];
        let mut picked: Vec<BlockPos> = Vec::new();
        for chunk in chunks {
            let world = &self.worlds[dimension as usize];
            let Some(found) = world.chunk(chunk).filter(|_| world.is_ready(chunk)) else {
                continue;
            };

            let filled = found.sections.iter().enumerate().filter_map(|(idx, section)| Some((idx, section.as_ref()?)));
            for (idx, section) in filled {
                let spots = (0..speed + extra).map(|idx| (idx, self.random.next() as usize % SECTION_BLOCKS));
                let growing = spots.filter(|(idx, spot)| {
                    let state = section.blocks[*spot];
                    grows(state) && (*idx < speed || hasty.contains(&state.id()))
                });
                picked.extend(growing.map(|(_, spot)| {
                    let (x, y, z) = (spot & 15, spot >> 8, (spot >> 4) & 15);
                    BlockPos::new(chunk.x * 16 + x as i32, (idx * 16 + y) as i32, chunk.z * 16 + z as i32)
                }));
            }

            picked.drain(..).for_each(|pos| self.random_tick(dimension, pos));

            self.weather_tick(dimension, chunk);
        }
    }

    fn wart_grows(&mut self, dimension: Dimension, state: BlockState) -> bool {
        let at_home = dimension == Dimension::Nether || !rules().olden.warts_need_the_nether;

        state.meta() < 3 && at_home && self.random.below(10) == 0
    }

    fn random_tick(&mut self, dimension: Dimension, pos: BlockPos) {
        let state = self.world(dimension).block(pos);
        match state.id() {
            blocks::GRASS | blocks::MYCELIUM => self.spread_grass(dimension, pos, state),
            blocks::WHEAT | blocks::CARROTS | blocks::POTATOES => self.grow_crop(dimension, pos, state, 7),
            blocks::PUMPKIN_STEM | blocks::MELON_STEM => self.grow_stem(dimension, pos, state),
            blocks::NETHER_WART if self.wart_grows(dimension, state) => {
                self.alter("grow", dimension, pos, state.with_meta(state.meta() + 1));
            }
            blocks::COCOA if state.meta() < 8 && self.random.below(5) == 0 => {
                self.alter("grow", dimension, pos, state.with_meta(state.meta() + 4));
            }
            blocks::PORTAL => self.lure_pigman(dimension, pos),
            blocks::CACTUS | blocks::REEDS => self.grow_column(dimension, pos, state),
            blocks::SAPLING => self.age_sapling(dimension, pos, state),
            blocks::LEAVES | blocks::LEAVES2 if leaf_may_rot(state) => self.decay(dimension, pos),
            blocks::VINE => self.grow_vine(dimension, pos, state),
            blocks::BROWN_MUSHROOM | blocks::RED_MUSHROOM => self.grow_mushroom(dimension, pos, state),
            blocks::FARMLAND => self.dry_farmland(dimension, pos, state),
            blocks::LIT_REDSTONE_ORE => {
                self.change_block(dimension, pos, BlockState::new(blocks::REDSTONE_ORE, 0));
            }
            blocks::ICE | blocks::SNOW_LAYER | blocks::SNOW => self.melt(dimension, pos, state),
            blocks::LAVA | blocks::FLOWING_LAVA => self.lava_fire(dimension, pos),
            _ => {}
        }
    }

    fn spread_grass(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        let world = self.world(dimension);
        let above = world.block(pos.up());
        if world.light_at(pos.up(), 0) < 4 && smothers_grass(above) {
            self.alter("fade", dimension, pos, BlockState::new(blocks::DIRT, 0));
            return;
        }

        if world.light_at(pos.up(), self.sky_darkness()) < 9 {
            return;
        }

        for _ in 0..4 {
            let (dx, dy, dz) = (self.random.between(-1, 1), self.random.between(-3, 1), self.random.between(-1, 1));
            let target = pos.offset(dx, dy, dz);
            let world = self.world(dimension);
            let open = !smothers_grass(world.block(target.up())) && world.light_at(target.up(), 0) >= 4;
            let bare = world.block(target) == BlockState::new(blocks::DIRT, 0) && open;
            if bare && self.may_spread(dimension, target, pos, state) {
                self.change_block(dimension, target, state);
            }
        }
    }

    fn grow_crop(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState, ripe: u8) {
        let world = self.world(dimension);
        if state.meta() >= ripe || world.light_at(pos.up(), self.sky_darkness()) < 9 {
            return;
        }

        let chance = (25.0 / world.crop_speed(pos)) as i32 + 1;
        if self.random.below(chance) == 0 {
            self.alter("grow", dimension, pos, state.with_meta(state.meta() + 1));
        }
    }

    fn grow_stem(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        if state.meta() < 7 {
            return self.grow_crop(dimension, pos, state, 7);
        }

        let fruit = [blocks::PUMPKIN, blocks::MELON_BLOCK][(state.id() == blocks::MELON_STEM) as usize];
        let world = self.world(dimension);
        if SIDES.iter().any(|side| world.block(pos.side(*side)).id() == fruit) || self.random.below(8) != 0 {
            return;
        }

        let target = pos.side(SIDES[self.random.below(4) as usize]);
        let world = self.world(dimension);
        let soil: &[u16] = match rules().olden.stems_need_farmland {
            true => &[blocks::FARMLAND],
            false => &[blocks::DIRT, blocks::GRASS, blocks::FARMLAND],
        };
        if soil.contains(&world.block(target.down()).id()) && world.block(target).is_air() {
            self.alter("grow", dimension, target, BlockState::new(fruit, 0));
        }
    }

    fn grow_column(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        let world = self.world(dimension);
        let height = (1..3).take_while(|down| world.block(pos.offset(0, -down, 0)).id() == state.id()).count();
        if !world.block(pos.up()).is_air() || height >= 2 {
            return;
        }

        if state.meta() < 15 {
            self.set_quietly(dimension, pos, state.with_meta(state.meta() + 1));
            return;
        }

        self.set_quietly(dimension, pos, state.with_meta(0));
        let grown = self.alter("grow", dimension, pos.up(), state.with_meta(0));
        if grown && !self.world(dimension).is_supported(pos.up(), state) {
            self.destroy_block(dimension, pos.up());
        }
    }

    fn grow_vine(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        if self.random.below(4) != 0 {
            return;
        }

        if self.world(dimension).count_near(pos, |near| near.id() == blocks::VINE) > 5 {
            return;
        }

        let face = FACES[self.random.below(6) as usize];
        let target = pos.side(face);
        let world = self.world(dimension);
        let next = match face {
            Face::Down => state,
            Face::Up => state.with_meta(state.meta() & world.vine_walls(target)),
            _ => state.with_meta(world.vine_walls(target)),
        };
        if world.block(target).is_air() && next.meta() != 0 && self.may_spread(dimension, target, pos, next) {
            self.change_block(dimension, target, next);
        }
    }

    fn grow_mushroom(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        if rules().early.mushrooms_stay_put || self.random.below(25) != 0 {
            return;
        }

        if self.world(dimension).count_near(pos, |near| near == state) >= 5 {
            return;
        }

        let mut from = pos;
        for _ in 0..4 {
            let next = self.near_spot(from);
            let world = self.world(dimension);
            from = [from, next][(world.block(next).is_air() && world.is_supported(next, state)) as usize];
        }

        let target = self.near_spot(from);
        let world = self.world(dimension);
        let fits = world.block(target).is_air() && world.is_supported(target, state);
        if fits && self.may_spread(dimension, target, pos, state) {
            self.change_block(dimension, target, state);
        }
    }

    fn near_spot(&mut self, pos: BlockPos) -> BlockPos {
        let (x, z) = (self.random.between(-1, 1), self.random.between(-1, 1));

        pos.offset(x, self.random.below(2) - self.random.below(2), z)
    }

    fn age_sapling(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        let bright = self.world(dimension).light_at(pos.up(), self.sky_darkness()) >= 9;
        let chance = [7, 5][rules().bare.one_sapling as usize];
        if bright && self.random.below(chance) == 0 {
            self.advance_sapling(dimension, pos, state, None);
        }
    }

    fn advance_sapling(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState, by: Option<i32>) {
        let plain = rules().bare.one_sapling;
        let older = [state.meta() | 8, (state.meta() + 1).min(15)][plain as usize];
        if older != state.meta() {
            self.set_quietly(dimension, pos, state.with_meta(older));
            return;
        }

        self.grow_tree(dimension, pos, state, by);
    }

    fn grow_tree(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState, by: Option<i32>) {
        let sapling = [state.meta() & 7, 0][rules().bare.one_sapling as usize];
        let square = self.sapling_square(dimension, pos, sapling);
        let mut random = JavaRandom::new(self.random.next() as i64);
        let kind = match (TreeKind::from_sapling(sapling, &mut random), square) {
            (TreeKind::Jungle, Some(_)) => TreeKind::GiantJungle,
            (TreeKind::Spruce, Some(_)) => [TreeKind::GiantPine, TreeKind::GiantSpruce][random.below(2) as usize],
            (TreeKind::DarkOak, None) => return,
            (kind, _) => kind,
        };
        let is_wide =
            matches!(kind, TreeKind::GiantJungle | TreeKind::GiantSpruce | TreeKind::GiantPine | TreeKind::DarkOak);
        match square.filter(|_| is_wide) {
            Some(root) => {
                let corners = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(x, z)| root.offset(x, 0, z));
                self.sprout(dimension, root, kind, &corners, by);
            }
            None => {
                self.sprout(dimension, pos, kind, &[pos], by);
            }
        }
    }

    pub fn sprout(
        &mut self,
        dimension: Dimension,
        root: BlockPos,
        kind: TreeKind,
        saplings: &[BlockPos],
        by: Option<i32>,
    ) -> bool {
        let mut random = JavaRandom::new(self.random.next() as i64);
        let mut sprout = Sprout {
            world: self.world_mut(dimension),
            before: Vec::new(),
        };
        saplings.iter().for_each(|pos| sprout.set(*pos, BlockState::AIR));
        let grown = grow(&mut sprout, root, kind, &mut random);
        let before = sprout.before;
        if !grown {
            self.undo(dimension, &before);
        }

        if grown && !saplings.is_empty() && self.wants("tree") {
            return self.agree_on_tree(dimension, root, kind, by, &before);
        }

        grown
    }

    fn undo(&mut self, dimension: Dimension, before: &[(BlockPos, BlockState)]) {
        for (pos, old) in before.iter().rev() {
            self.set_quietly(dimension, *pos, *old);
        }
    }

    fn agree_on_tree(
        &mut self,
        dimension: Dimension,
        root: BlockPos,
        kind: TreeKind,
        by: Option<i32>,
        before: &[(BlockPos, BlockState)],
    ) -> bool {
        let mut spots: Vec<BlockPos> = before.iter().map(|(pos, _)| *pos).collect();
        spots.sort();
        spots.dedup();
        let world = self.world(dimension);
        let placed: Vec<_> = spots.iter().map(|pos| (*pos, world.block(*pos))).collect();
        self.undo(dimension, before);
        let place = Place {
            dimension,
            pos: root.corner(),
            yaw: 0.0,
            pitch: 0.0,
        };
        let blocks = replaced_tag(dimension, &placed);
        let reply = fire!(self, "tree", place, kind.name(), by.is_some(), by, blocks, dimension.id());
        if reply.as_ref().is_some_and(Tag::is_refusal) {
            return false;
        }

        let chosen = match &reply {
            Some(reply) => reply.as_list().iter().filter_map(read_placed).collect(),
            None => placed,
        };
        for (pos, state) in chosen {
            self.set_quietly(dimension, pos, state);
        }

        true
    }

    fn sapling_square(&self, dimension: Dimension, pos: BlockPos, kind: u8) -> Option<BlockPos> {
        let world = self.world(dimension);
        let matches = |pos: BlockPos| {
            let state = world.block(pos);
            state.id() == blocks::SAPLING && state.meta() & 7 == kind
        };
        let corners = [(0, 0), (-1, 0), (0, -1), (-1, -1)].map(|(x, z)| pos.offset(x, 0, z));

        corners
            .into_iter()
            .find(|corner| [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().all(|(x, z)| matches(corner.offset(x, 0, z))))
    }

    fn decay(&mut self, dimension: Dimension, pos: BlockPos) {
        let world = self.world(dimension);
        let mut seen = vec![pos];
        let mut edge = vec![pos];
        for _ in 0..4 {
            let around: Vec<BlockPos> = edge.iter().flat_map(|pos| FACES.map(|face| pos.side(face))).collect();
            if around.iter().any(|pos| world.block(*pos).is_log() || !world.is_loaded(*pos)) {
                return;
            }

            edge = around.into_iter().filter(|pos| world.block(*pos).is_leaves() && !seen.contains(pos)).collect();
            edge.sort();
            edge.dedup();
            seen.extend(&edge);
        }

        if refused!(self, "decay", Spot(dimension, pos)) {
            return;
        }

        let state = self.world(dimension).block(pos);
        let loot = super::drops::drops(state, &super::drops::Tool::NONE, &mut self.random);
        self.change_block(dimension, pos, BlockState::AIR);
        loot.into_iter().for_each(|stack| self.scatter_item(dimension, pos, stack));
    }

    fn dry_farmland(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        let world = self.world(dimension);
        let spots = (0..162).map(|idx| pos.offset(idx % 9 - 4, idx / 81, idx / 9 % 9 - 4));
        let wet = spots.into_iter().any(|spot| world.block(spot).is_water()) || self.rains_on(dimension, pos.up());
        let has_crop = matches!(
            world.block(pos.up()).id(),
            blocks::WHEAT | blocks::CARROTS | blocks::POTATOES | blocks::PUMPKIN_STEM | blocks::MELON_STEM
        );
        let next = match (wet, state.meta()) {
            (true, 7) => return,
            (true, _) => state.with_meta(7),
            (false, 0) if has_crop => return,
            (false, 0) => BlockState::new(blocks::DIRT, 0),
            (false, moisture) => state.with_meta(moisture - 1),
        };
        self.change_block(dimension, pos, next);
    }

    fn trample(&mut self, id: i32, dimension: Dimension, pos: BlockPos) {
        let allowed = self.players.contains_key(&id) || self.level.rule("mobGriefing");
        if allowed && self.may_press(id, dimension, pos) {
            self.change_block(dimension, pos, BlockState::new(blocks::DIRT, 0));
        }
    }

    pub fn trample_landing(&mut self, id: i32, distance: f32) {
        let (dimension, spot, floor) = self.floor_of(id);
        let soft = floor.id() == blocks::FARMLAND && !rules().olden.steps_trample_crops;
        if soft && self.random.double() < distance as f64 - 0.5 {
            self.trample(id, dimension, spot);
        }
    }

    pub fn wear_crops(&mut self, id: i32) {
        let (dimension, spot, floor) = self.floor_of(id);
        let worn = floor.id() == blocks::FARMLAND && rules().olden.steps_trample_crops;
        if worn && self.random.below(4) == 0 {
            self.trample(id, dimension, spot);
        }
    }

    pub fn light_underfoot(&mut self, id: i32) {
        let (dimension, spot, floor) = self.floor_of(id);
        if floor.id() == blocks::REDSTONE_ORE && self.may_press(id, dimension, spot) {
            self.light_ore(dimension, spot);
        }
    }

    fn floor_of(&self, id: i32) -> (Dimension, BlockPos, BlockState) {
        let body = self.body(id).unwrap();
        let spot = BlockPos::containing(body.pos.raised(-0.2));

        (body.dimension, spot, self.world(body.dimension).block(spot))
    }

    pub fn light_ore(&mut self, dimension: Dimension, pos: BlockPos) {
        self.change_block(dimension, pos, BlockState::new(blocks::LIT_REDSTONE_ORE, 0));
    }

    fn melt(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        let chunk = self.world(dimension).chunk(pos.chunk()).unwrap();
        if chunk.block_light(pos.x as usize & 15, pos.y, pos.z as usize & 15) <= 11 {
            return;
        }

        let boils = dimension == Dimension::Nether && !rules().olden.ice_survives_the_nether;
        let left = match state.id() {
            blocks::ICE if !boils => BlockState::new(blocks::WATER, 0),
            _ => BlockState::AIR,
        };
        self.alter("fade", dimension, pos, left);
    }

    fn lava_fire(&mut self, dimension: Dimension, pos: BlockPos) {
        if !self.level.rule("doFireTick") {
            return;
        }

        let (dx, dy, dz) = (self.random.between(-1, 1), self.random.between(1, 2), self.random.between(-1, 1));
        let target = pos.offset(dx, dy, dz);
        let world = self.world(dimension);
        let catches = world.block(target).is_air() && world.burnable_near(target);
        if catches && self.may_ignite(dimension, target, "LAVA", None, Some(pos)) {
            self.change_block(dimension, target, BlockState::new(blocks::FIRE, 0));
        }
    }

    fn is_damp(&self, dimension: Dimension, pos: BlockPos) -> bool {
        let (_, wetness) = climate(self.world(dimension).biome(pos.x, pos.z));

        wetness > DAMP && !rules().olden.fires_ignore_climate
    }

    fn fire_gets_wet(&self, dimension: Dimension, pos: BlockPos) -> bool {
        self.rains_on(dimension, pos) || SIDES.iter().any(|side| self.rains_on(dimension, pos.side(*side)))
    }

    pub fn fire_delay(&mut self) -> i64 {
        match (rules().early.hasty_fires, rules().olden.fires_ignore_climate) {
            (true, _) => 10,
            (_, true) => 40,
            _ => 30 + self.random.below(10) as i64,
        }
    }

    pub fn tick_fire_block(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        if !self.level.rule("doFireTick") {
            return;
        }

        let hasty = rules().early.hasty_fires;
        let world = self.world(dimension);
        let below = world.block(pos.down());
        let eternal = below.id() == blocks::NETHERRACK || dimension == Dimension::End && below.id() == blocks::BEDROCK;
        let (fuel, fed) = (world.burnable_near(pos), flammability(below).0 > 0);
        let age = state.meta();
        let spent = !fuel && age > 3 || fuel && !fed && age == 15 && self.random.below(4) == 0;
        if !eternal && (spent || self.fire_gets_wet(dimension, pos)) {
            self.alter("fade", dimension, pos, BlockState::AIR);
            return;
        }

        let older = age + [(self.random.below(3) / 2) as u8, 1][hasty as usize];
        self.set_quietly(dimension, pos, state.with_meta(older.min(15)));
        let delay = self.fire_delay();
        self.world_mut(dimension).schedule(pos, blocks::FIRE, delay);
        let resting = hasty && age < 15 && (age < 4 || age % 2 == 1);
        if resting || !fuel && !eternal {
            return;
        }

        let calm = [0, 50][self.is_damp(dimension, pos) as usize];
        for face in FACES {
            let chance = 300 - 50 * (face.is_horizontal() as i32 ^ 1) - calm;
            self.burn(dimension, pos.side(face), [chance, 1][(hasty && age == 15) as usize], age);
        }

        if hasty && age == 15 {
            return;
        }

        for idx in 0..54 {
            self.spread_fire(dimension, pos, pos.offset(idx % 3 - 1, idx / 9 - 1, idx / 3 % 3 - 1), age);
        }
    }

    fn young_fire(&mut self, age: u8) -> BlockState {
        let older = (age + (self.random.below(5) / 4) as u8).min(15);

        BlockState::new(blocks::FIRE, [older, 0][rules().early.hasty_fires as usize])
    }

    fn burn(&mut self, dimension: Dimension, pos: BlockPos, chance: i32, age: u8) {
        let state = self.world(dimension).block(pos);
        if self.random.below(chance) >= flammability(state).1 || refused!(self, "burn", Spot(dimension, pos)) {
            return;
        }

        let catches = match rules().early.hasty_fires {
            true => self.random.below(2) == 0,
            false => self.random.below(age as i32 + 10) < 5,
        };
        let left = match catches && !self.rains_on(dimension, pos) {
            true => self.young_fire(age),
            false => BlockState::AIR,
        };
        self.change_block(dimension, pos, left);
        if state.id() == blocks::TNT {
            self.prime_tnt(dimension, pos, 80, None);
        }
    }

    fn spread_fire(&mut self, dimension: Dimension, from: BlockPos, pos: BlockPos, age: u8) {
        let world = self.world(dimension);
        if !world.block(pos).is_air() {
            return;
        }

        let around = FACES.iter().map(|face| flammability(world.block(pos.side(*face))).0);
        let encouraged = around.max().unwrap_or(0);
        let odds = fire_odds(encouraged, self.difficulty as i32, age, self.is_damp(dimension, from));
        let chance = 100 * (pos.y - from.y).max(1);
        if encouraged == 0 || odds == 0 || self.random.below(chance) > odds || self.fire_gets_wet(dimension, pos) {
            return;
        }

        let fire = self.young_fire(age);
        let lit = self.may_ignite(dimension, pos, "SPREAD", None, Some(from));
        if lit && self.may_spread(dimension, pos, from, fire) {
            self.change_block(dimension, pos, fire);
        }
    }

    pub fn fertilize(&mut self, dimension: Dimension, pos: BlockPos, by: Option<i32>) -> bool {
        let state = self.world(dimension).block(pos);
        let ripens = rules().handling.meal_ripens;
        match state.id() {
            blocks::WHEAT | blocks::CARROTS | blocks::POTATOES | blocks::PUMPKIN_STEM | blocks::MELON_STEM => {
                if state.meta() >= 7 {
                    return false;
                }

                let by = [self.random.between(2, 5) as u8, 7][ripens as usize];
                let grown = (state.meta() + by).min(7);
                self.change_block(dimension, pos, state.with_meta(grown));
            }
            blocks::COCOA if state.meta() < 8 => {
                let grown = [state.meta() + 4, state.meta() & 3 | 8][ripens as usize];
                self.change_block(dimension, pos, state.with_meta(grown));
            }
            blocks::SAPLING if ripens => self.grow_tree(dimension, pos, state, by),
            blocks::SAPLING => {
                if self.random.below(100) < 45 {
                    self.advance_sapling(dimension, pos, state, by);
                }
            }
            blocks::BROWN_MUSHROOM | blocks::RED_MUSHROOM => {
                let kind =
                    [TreeKind::BrownMushroom, TreeKind::RedMushroom][(state.id() == blocks::RED_MUSHROOM) as usize];
                let soil = self.world(dimension).block(pos.down());
                let fits = matches!(soil.id(), blocks::GRASS | blocks::DIRT | blocks::MYCELIUM);
                if fits && self.random.below(100) < 40 {
                    self.sprout(dimension, pos, kind, &[pos], by);
                }
            }
            blocks::GRASS => self.sprinkle(dimension, pos.up()),
            blocks::TALL_GRASS if state.meta() > 0 && blocks::exists(blocks::DOUBLE_PLANT) => {
                let tall = BlockState::new(blocks::DOUBLE_PLANT, state.meta() + 1);
                if !self.world(dimension).block(pos.up()).is_air() {
                    return false;
                }

                self.set_quietly(dimension, pos, tall);
                self.change_block(
                    dimension,
                    pos.up(),
                    BlockState::new(blocks::DOUBLE_PLANT, rules().ground.tall_plant_top),
                );
            }
            _ => return false,
        }

        true
    }

    fn sprinkle(&mut self, dimension: Dimension, pos: BlockPos) {
        for _ in 0..48 {
            let mut shift = || self.random.between(-3, 3);
            let target = pos.offset(shift(), 0, shift());
            let world = self.world(dimension);
            if !world.block(target).is_air() || world.block(target.down()).id() != blocks::GRASS {
                continue;
            }

            let plant = match self.random.below(10) {
                0 => BlockState::new(blocks::YELLOW_FLOWER, 0),
                1 => BlockState::new(blocks::RED_FLOWER, 0),
                _ => BlockState::new(blocks::TALL_GRASS, 1),
            };
            self.change_block(dimension, target, plant);
        }
    }

    pub fn seed_block(item: i16) -> Option<BlockState> {
        let block = match item {
            items::WHEAT_SEEDS => blocks::WHEAT,
            items::CARROT => blocks::CARROTS,
            items::POTATO => blocks::POTATOES,
            items::PUMPKIN_SEEDS => blocks::PUMPKIN_STEM,
            items::MELON_SEEDS => blocks::MELON_STEM,
            items::NETHER_WART => blocks::NETHER_WART,
            _ => return None,
        };

        Some(BlockState::new(block, 0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fire_spreads_by_the_rules_of_its_time() {
        let odds = [
            (30, 3, 0, false),
            (30, 0, 0, false),
            (60, 3, 5, false),
            (60, 3, 0, true),
        ];
        let odds = odds.map(|(encouraged, level, age, damp)| fire_odds(encouraged, level, age, damp));
        let expected = match current().name {
            "b1.2_01" | "b1.3_01" | "b1.4_01" | "b1.5_01" => [30, 30, 60, 60],
            _ if rules().olden.fires_ignore_difficulty => [2, 2, 2, 1],
            _ => [3, 2, 3, 2],
        };
        assert_eq!(odds, expected);
    }

    #[test]
    fn only_what_burned_back_then_burns() {
        let burns = |id: u16| flammability(BlockState::new(id, 0)).0 > 0;
        let (new, classic) = (current().name == "1.8.9", rules().ground.classic);
        assert!(burns(blocks::PLANKS) && burns(blocks::WOOL) && !burns(163));
        assert_eq!(burns(blocks::FENCE_GATE), new);
        assert_eq!(burns(blocks::DEAD_BUSH), new);
        assert_eq!(burns(blocks::RED_FLOWER), !classic);
        assert_eq!(burns(blocks::CARPET), !classic);
        assert_eq!(burns(blocks::FENCE), !["b1.2_01", "b1.3_01", "b1.4_01", "b1.5_01"].contains(&current().name));
    }
}
