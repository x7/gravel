use super::Game;
use super::block_entity::{BlockEntity, ContainerKind};
use super::combat::enchant;
use super::drops::{self, Tool};
use super::player::{Chipping, Digging, GameMode};
use super::plugins::hooks::Action;
use super::plugins::wire::Spot;
use crate::data::blocks::{self, BlockState};
use crate::data::effects;
use crate::data::items;
use crate::fire;
use crate::item::{ItemStack, take_from};
use crate::nbt::Tag;
use crate::version::{rules, wire};
use crate::world::Dimension;
use crate::world::position::BlockPos;

const REACH_SQUARED: f64 = 36.0;

fn wears(tool: i16, state: BlockState) -> bool {
    if tool != items::SHEARS {
        let instant = state.info().hardness == Some(0.0) && !rules().olden.instant_blocks_wear_tools;
        return items::digs(tool) && !instant;
    }

    let fabric = matches!(state.id(), blocks::WEB | blocks::TALL_GRASS | blocks::VINE | blocks::TRIPWIRE);
    let wool = state.id() == blocks::WOOL && rules().handling.shears_wear_on_wool;

    state.is_leaves() || fabric || wool
}

impl Game {
    pub fn dig(&mut self, id: i32, status: i8, pos: BlockPos, face: i8) {
        let by_ticks = rules().raw.digs_tick_by_tick;
        match status {
            0 => self.start_digging(id, pos, face),
            1 if by_ticks => self.chip(id, pos),
            2 if by_ticks => self.rest_hands(id),
            3 if by_ticks => self.show_block(id, pos),
            1 => self.stop_digging(id),
            2 => self.finish_digging(id, pos),
            3 if rules().handling.drops_whole_stacks => self.drop_held(id, true),
            4 => self.drop_held(id, false),
            5 => self.release_item(id),
            _ => {}
        }
    }

    fn drop_held(&mut self, id: i32, all: bool) {
        let player = self.players.get_mut(&id).unwrap();
        if player.is_spectator() {
            return;
        }

        if let Some(stack) = player.inventory.take_held([1, 64][all as usize]) {
            self.count_stat(id, "stat.drop", 1);
            self.toss(id, stack, false);
        }
    }

    fn can_reach(&self, id: i32, pos: BlockPos) -> bool {
        let player = &self.players[&id];

        player.body.pos.raised(1.5).distance_squared(pos.center()) <= REACH_SQUARED
    }

    pub fn may_build(&self, id: i32, pos: BlockPos) -> bool {
        let player = &self.players[&id];
        let radius = self.config.spawn_protection;
        let spawn = self.level.spawn.unwrap_or_default();
        let near = (pos.x - spawn.x).abs().max((pos.z - spawn.z).abs()) <= radius;
        let shielded = radius > 0 && near && player.body.dimension == Dimension::Overworld;

        matches!(player.mode, GameMode::Survival | GameMode::Creative) && (!shielded || self.is_operator(id))
    }

    fn start_digging(&mut self, id: i32, pos: BlockPos, face: i8) {
        let dimension = self.players[&id].body.dimension;
        if !self.can_reach(id, pos) || self.players[&id].is_spectator() {
            return self.world_mut(dimension).resend(pos);
        }

        let answer = self.interact(id, Action::HitBlock, Some(pos), Game::face(face));
        if answer.block || answer.item || !self.may_build(id, pos) {
            return self.show_again(dimension, pos);
        }

        if !rules().raw.punches_leave_fire && self.put_out_fire(id, pos, face) {
            return;
        }

        let state = self.world(dimension).block(pos);
        let player = &self.players[&id];
        if player.is_creative() {
            let sword = items::is_sword(player.inventory.held_id());
            if !sword {
                self.break_by_player(id, pos);
            }

            return self.world_mut(dimension).resend(pos);
        }

        if state.is_air() {
            return;
        }

        self.touch_block(id, pos);
        let instant = self.dig_progress(id, state) >= 1.0;
        let held = self.players[&id].inventory.held_item().clone();
        let reply = fire!(self, "damage", id, Spot(dimension, pos), &held, instant);
        if reply.as_ref().is_some_and(Tag::is_refusal) {
            return self.show_again(dimension, pos);
        }

        if instant || reply.is_some() {
            return self.break_by_player(id, pos);
        }

        if rules().raw.digs_tick_by_tick {
            return;
        }

        let started = self.tick;
        self.players.get_mut(&id).unwrap().digging = Some(Digging {
            pos,
            started,
            stage: -1,
            released: false,
        });
    }

    fn rest_hands(&mut self, id: i32) {
        let chipping = &mut self.players.get_mut(&id).unwrap().chipping;
        (chipping.done, chipping.pause) = (0.0, 0);
    }

    fn show_block(&mut self, id: i32, pos: BlockPos) {
        let dimension = self.players[&id].body.dimension;
        self.world_mut(dimension).resend(pos);
    }

    fn chip(&mut self, id: i32, pos: BlockPos) {
        const REST: i32 = 5;

        if !self.can_reach(id, pos) || !self.may_build(id, pos) {
            return;
        }

        let player = &self.players[&id];
        let state = self.world(player.body.dimension).block(pos);
        let step = self.dig_progress(id, state);
        let chipping = &mut self.players.get_mut(&id).unwrap().chipping;
        if chipping.pause > 0 {
            chipping.pause -= 1;
            return;
        }

        if chipping.pos != pos {
            *chipping = Chipping {
                pos,
                ..Chipping::default()
            };
            return;
        }

        if state.is_air() {
            return;
        }

        chipping.done += step;
        if chipping.done < 1.0 {
            return;
        }

        (chipping.done, chipping.pause) = (0.0, REST);
        self.break_by_player(id, pos);
    }

    fn put_out_fire(&mut self, id: i32, pos: BlockPos, face: i8) -> bool {
        let dimension = self.players[&id].body.dimension;
        let Some(beside) = Game::face(face).map(|face| pos.side(face)) else {
            return false;
        };

        if self.world(dimension).block(beside).id() != blocks::FIRE {
            return false;
        }

        self.world_event(dimension, beside, 1004, 0, Some(id));
        self.change_block(dimension, beside, BlockState::AIR);

        true
    }

    fn touch_block(&mut self, id: i32, pos: BlockPos) {
        let dimension = self.players[&id].body.dimension;
        let state = self.world(dimension).block(pos);
        let switch = state.is_button() || state.is_door() || matches!(state.id(), blocks::LEVER | blocks::TRAPDOOR);
        match state.id() {
            _ if state.id() == blocks::CAKE || switch && rules().handling.punches_flip_switches => {
                self.interact_block(id, pos);
            }
            blocks::REDSTONE_ORE => self.light_ore(dimension, pos),
            blocks::NOTEBLOCK => self.play_note(dimension, pos),
            blocks::DRAGON_EGG => self.move_dragon_egg(dimension, pos),
            _ => {}
        }
    }

    fn dig_progress(&self, id: i32, state: BlockState) -> f32 {
        let Some(hardness) = state.info().hardness else {
            return 0.0;
        };

        if hardness == 0.0 {
            return 1.0;
        }

        let player = &self.players[&id];
        let held = player.inventory.held_item().as_ref();
        let mut speed = held.and_then(|stack| state.info().speeds.get(&stack.id)).copied().unwrap_or(1.0);
        let efficiency = held.map_or(0, |stack| stack.enchantment(enchant::EFFICIENCY)) as f32;
        let elsewhere = rules().handling.efficiency_elsewhere;
        let harvests = Tool::held(held).can_harvest(state);
        if efficiency > 0.0 && (harvests || elsewhere == 0.0) {
            let share = [elsewhere, 1.0][(speed > 1.0) as usize];
            speed += (efficiency * efficiency + 1.0) * share;
        }

        speed *= 1.0 + 0.2 * player.living.level(effects::HASTE) as f32;
        speed *= [1.0, 0.3, 0.09, 0.0027, 0.00081][player.living.level(effects::MINING_FATIGUE).clamp(0, 4) as usize];
        let helmet = player.inventory.armor()[0].as_ref();
        let swims = helmet.is_some_and(|stack| stack.enchantment(enchant::AQUA_AFFINITY) > 0);
        let under_water = self.world(player.body.dimension).block_at(player.eyes()).is_water();
        if under_water && !swims {
            speed /= 5.0;
        }

        if !player.body.on_ground {
            speed /= 5.0;
        }

        let divisor = match harvests {
            true => 30.0,
            false => 100.0,
        };

        speed / hardness / divisor
    }

    pub fn stop_digging(&mut self, id: i32) {
        let player = self.players.get_mut(&id).unwrap();
        if let Some(digging) = player.digging.take() {
            self.send_viewers(id, false, wire().break_animation(id, digging.pos, -1));
        }
    }

    fn finish_digging(&mut self, id: i32, pos: BlockPos) {
        let player = &self.players[&id];
        let dimension = player.body.dimension;
        let Some(digging) = player.digging.as_ref().filter(|digging| digging.pos == pos) else {
            return self.world_mut(dimension).resend(pos);
        };

        let started = digging.started;
        if !self.can_reach(id, pos) || !self.may_build(id, pos) {
            self.stop_digging(id);
            return self.world_mut(dimension).resend(pos);
        }

        if self.dug_since(id, pos, started) < 0.7 {
            self.players.get_mut(&id).unwrap().digging.as_mut().unwrap().released = true;
            return self.world_mut(dimension).resend(pos);
        }

        self.stop_digging(id);
        self.break_by_player(id, pos);
    }

    fn dug_since(&self, id: i32, pos: BlockPos, started: i64) -> f32 {
        let state = self.world(self.players[&id].body.dimension).block(pos);

        self.dig_progress(id, state) * (self.tick - started + 1) as f32
    }

    pub fn tick_digging(&mut self, id: i32) {
        let player = &self.players[&id];
        let Some(digging) = &player.digging else {
            return;
        };

        let (pos, started, stage, released) = (digging.pos, digging.started, digging.stage, digging.released);
        let state = self.world(player.body.dimension).block(pos);
        if state.is_air() {
            return self.stop_digging(id);
        }

        let progress = self.dug_since(id, pos, started);
        if released && progress >= 1.0 {
            self.stop_digging(id);
            return self.break_by_player(id, pos);
        }

        let now = ((progress * 10.0) as i8).min(9);
        if now == stage {
            return;
        }

        self.players.get_mut(&id).unwrap().digging.as_mut().unwrap().stage = now;
        self.send_viewers(id, false, wire().break_animation(id, pos, now));
    }

    fn break_by_player(&mut self, id: i32, pos: BlockPos) {
        let player = &self.players[&id];
        let (dimension, creative) = (player.body.dimension, player.is_creative());
        let held = player.inventory.held_item().clone();
        let state = self.world(dimension).block(pos);
        if state.is_air() || state.info().hardness.is_none() && !creative {
            return;
        }

        let Some(experience) = self.may_break(id, pos, state) else {
            return self.show_again(dimension, pos);
        };

        let state = self.world(dimension).block(pos);
        if state.is_air() {
            return;
        }

        let pos = self.main_half(dimension, pos, state, creative);
        let state = self.world(dimension).block(pos);
        self.world_event(dimension, pos, 2001, state.id() as i32 | (state.meta() as i32) << 12, Some(id));
        let tool = Tool {
            stack: held.as_ref(),
            by_player: true,
        };
        let lit = state.id() == blocks::TNT && rules().basics.digging_lights_tnt;
        let harvested = !creative && !lit && tool.can_harvest(state);
        let silk = held.as_ref().is_some_and(|stack| stack.enchantment(enchant::SILK_TOUCH) > 0);
        let mut loot = Vec::new();
        if harvested && self.level.rule("doTileDrops") {
            loot = drops::drops(state, &tool, &mut self.random);
            loot.extend(self.special_drops(dimension, pos, state));
        }

        let whole = silk && drops::can_be_silked(state);
        let boils = dimension == Dimension::Nether && !rules().olden.ice_survives_the_nether;
        let water = state.id() == blocks::ICE && !creative && !whole && !boils;
        let floor = self.world(dimension).block(pos.down());
        let left = match water && (floor.blocks_movement() || floor.is_liquid()) {
            true => BlockState::new(blocks::FLOWING_WATER, 0),
            false => BlockState::AIR,
        };
        self.change_block(dimension, pos, left);
        let undisturbed = silk && !rules().handling.silk_wakes_silverfish;
        if state.id() == blocks::MONSTER_EGG && !creative && !undisturbed {
            self.release_silverfish(dimension, pos);
        }

        let shears = held.as_ref().is_some_and(|stack| stack.id == items::SHEARS);
        if state.id() == blocks::TRIPWIRE && !shears {
            self.cut_wire(dimension, pos);
        }

        if lit {
            self.prime_tnt(dimension, pos, 80, Some(id));
        }

        loot.into_iter().for_each(|stack| self.scatter_item(dimension, pos, stack));
        if creative {
            return;
        }

        self.count_item(id, "mineBlock", state.id() as i16, 1);

        self.drop_experience(dimension, pos.center(), experience);
        self.players.get_mut(&id).unwrap().exhaust(0.025);
        let tool = held.as_ref().map_or(0, |stack| stack.id);
        if wears(tool, state) {
            self.wear_held(id, 1 + items::is_sword(tool) as i16);
        }
    }

    fn may_break(&mut self, id: i32, pos: BlockPos, state: BlockState) -> Option<i32> {
        let player = &self.players[&id];
        let dimension = player.body.dimension;
        let held = player.inventory.held_item().as_ref();
        let silk = held.is_some_and(|stack| stack.enchantment(enchant::SILK_TOUCH) > 0);
        let empty = player.is_creative() || rules().olden.only_mobs_hold_experience;
        let yields = !empty && !silk && Tool::held(held).can_harvest(state);
        let experience = match yields {
            true => drops::experience(state, &mut self.random),
            false => 0,
        };
        let reply = fire!(self, "break", id, Spot(dimension, pos), experience, false);

        reply.map_or(Some(experience), |reply| Some(reply.number()).filter(|experience| *experience >= 0))
    }

    pub fn break_block(&mut self, dimension: Dimension, pos: BlockPos) {
        let state = self.world(dimension).block(pos);
        if state.is_air() {
            return;
        }

        self.world_event(dimension, pos, 2001, state.id() as i32 | (state.meta() as i32) << 12, None);
        let mut loot = drops::drops(state, &Tool::NONE, &mut self.random);
        loot.extend(self.special_drops(dimension, pos, state));
        self.change_block(dimension, pos, BlockState::AIR);
        loot.into_iter().for_each(|stack| self.scatter_item(dimension, pos, stack));
    }

    fn main_half(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState, creative: bool) -> BlockPos {
        let upper = (state.is_door() || state.id() == blocks::DOUBLE_PLANT) && state.meta() & 8 != 0;
        if upper && self.world(dimension).block(pos.down()).id() == state.id() {
            return pos.down();
        }

        if state.id() != blocks::BED || state.meta() & 8 == 0 {
            return pos;
        }

        let foot = pos.side(super::placing::horizontal(state.meta() & 3).opposite());
        match self.world(dimension).block(foot).id() == blocks::BED && !creative {
            true => foot,
            false => pos,
        }
    }

    fn special_drops(&self, dimension: Dimension, pos: BlockPos, state: BlockState) -> Vec<ItemStack> {
        if state.id() == blocks::JUKEBOX {
            return self.record_in(dimension, pos).into_iter().collect();
        }

        let Some(BlockEntity::Other { data, .. }) = self.world(dimension).block_entity(pos) else {
            return Vec::new();
        };

        match state.id() {
            blocks::SKULL => {
                let mut stack = ItemStack::new(items::SKULL, 1, data.int_or("SkullType", 0) as i16);
                let owner =
                    data.get("Owner").or_else(|| data.get("ExtraType").filter(|name| name.as_str() != Some("")));
                if let Some(owner) = owner {
                    let tag = crate::nbt::Compound::new().with("SkullOwner", owner.clone());
                    stack.tag = Some(tag.into());
                }

                vec![stack]
            }
            blocks::STANDING_BANNER | blocks::WALL_BANNER => {
                let mut stack = ItemStack::new(items::BANNER, 1, data.int_or("Base", 0) as i16);
                if let Some(patterns) = data.get("Patterns") {
                    let inner = crate::nbt::Compound::new().with("Patterns", patterns.clone());
                    stack.tag = Some(crate::nbt::Compound::new().with("BlockEntityTag", inner).into());
                }

                vec![stack]
            }
            blocks::FLOWER_POT => {
                let id = data.get("Item").and_then(items::from_saved).filter(|id| *id > 0);
                id.map(|id| ItemStack::new(id, 1, data.int_or("Data", 0) as i16)).into_iter().collect()
            }
            _ => Vec::new(),
        }
    }

    pub fn spill(&mut self, dimension: Dimension, pos: BlockPos, entity: BlockEntity) {
        let machine = match &entity {
            BlockEntity::Furnace(_) => true,
            BlockEntity::Container(container) => container.kind == ContainerKind::Dispenser,
            _ => false,
        };
        if machine && rules().early.machines_swallow_contents {
            return;
        }

        let mut slots = entity.slots().cloned().unwrap_or_default();
        for slot in &mut slots {
            while slot.is_some() {
                let count = self.random.between(10, 30) as u8;
                let stack = take_from(slot, count).unwrap();
                self.scatter_item(dimension, pos, stack);
            }
        }
    }
}
