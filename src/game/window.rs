use serde_json::json;

use super::Game;
use super::block_entity::{BlockEntity, ContainerKind};
use super::enchanting::Offer;
use super::entity::Entity;
use super::inventory::{ARMOR, HOTBAR, STORAGE, merge_into};
use super::plugins::pockets;
use super::plugins::wire::{Spot, ids_tag, items_tag, read_item};
use crate::data::blocks;
use crate::data::items;
use crate::data::recipes;
use crate::data::smelting;
use crate::item::{ItemStack, Slot, take_from};
use crate::net::serverbound::Click;
use crate::text;
use crate::version::{current, rules, wire};
use crate::world::Dimension;
use crate::world::position::{BlockPos, Face, SIDES};
use crate::{fire, refused, values};

const OUTSIDE: i16 = -999;
const REACH_SQUARED: f64 = 64.0;

const HORSE_TITLES: [&str; 5] = [
    "entity.horse.name",
    "entity.donkey.name",
    "entity.mule.name",
    "entity.zombiehorse.name",
    "entity.skeletonhorse.name",
];

static EMPTY: Slot = None;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Result,
    Own(usize),
    Grid(usize),
    Block(BlockPos, usize),
    Entity(i32, usize),
    Ender(usize),
    Inventory(usize),
    Shared(usize),
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum WindowKind {
    #[default]
    Player,
    Crafting,
    Chest,
    Ender,
    Furnace,
    Brewing,
    Enchanting,
    Anvil,
    Horse,
    Trading,
    Beacon,
}

pub struct Window {
    pub id: u8,
    pub kind: WindowKind,
    pub places: Vec<Place>,
    pub own: Vec<Slot>,
    pub blocks: Vec<BlockPos>,
    pub block: u16,
    pub shown_properties: Vec<i16>,
    pub offers: [Offer; 3],
    pub offered_for: Slot,
    pub name: Option<String>,
    pub cost: i32,
    pub material: u8,
    pub entity: Option<i32>,
    pub choice: usize,
    pub look: &'static str,
    pub title: String,
    pub shared: Option<Vec<i32>>,
    pub forced: bool,
}

impl Window {
    pub fn type_name(&self) -> &'static str {
        if self.kind == WindowKind::Ender {
            return "ENDER_CHEST";
        }

        match self.look {
            "minecraft:crafting_table" => "WORKBENCH",
            "minecraft:enchanting_table" => "ENCHANTING",
            "minecraft:anvil" => "ANVIL",
            "minecraft:beacon" => "BEACON",
            "minecraft:villager" => "MERCHANT",
            "minecraft:furnace" => "FURNACE",
            "minecraft:brewing_stand" => "BREWING",
            "minecraft:hopper" => "HOPPER",
            "minecraft:dispenser" => "DISPENSER",
            "minecraft:dropper" => "DROPPER",
            "minecraft:container" => "PLAYER",
            _ => "CHEST",
        }
    }
}

#[derive(Default)]
pub struct Drag {
    button: i8,
    slots: Vec<usize>,
}

#[derive(Default)]
struct Opening {
    kind: WindowKind,
    id: &'static str,
    title: String,
    size: u8,
    places: Vec<Place>,
    own: usize,
    blocks: Vec<BlockPos>,
    entity: Option<i32>,
    shared: Option<Vec<i32>>,
}

fn inventory_tail() -> impl Iterator<Item = Place> {
    (HOTBAR..STORAGE).chain(0..HOTBAR).map(Place::Inventory)
}

fn player_places() -> Vec<Place> {
    let crafting = std::iter::once(Place::Result).chain((0..4).map(Place::Grid));
    let armor = (0..4).map(|slot| Place::Inventory(ARMOR + slot));

    crafting.chain(armor).chain(inventory_tail()).collect()
}

fn translated(key: &str) -> String {
    let own = current().data.own_titles.iter().find(|(known, _)| *known == key);

    own.map_or_else(|| json!({ "translate": key }).to_string(), |(_, title)| text::json(title))
}

fn is_brewing_ingredient(id: i16) -> bool {
    use items::*;

    matches!(id, NETHER_WART | REDSTONE | GLOWSTONE_DUST | GUNPOWDER | FERMENTED_SPIDER_EYE | SPIDER_EYE | SUGAR)
        || matches!(id, GHAST_TEAR | SPECKLED_MELON | BLAZE_POWDER | MAGMA_CREAM | GOLDEN_CARROT | RABBIT_FOOT | FISH)
}

fn is_fuel(stack: &ItemStack) -> bool {
    smelting::burn_time(stack) > 0
}

impl Game {
    fn kind(&self, id: i32) -> WindowKind {
        self.players[&id].window.as_ref().map_or(WindowKind::Player, |window| window.kind)
    }

    fn places(&self, id: i32) -> Vec<Place> {
        self.players[&id].window.as_ref().map_or_else(player_places, |window| window.places.clone())
    }

    pub fn top_places(&self, id: i32) -> Vec<Place> {
        const CRAFTING: usize = 5;

        let mut places = self.places(id);
        let own = self.players[&id].window.as_ref().map_or(CRAFTING, |_| places.len() - STORAGE);
        places.truncate(own);

        places
    }

    pub fn peek(&self, id: i32, place: Place) -> &Slot {
        let player = &self.players[&id];
        match place {
            Place::Result => &player.result,
            Place::Own(slot) => player.window.as_ref().map_or(&EMPTY, |window| &window.own[slot]),
            Place::Grid(slot) => &player.crafting[slot],
            Place::Ender(slot) => &player.ender_chest[slot],
            Place::Inventory(slot) => &player.inventory.slots[slot],
            Place::Shared(slot) => {
                let shared = player.window.as_ref().and_then(|window| window.shared.as_ref());
                shared.and_then(|shared| self.box_slot(shared, slot)).unwrap_or(&EMPTY)
            }
            Place::Block(pos, slot) => {
                let entity = self.world(player.body.dimension).block_entity(pos);
                let found = entity.and_then(BlockEntity::slots).and_then(|slots| slots.get(slot));

                found.unwrap_or(&EMPTY)
            }
            Place::Entity(entity, slot) => {
                let slots = self.entities.get(&entity).and_then(Entity::slots);
                slots.and_then(|slots| slots.get(slot)).unwrap_or(&EMPTY)
            }
        }
    }

    pub fn window_slot_mut(&mut self, id: i32, place: Place) -> Option<&mut Slot> {
        if let Place::Shared(slot) = place {
            let shared = self.players[&id].window.as_ref()?.shared.clone()?;
            return self.box_slot_mut(&shared, slot);
        }

        let player = self.players.get_mut(&id).unwrap();
        match place {
            Place::Shared(_) => None,
            Place::Result => Some(&mut player.result),
            Place::Own(slot) => player.window.as_mut().map(|window| &mut window.own[slot]),
            Place::Grid(slot) => Some(&mut player.crafting[slot]),
            Place::Ender(slot) => Some(&mut player.ender_chest[slot]),
            Place::Inventory(slot) => Some(&mut player.inventory.slots[slot]),
            Place::Block(pos, slot) => {
                let world = &mut self.worlds[player.body.dimension as usize];
                world.block_entity_mut(pos)?.slots_mut()?.get_mut(slot)
            }
            Place::Entity(entity, slot) => self.entities.get_mut(&entity)?.slots_mut()?.get_mut(slot),
        }
    }

    fn put(&mut self, id: i32, place: Place, stack: Slot) {
        if let Some(slot) = self.window_slot_mut(id, place) {
            *slot = stack;
        }
    }

    fn accepts(&self, id: i32, place: Place, stack: &ItemStack) -> bool {
        match (self.kind(id), place) {
            (_, Place::Result) => false,
            (_, Place::Inventory(slot @ ARMOR..)) => items::armor_slot(stack.id) == Some(slot - ARMOR),
            (WindowKind::Furnace, Place::Block(_, 1) | Place::Shared(1)) => is_fuel(stack) || stack.id == items::BUCKET,
            (WindowKind::Furnace, Place::Block(_, 2) | Place::Shared(2)) => false,
            (WindowKind::Brewing, Place::Block(_, 3) | Place::Shared(3)) => is_brewing_ingredient(stack.id),
            (WindowKind::Brewing, Place::Block(..) | Place::Shared(_)) => {
                matches!(stack.id, items::POTION | items::GLASS_BOTTLE)
            }
            (WindowKind::Enchanting, Place::Own(1)) => stack.id == items::DYE && stack.damage == 4,
            (WindowKind::Horse, Place::Entity(_, 0)) => stack.id == items::SADDLE,
            (WindowKind::Horse, Place::Entity(horse, 1)) => {
                let barding = (items::IRON_HORSE_ARMOR..=items::DIAMOND_HORSE_ARMOR).contains(&stack.id);
                let horse = self.entities.get(&horse).and_then(|entity| entity.mob()?.horse.as_ref());
                barding && horse.is_some_and(|horse| horse.breed == 0)
            }
            (WindowKind::Beacon, Place::Own(0)) => {
                matches!(stack.id, items::EMERALD | items::DIAMOND | items::GOLD_INGOT | items::IRON_INGOT)
            }
            _ => true,
        }
    }

    fn limit(&self, id: i32, place: Place) -> u8 {
        match (self.kind(id), place) {
            (_, Place::Inventory(ARMOR..)) => 1,
            (WindowKind::Brewing, Place::Block(_, 0..=2) | Place::Shared(0..=2)) => 1,
            (WindowKind::Enchanting | WindowKind::Beacon, Place::Own(0)) => 1,
            (WindowKind::Horse, Place::Entity(_, 0 | 1)) => 1,
            _ => 64,
        }
    }

    fn slot_type(&self, id: i32, raw: Option<usize>) -> &'static str {
        const OVERLAP: usize = 9;

        let Some(raw) = raw else {
            return "OUTSIDE";
        };

        let own = self.places(id).len() - STORAGE;
        if raw >= own {
            return ["CONTAINER", "QUICKBAR"][(raw >= own + STORAGE - HOTBAR) as usize];
        }

        match (self.kind(id), raw) {
            (WindowKind::Player | WindowKind::Crafting, 0) => "RESULT",
            (WindowKind::Player, 5..OVERLAP) => "ARMOR",
            (WindowKind::Furnace | WindowKind::Anvil | WindowKind::Trading, 2) => "RESULT",
            (WindowKind::Furnace, 1) | (WindowKind::Brewing, 3) => "FUEL",
            (WindowKind::Chest | WindowKind::Ender | WindowKind::Horse, _) => "CONTAINER",
            _ => "CRAFTING",
        }
    }

    fn click_action(&self, id: i32, place: Option<Place>, click: &Click) -> (&'static str, &'static str) {
        let player = &self.players[&id];
        let cursor = player.cursor.as_ref();
        let stack = place.and_then(|place| self.peek(id, place).as_ref());
        let second = click.button != 0;
        let (kind, action, idle) = match click.mode {
            0 => {
                let action = match (place, cursor) {
                    (Some(place), _) => self.plain_action(id, place, !second),
                    (None, Some(_)) => ["DROP_ALL_CURSOR", "DROP_ONE_CURSOR"][second as usize],
                    (None, None) => "NOTHING",
                };
                (["LEFT", "RIGHT"][second as usize], action, false)
            }
            1 => (["SHIFT_LEFT", "SHIFT_RIGHT"][second as usize], "MOVE_TO_OTHER_INVENTORY", stack.is_none()),
            2 => {
                let ours =
                    usize::try_from(click.button).ok().and_then(|slot| player.inventory.slots.get(slot)?.as_ref());
                let fits = ours.zip(place).is_none_or(|(stack, place)| self.accepts(id, place, stack));
                let clean = fits && matches!(place, Some(Place::Inventory(_))) || ours.is_none() || stack.is_none();
                let action = ["HOTBAR_MOVE_AND_READD", "HOTBAR_SWAP"][clean as usize];
                ("NUMBER_KEY", action, stack.is_none() && ours.is_none())
            }
            3 => ("MIDDLE", "CLONE_STACK", stack.is_none() || cursor.is_some() || !player.is_creative()),
            4 => {
                let action = ["DROP_ONE_SLOT", "DROP_ALL_SLOT"][second as usize];
                (["DROP", "CONTROL_DROP"][second as usize], action, stack.is_none() || cursor.is_some())
            }
            _ => ("DOUBLE_CLICK", "COLLECT_TO_CURSOR", cursor.is_none()),
        };

        (kind, [action, "NOTHING"][idle as usize])
    }

    fn plain_action(&self, id: i32, place: Place, left: bool) -> &'static str {
        let (clicked, held) = (self.peek(id, place), &self.players[&id].cursor);
        let (clicked, held) = match (clicked, held) {
            (None, None) => return "NOTHING",
            (None, Some(_)) => return ["PLACE_ONE", "PLACE_ALL"][left as usize],
            (Some(_), None) => return ["PICKUP_HALF", "PICKUP_ALL"][left as usize],
            (Some(clicked), Some(held)) => (clicked, held),
        };
        let same = clicked.stacks_with(held);
        let limit = self.limit(id, place).min(held.max_stack());
        if !self.accepts(id, place, held) {
            let fits = same && clicked.count + held.count <= held.max_stack();
            return ["NOTHING", "PICKUP_ALL"][fits as usize];
        }

        if !same {
            return ["NOTHING", "SWAP_WITH_CURSOR"][(held.count <= limit) as usize];
        }

        let wanted = [1, held.count][left as usize];
        let placed = wanted.min(limit.saturating_sub(clicked.count));
        match placed {
            0 => "NOTHING",
            _ if placed == held.count => "PLACE_ALL",
            1 => "PLACE_ONE",
            _ => "PLACE_SOME",
        }
    }

    fn may_click(&mut self, id: i32, places: &[Place], index: Option<usize>, click: &Click) -> bool {
        const DRAG: i8 = 5;

        if click.mode == DRAG || !self.wants("click") {
            return true;
        }

        let (kind, action) = self.click_action(id, index.map(|index| places[index]), click);
        let hotbar = [-1, click.button as i32][(kind == "NUMBER_KEY") as usize];
        let slot = self.slot_type(id, index);

        !refused!(self, "click", id, click.slot as i32, slot, kind, action, hotbar)
    }

    pub fn click(&mut self, id: i32, click: Click) {
        let player = self.players.get_mut(&id).unwrap();
        let current = player.window.as_ref().map_or(0, |window| window.id);
        if click.window != current || player.refused.is_some() {
            return;
        }

        if player.is_spectator() {
            player.shown.clear();
            return;
        }

        let places = self.places(id);
        let index = usize::try_from(click.slot).ok().filter(|index| *index < places.len());
        let allowed = self.may_click(id, &places, index, &click);
        let now = self.players[&id].window.as_ref().map_or(0, |window| window.id);
        if now != current {
            return;
        }

        if !allowed {
            return self.answer_click(id, &places, &click, false);
        }

        let ret = match (click.mode, index) {
            (0, None) if click.slot == OUTSIDE => self.drop_cursor(id, click.button),
            (0, Some(index)) => self.simple_click(id, places[index], click.button == 0),
            (1, Some(index)) => self.quick_move(id, &places, index),
            (2, Some(index)) => self.swap_with_hotbar(id, places[index], click.button),
            (3, Some(index)) => self.clone_stack(id, places[index]),
            (4, Some(index)) => self.throw_from(id, places[index], click.button != 0),
            (5, _) => self.drag(id, &places, index, click.button),
            (6, Some(index)) => self.collect(id, &places, index, click.button != 0),
            _ => None,
        };
        if click.mode != 5 {
            self.players.get_mut(&id).unwrap().drag.slots.clear();
        }

        self.refresh_result(id);
        self.answer_click(id, &places, &click, click.item == ret);
    }

    fn answer_click(&mut self, id: i32, places: &[Place], click: &Click, accepted: bool) {
        let shown: Vec<Slot> = places.iter().map(|place| self.peek(id, *place).clone()).collect();
        let player = self.players.get_mut(&id).unwrap();
        player.send(wire().confirm_click(click.window, click.action, accepted));
        if !accepted {
            player.refused = Some(click.action);
            player.shown.clear();
            return;
        }

        player.shown_cursor = player.cursor.clone();
        let old_result = player.shown.first().cloned().flatten();
        player.shown = shown;
        if places[0] == Place::Result {
            player.shown[0] = old_result;
        }

        let dimension = player.body.dimension;
        let blocks = player.window.as_ref().map_or(Vec::new(), |window| window.blocks.clone());
        blocks.into_iter().for_each(|pos| self.containers_changed(dimension, pos));
    }

    pub fn confirm_refusal(&mut self, id: i32, action: i16) {
        let player = self.players.get_mut(&id).unwrap();
        player.refused = player.refused.filter(|refused| *refused != action);
    }

    fn drop_cursor(&mut self, id: i32, button: i8) -> Slot {
        let count = [64, 1][(button != 0) as usize];
        let player = self.players.get_mut(&id).unwrap();
        let stack = take_from(&mut player.cursor, count)?;
        self.toss(id, stack, false);

        None
    }

    fn simple_click(&mut self, id: i32, place: Place, left: bool) -> Slot {
        let before = self.peek(id, place).clone();
        let cursor = self.players[&id].cursor.clone();
        if place == Place::Result {
            self.take_result_to_cursor(id);
            return before;
        }

        match (&before, &cursor) {
            (None, None) => {}
            (Some(stack), None) => {
                let count = [stack.count.div_ceil(2), stack.count][left as usize];
                let taken = take_from(self.window_slot_mut(id, place)?, count);
                self.players.get_mut(&id).unwrap().cursor = taken;
                self.taken(id, place, stack, count);
            }
            (_, Some(held)) if self.accepts(id, place, held) => self.put_cursor(id, place, left),
            (Some(stack), Some(held)) if stack.stacks_with(held) && stack.count + held.count <= held.max_stack() => {
                self.put(id, place, None);
                self.players.get_mut(&id).unwrap().cursor = Some(held.with_count(held.count + stack.count));
                self.taken(id, place, stack, stack.count);
            }
            _ => {}
        }

        before
    }

    fn put_cursor(&mut self, id: i32, place: Place, left: bool) {
        let limit = self.limit(id, place);
        let Some(mut cursor) = self.players.get_mut(&id).unwrap().cursor.take() else {
            return;
        };

        let Some(slot) = self.window_slot_mut(id, place) else {
            self.players.get_mut(&id).unwrap().cursor = Some(cursor);
            return;
        };

        let differs = slot.as_ref().is_some_and(|stack| !stack.stacks_with(&cursor));
        let swapped = match differs && cursor.count <= limit {
            true => slot.replace(cursor),
            false if differs => Some(cursor),
            false => {
                let count = [1, cursor.count][left as usize];
                let mut moving = cursor.with_count(count);
                merge_into(slot, &mut moving, limit);
                cursor.count -= count - moving.count;
                Some(cursor).filter(|cursor| cursor.count > 0)
            }
        };
        self.players.get_mut(&id).unwrap().cursor = swapped;
    }

    fn take_result_to_cursor(&mut self, id: i32) {
        let player = &self.players[&id];
        let Some(result) = player.result.clone().filter(|_| self.can_take_result(id)) else {
            return;
        };

        let held = player.cursor.as_ref().map_or(0, |cursor| cursor.count);
        let fits = player.cursor.as_ref().is_none_or(|cursor| cursor.stacks_with(&result));
        if !fits || held + result.count > result.max_stack() {
            return;
        }

        let taken = self.draw_crafted(id, result.with_count(held + result.count));
        self.players.get_mut(&id).unwrap().cursor = Some(taken);
        self.result_taken(id);
    }

    fn can_take_result(&self, id: i32) -> bool {
        let player = &self.players[&id];
        let anvil = player.window.as_ref().filter(|window| window.kind == WindowKind::Anvil);

        anvil.is_none_or(|window| window.cost > 0 && (player.is_creative() || player.level >= window.cost))
    }

    fn result_taken(&mut self, id: i32) {
        self.note_crafting(id);
        match self.kind(id) {
            WindowKind::Anvil => self.finish_anvil(id),
            WindowKind::Trading => self.finish_trade(id),
            WindowKind::Crafting => self.use_up_grid(id, (0..9).map(Place::Own)),
            _ => self.use_up_grid(id, (0..4).map(Place::Grid)),
        }

        self.refresh_result(id);
    }

    fn use_up_grid(&mut self, id: i32, grid: impl Iterator<Item = Place>) {
        let Some(made) = self.players[&id].result.clone() else {
            return;
        };

        for place in grid {
            let Some(slot) = self.window_slot_mut(id, place) else {
                continue;
            };

            let Some(used) = take_from(slot, 1) else {
                continue;
            };

            let Some(left) = recipes::leftover(&used, &made) else {
                continue;
            };

            if slot.is_none() {
                *slot = Some(left);
                continue;
            }

            self.give(id, left);
        }
    }

    pub fn refresh_result(&mut self, id: i32) {
        let player = self.players.get_mut(&id).unwrap();
        match player.window.as_ref().map(|window| (window.kind, &window.own)) {
            None => player.result = recipes::craft(&player.crafting, 2),
            Some((WindowKind::Crafting, own)) => player.result = recipes::craft(own, 3),
            Some((WindowKind::Anvil, _)) => self.refresh_anvil(id),
            Some((WindowKind::Trading, _)) => {
                let result = self.trade_result(id);
                self.players.get_mut(&id).unwrap().result = result;
            }
            Some((WindowKind::Enchanting, _)) => self.refresh_offers(id),
            Some(_) => player.result = None,
        }

        let made = self.players[&id].result.clone();
        if made.is_some_and(|made| !self.may_craft(&made)) {
            self.players.get_mut(&id).unwrap().result = None;
        }

        let crafts = matches!(self.kind(id), WindowKind::Player | WindowKind::Crafting);
        if crafts && self.players[&id].result.is_some() && self.wants("prepare_craft") {
            self.offer_craft(id);
        }
    }

    fn offer_craft(&mut self, id: i32) {
        let made = self.players[&id].result.as_ref().map_or(0, |stack| stack.id);
        let grid = self.top_places(id);
        let used = grid.iter().filter(|place| **place != Place::Result);
        let used: Vec<i16> = used.filter_map(|place| Some(self.peek(id, *place).as_ref()?.id)).collect();
        let repairs = items::durability(made) > 0 && used == [made, made];
        fire!(self, "prepare_craft", id, repairs);
    }

    fn taken(&mut self, id: i32, place: Place, stack: &ItemStack, count: u8) {
        let brewed = matches!(place, Place::Block(_, 0..3)) && self.kind(id) == WindowKind::Brewing;
        if brewed && stack.id == items::POTION && stack.damage > 0 {
            self.award(id, "potion");
        }

        let is_output = matches!(place, Place::Block(_, 2)) && self.kind(id) == WindowKind::Furnace;
        if !is_output {
            return;
        }

        self.count_item(id, "craftItem", stack.id, count as i32);
        match stack.id {
            items::IRON_INGOT => self.award(id, "acquireIron"),
            items::COOKED_FISH => self.award(id, "cookFish"),
            _ => {}
        }

        if rules().olden.only_mobs_hold_experience {
            return;
        }

        let total = smelting::experience(stack) * count as f32;
        let extra = self.random.float() < total.fract();
        let body = &self.players[&id].body;
        let (dimension, spot) = (body.dimension, body.pos.raised(0.5));
        let total = total as i32 + extra as i32;
        let reply = match place {
            Place::Block(pos, _) => {
                fire!(self, "extract", id, Spot(dimension, pos), stack.id as i32, count as i32, total)
            }
            _ => None,
        };
        self.drop_experience(dimension, spot, reply.map_or(total, |reply| reply.number()));
    }

    fn targets(&self, id: i32, places: &[Place], index: usize, stack: &ItemStack) -> Vec<usize> {
        let kind = self.kind(id);
        let own = places.len() - STORAGE;
        let everything = own..places.len();
        let picky = rules().early.only_chests_take_shift_clicks;
        if picky && kind != WindowKind::Chest {
            return Vec::new();
        }

        if index < own && picky {
            return everything.collect();
        }

        if index < own {
            let plain = match kind {
                WindowKind::Player | WindowKind::Crafting | WindowKind::Anvil => places[index] != Place::Result,
                WindowKind::Furnace => index != 2,
                _ => false,
            };
            return match plain {
                true => everything.collect(),
                false => everything.rev().collect(),
            };
        }

        let simple = rules().olden.shift_clicks_only_smelt;
        let special: Vec<usize> = match kind {
            WindowKind::Enchanting if simple => return Vec::new(),
            WindowKind::Player | WindowKind::Brewing if simple => Vec::new(),
            WindowKind::Furnace if rules().olden.furnaces_ignore_shift_clicks => Vec::new(),
            WindowKind::Player => {
                let armor = items::armor(stack.id).map(|armor| 5 + armor.slot);
                armor.filter(|slot| self.peek(id, places[*slot]).is_none()).into_iter().collect()
            }
            WindowKind::Chest | WindowKind::Ender => return (0..own).collect(),
            WindowKind::Furnace if smelting::result(stack).is_some() => vec![0],
            WindowKind::Furnace if is_fuel(stack) => vec![1],
            WindowKind::Brewing => {
                let fits = |slot: &usize| *slot < 3 || self.peek(id, places[*slot]).is_none();
                (0..own).filter(|slot| self.accepts(id, places[*slot], stack)).filter(fits).collect()
            }
            WindowKind::Enchanting | WindowKind::Horse | WindowKind::Beacon => {
                (0..own).filter(|slot| self.accepts(id, places[*slot], stack)).collect()
            }
            WindowKind::Anvil => return vec![0, 1],
            _ => Vec::new(),
        };
        if !special.is_empty() {
            return special;
        }

        match index < own + 27 {
            true => (own + 27..own + 36).collect(),
            false => (own..own + 27).collect(),
        }
    }

    fn spread(&mut self, id: i32, places: &[Place], targets: &[usize], stack: &mut ItemStack) {
        for filled in [true, false] {
            for target in targets {
                let limit = self.limit(id, places[*target]);
                let whole = !filled && (limit == 64 || self.kind(id) == WindowKind::Brewing);
                let slot = self.window_slot_mut(id, places[*target]).filter(|slot| slot.is_some() == filled);
                let Some(slot) = slot.filter(|_| stack.count > 0) else {
                    continue;
                };

                match whole {
                    true => {
                        *slot = Some(stack.clone());
                        stack.count = 0;
                    }
                    false => merge_into(slot, stack, limit),
                }
            }
        }
    }

    fn quick_move(&mut self, id: i32, places: &[Place], index: usize) -> Slot {
        let place = places[index];
        let before = self.peek(id, place).clone()?;
        let targets = self.targets(id, places, index, &before);
        if place == Place::Result && !targets.is_empty() {
            return self.quick_craft(id, places, &targets, before);
        }

        let mut left = before.clone();
        self.spread(id, places, &targets, &mut left);
        let moved = before.count - left.count;
        if moved == 0 {
            return None;
        }

        self.put(id, place, Some(left).filter(|left| left.count > 0));
        self.taken(id, place, &before, moved);

        Some(before)
    }

    fn quick_craft(&mut self, id: i32, places: &[Place], targets: &[usize], wanted: ItemStack) -> Slot {
        let mut ret = None;
        for _ in 0..64 {
            let result = self.players[&id].result.clone();
            let same = result.is_some_and(|result| result == wanted);
            if !same || !self.can_take_result(id) || !self.players[&id].inventory.fits(&wanted) {
                break;
            }

            let mut made = self.draw_crafted(id, wanted.clone());
            self.spread(id, places, targets, &mut made);
            self.result_taken(id);
            ret = Some(wanted.clone());
        }

        ret
    }

    fn swap_with_hotbar(&mut self, id: i32, place: Place, button: i8) -> Slot {
        let hotbar = usize::try_from(button).ok().filter(|slot| *slot < HOTBAR)?;
        let ours = self.players[&id].inventory.slots[hotbar].clone();
        let theirs = self.peek(id, place).clone();
        let fits = ours.as_ref().is_none_or(|stack| self.accepts(id, place, stack));
        let Some(theirs) = theirs else {
            if let Some(stack) = ours.filter(|_| fits) {
                let limit = self.limit(id, place);
                let mut moving = stack;
                merge_into(self.window_slot_mut(id, place)?, &mut moving, limit);
                self.players.get_mut(&id).unwrap().inventory.slots[hotbar] =
                    Some(moving).filter(|moving| moving.count > 0);
            }

            return None;
        };

        if place == Place::Result && !self.can_take_result(id) {
            return None;
        }

        let swaps = fits && matches!(place, Place::Inventory(_)) || ours.is_none();
        let inventory = &mut self.players.get_mut(&id).unwrap().inventory;
        let has_empty = inventory.slots[..STORAGE].iter().any(Option::is_none);
        if !swaps && !has_empty {
            return None;
        }

        inventory.slots[hotbar] = Some(theirs.clone());
        let back = match swaps {
            true => ours,
            false => ours.and_then(|stack| inventory.add(stack)),
        };
        if place == Place::Result {
            self.result_taken(id);
            return None;
        }

        self.put(id, place, back);
        self.taken(id, place, &theirs, theirs.count);

        None
    }

    fn clone_stack(&mut self, id: i32, place: Place) -> Slot {
        let stack = self.peek(id, place).clone()?;
        let player = self.players.get_mut(&id).unwrap();
        if player.is_creative() && player.cursor.is_none() {
            player.cursor = Some(stack.with_count(stack.max_stack()));
        }

        None
    }

    fn throw_from(&mut self, id: i32, place: Place, all: bool) -> Slot {
        if self.players[&id].cursor.is_some() {
            return None;
        }

        if place == Place::Result {
            let result = self.players[&id].result.clone().filter(|_| self.can_take_result(id))?;
            self.result_taken(id);
            let result = self.draw_crafted(id, result);
            self.toss(id, result, false);
            return None;
        }

        let stack = take_from(self.window_slot_mut(id, place)?, [1, 64][all as usize])?;
        self.taken(id, place, &stack, stack.count);
        self.toss(id, stack, false);

        None
    }

    fn drag(&mut self, id: i32, places: &[Place], index: Option<usize>, button: i8) -> Slot {
        let player = self.players.get_mut(&id).unwrap();
        let (stage, kind) = (button & 3, button >> 2 & 3);
        if stage == 0 {
            player.drag = Drag {
                button: kind,
                slots: Vec::new(),
            };
            return None;
        }

        let cursor = player.cursor.clone()?;
        if player.drag.button != kind {
            player.drag.slots.clear();
            return None;
        }

        if stage == 1 {
            let index = index.filter(|index| self.can_drag_into(id, places[*index], &cursor))?;
            let slots = &mut self.players.get_mut(&id).unwrap().drag.slots;
            if cursor.count as usize > slots.len() && !slots.contains(&index) {
                slots.push(index);
            }

            return None;
        }

        let slots = std::mem::take(&mut player.drag.slots);
        self.finish_drag(id, places, &slots, cursor, kind);

        None
    }

    fn can_drag_into(&self, id: i32, place: Place, cursor: &ItemStack) -> bool {
        let fits = self.peek(id, place).as_ref().is_none_or(|stack| stack.stacks_with(cursor));

        fits && self.accepts(id, place, cursor)
    }

    fn finish_drag(&mut self, id: i32, places: &[Place], slots: &[usize], cursor: ItemStack, kind: i8) {
        if slots.is_empty() {
            return;
        }

        let creative = self.players[&id].is_creative();
        let share = match kind {
            0 => cursor.count / slots.len() as u8,
            2 if creative => cursor.max_stack(),
            _ => 1,
        };
        let mut left = cursor.count;
        let mut planned: Vec<(usize, ItemStack)> = Vec::new();
        for index in slots {
            let place = places[*index];
            if !self.can_drag_into(id, place, &cursor) || share == 0 || left < share.min(cursor.count) {
                continue;
            }

            let mut slot = self.peek(id, place).clone();
            let mut moving = cursor.with_count(share);
            merge_into(&mut slot, &mut moving, self.limit(id, place));
            left = left.saturating_sub(share - moving.count);
            planned.extend(slot.map(|stack| (*index, stack)));
        }

        let rest = (left > 0).then(|| cursor.with_count(left));
        let Ok(rest) = self.agree_on_drag(id, &planned, rest, &cursor, kind == 1) else {
            self.players.get_mut(&id).unwrap().shown.clear();
            return;
        };

        planned.into_iter().for_each(|(index, stack)| self.put(id, places[index], Some(stack)));
        self.players.get_mut(&id).unwrap().cursor = rest;
    }

    fn agree_on_drag(
        &mut self,
        id: i32,
        planned: &[(usize, ItemStack)],
        rest: Slot,
        cursor: &ItemStack,
        right: bool,
    ) -> Result<Slot, ()> {
        let slots = ids_tag(planned.iter().map(|(index, _)| *index as i32));
        let stacks = items_tag(planned.iter().map(|(_, stack)| stack));
        let reply = fire!(self, "drag", id, slots, stacks, &rest, cursor, right);
        let Some(reply) = reply else {
            return Ok(rest);
        };

        let reply = reply.as_compound().ok_or(())?;

        Ok(reply.get("cursor").and_then(read_item))
    }

    fn collect(&mut self, id: i32, places: &[Place], index: usize, backwards: bool) -> Slot {
        let mut cursor = self.players[&id].cursor.clone()?;
        if self.peek(id, places[index]).is_some() {
            return None;
        }

        let mut order: Vec<Place> = places.iter().copied().filter(|place| *place != Place::Result).collect();
        if backwards {
            order.reverse();
        }

        let max = cursor.max_stack();
        for full_too in [false, true] {
            for place in &order {
                let Some(stack) = self.peek(id, *place).clone().filter(|stack| stack.stacks_with(&cursor)) else {
                    continue;
                };

                if cursor.count >= max || stack.count == max && !full_too {
                    continue;
                }

                let count = stack.count.min(max - cursor.count);
                cursor.count += count;
                self.put(id, *place, Some(stack.with_count(stack.count - count)).filter(|stack| stack.count > 0));
                self.taken(id, *place, &stack, count);
            }
        }

        self.players.get_mut(&id).unwrap().cursor = Some(cursor);

        None
    }

    pub fn creative_slot(&mut self, id: i32, slot: i16, item: Slot) {
        let player = self.players.get_mut(&id).unwrap();
        let fits = |stack: &ItemStack| items::exists(stack.id) && stack.damage >= 0 && (1..=64).contains(&stack.count);
        if !player.is_creative() || !item.as_ref().is_none_or(fits) {
            return;
        }

        let kind = self.slot_type(id, usize::try_from(slot).ok().filter(|slot| *slot < player_places().len()));
        let reply = fire!(self, "creative", id, kind, slot as i32, &item);
        let changed = reply.is_some();
        let Ok(item) = self.altered(reply, item) else {
            self.players.get_mut(&id).unwrap().shown.clear();
            return;
        };

        if slot < 0 {
            if let Some(stack) = item {
                self.toss(id, stack, false);
            }

            return;
        }

        let index = slot as usize;
        let Some(place) = player_places().get(index).copied().filter(|place| *place != Place::Result) else {
            return;
        };

        self.put(id, place, item.clone());
        let player = self.players.get_mut(&id).unwrap();
        if let Some(shown) = player.shown.get_mut(index).filter(|_| player.window.is_none() && !changed) {
            *shown = item;
        }

        self.refresh_result(id);
    }

    pub fn sync_windows(&mut self) {
        let ids: Vec<i32> = self.players.keys().copied().collect();
        for id in ids {
            if !self.window_is_reachable(id) {
                self.close_window(id, true);
            }

            self.sync_slots(id);
            self.sync_properties(id);
        }
    }

    fn window_is_reachable(&self, id: i32) -> bool {
        let player = &self.players[&id];
        let Some(window) = &player.window else {
            return true;
        };

        if window.forced || window.shared.is_some() {
            return true;
        }

        if let Some(entity) = window.entity {
            let body = self.entities.get(&entity).map(|entity| &entity.body).filter(|body| !body.removed);
            return body.is_some_and(|body| {
                body.dimension == player.body.dimension && body.pos.distance_squared(player.body.pos) <= REACH_SQUARED
            });
        }

        let world = self.world(player.body.dimension);
        let stands = |pos: &BlockPos| match window.kind {
            WindowKind::Furnace => matches!(world.block(*pos).id(), blocks::FURNACE | blocks::LIT_FURNACE),
            _ => world.block(*pos).id() == window.block,
        };
        let near = window.blocks.iter().any(|pos| player.body.pos.distance_squared(pos.center()) <= REACH_SQUARED);

        near && window.blocks.iter().all(stands)
    }

    fn sync_slots(&mut self, id: i32) {
        let places = self.places(id);
        let player = &self.players[&id];
        let window = player.window.as_ref().map_or(0, |window| window.id);
        if player.shown.len() != places.len() {
            let slots: Vec<Slot> = places.iter().map(|place| self.peek(id, *place).clone()).collect();
            let player = self.players.get_mut(&id).unwrap();
            player.send(wire().window_items(window, &slots));
            player.send(wire().set_slot(-1, -1, &player.cursor));
            player.shown = slots;
            player.shown_cursor = player.cursor.clone();
            return;
        }

        if rules().primal.players_keep_their_items {
            return;
        }

        let changed: Vec<(usize, Slot)> = places
            .iter()
            .enumerate()
            .filter(|(index, place)| player.shown[*index] != *self.peek(id, **place))
            .map(|(index, place)| (index, self.peek(id, *place).clone()))
            .collect();
        let player = self.players.get_mut(&id).unwrap();
        for (index, slot) in changed {
            player.send(wire().set_slot(window as i8, index as i16, &slot));
            player.shown[index] = slot;
        }

        if player.cursor != player.shown_cursor {
            player.send(wire().set_slot(-1, -1, &player.cursor));
            player.shown_cursor = player.cursor.clone();
        }
    }

    fn properties(&self, id: i32) -> Vec<i16> {
        let player = &self.players[&id];
        let Some(window) = &player.window else {
            return Vec::new();
        };

        let entity = window.blocks.first().and_then(|pos| self.world(player.body.dimension).block_entity(*pos));
        match (window.kind, entity) {
            (WindowKind::Furnace, Some(BlockEntity::Furnace(furnace))) => {
                vec![
                    furnace.burning as i16,
                    furnace.burn_total as i16,
                    furnace.cooked as i16,
                    200,
                ]
            }
            (WindowKind::Brewing, Some(BlockEntity::Brewing(brewing))) => {
                vec![brewing.time_left as i16]
            }
            (WindowKind::Anvil, _) => vec![window.cost as i16],
            (WindowKind::Beacon, Some(BlockEntity::Other { data, .. })) => {
                ["Levels", "Primary", "Secondary"].map(|name| data.int_or(name, 0) as i16).to_vec()
            }
            (WindowKind::Enchanting, _) => {
                let costs = window.offers.iter().map(|offer| offer.cost as i16);
                let seed = (player.enchant_seed & 0xfff0) as i16;
                costs.chain([seed]).chain(window.offers.iter().map(Offer::hint)).collect()
            }
            _ => Vec::new(),
        }
    }

    fn sync_properties(&mut self, id: i32) {
        let properties = self.properties(id);
        let player = self.players.get_mut(&id).unwrap();
        let Some(window) = &mut player.window else {
            return;
        };

        for (index, value) in properties.iter().enumerate() {
            if window.shown_properties.get(index) != Some(value) {
                player.outgoing.send(wire().window_property(window.id, window.look, index as i16, *value));
            }
        }

        window.shown_properties = properties;
    }

    fn open(&mut self, id: i32, opening: Opening) -> bool {
        if rules().primal.players_keep_their_items {
            return false;
        }

        self.close_window(id, false);
        let dimension = self.players[&id].body.dimension;
        let block = opening.blocks.first().map_or(0, |pos| self.world(dimension).block(*pos).id());
        let player = self.players.get_mut(&id).unwrap();
        player.window_counter = player.window_counter % 100 + 1;
        player.shown.clear();
        player.result = None;
        let number = player.window_counter;
        let horse = opening.entity.filter(|_| opening.kind == WindowKind::Horse);
        let packet = match horse {
            Some(horse) => wire().open_horse_window(number, &opening.title, opening.size, horse),
            None => wire().open_window(number, opening.id, &opening.title, opening.size),
        };
        player.window = Some(Window {
            id: player.window_counter,
            kind: opening.kind,
            places: opening.places.into_iter().chain(inventory_tail()).collect(),
            own: vec![None; opening.own],
            blocks: opening.blocks,
            block,
            shown_properties: Vec::new(),
            offers: Default::default(),
            offered_for: None,
            name: None,
            cost: 0,
            material: 0,
            entity: opening.entity,
            choice: 0,
            look: opening.id,
            title: opening.title,
            shared: opening.shared,
            forced: false,
        });
        let refused = refused!(self, "open", id);
        let player = self.players.get_mut(&id).unwrap();
        if player.window.as_ref().is_none_or(|window| window.id != number) {
            return false;
        }

        if refused {
            player.window = None;
            self.forget_view(id, false);
            return false;
        }

        player.send(packet);
        self.refresh_result(id);

        true
    }

    pub fn forget_view(&mut self, id: i32, loud: bool) {
        let busy = std::mem::replace(&mut self.players.get_mut(&id).unwrap().custom.closing, true);
        if self.has_plugins() {
            self.ask("close", values![id, loud && !busy]);
        }

        self.players.get_mut(&id).unwrap().custom.closing = busy;
    }

    pub fn open_shared(&mut self, id: i32, target: &[i32], kind: &str, title: &str) -> bool {
        let size = self.box_size(target);
        if size == 0 || !self.players.contains_key(&id) || target[0] == pockets::WINDOW {
            return false;
        }

        let (kind, look, size) = match kind {
            "FURNACE" => (WindowKind::Furnace, "minecraft:furnace", size),
            "BREWING" => (WindowKind::Brewing, "minecraft:brewing_stand", size),
            "HOPPER" => (WindowKind::Chest, "minecraft:hopper", size),
            "DISPENSER" => (WindowKind::Chest, "minecraft:dispenser", size),
            "DROPPER" => (WindowKind::Chest, "minecraft:dropper", size),
            "PLAYER" => (WindowKind::Chest, "minecraft:container", STORAGE),
            _ => (WindowKind::Chest, "minecraft:chest", size),
        };
        self.open(
            id,
            Opening {
                kind,
                id: look,
                title: text::json(title),
                size: size as u8,
                places: (0..size).map(Place::Shared).collect(),
                shared: Some(target.to_vec()),
                ..Opening::default()
            },
        )
    }

    pub fn open_crafting(&mut self, id: i32, pos: BlockPos) {
        self.open(
            id,
            Opening {
                kind: WindowKind::Crafting,
                id: "minecraft:crafting_table",
                title: translated("container.crafting"),
                size: 0,
                places: std::iter::once(Place::Result).chain((0..9).map(Place::Own)).collect(),
                own: 9,
                blocks: vec![pos],
                ..Opening::default()
            },
        );
    }

    pub fn open_enchanting(&mut self, id: i32, pos: BlockPos) {
        let own = 1 + rules().enchanting_takes_lapis as usize;
        self.open(
            id,
            Opening {
                kind: WindowKind::Enchanting,
                id: "minecraft:enchanting_table",
                title: translated("container.enchant"),
                size: 0,
                places: (0..own).map(Place::Own).collect(),
                own,
                blocks: vec![pos],
                ..Opening::default()
            },
        );
    }

    pub fn open_anvil(&mut self, id: i32, pos: BlockPos) {
        self.open(
            id,
            Opening {
                kind: WindowKind::Anvil,
                id: "minecraft:anvil",
                title: translated("container.repair"),
                size: 0,
                places: vec![Place::Own(0), Place::Own(1), Place::Result],
                own: 2,
                blocks: vec![pos],
                ..Opening::default()
            },
        );
    }

    pub fn open_ender_chest(&mut self, id: i32, pos: BlockPos) {
        let opened = self.open(
            id,
            Opening {
                kind: WindowKind::Ender,
                id: "minecraft:chest",
                title: translated("container.enderchest"),
                size: 27,
                places: (0..27).map(Place::Ender).collect(),
                own: 0,
                blocks: vec![pos],
                ..Opening::default()
            },
        );
        if opened {
            self.show_lid(id, true);
        }
    }

    pub fn open_beacon(&mut self, id: i32, pos: BlockPos) {
        self.open(
            id,
            Opening {
                kind: WindowKind::Beacon,
                id: "minecraft:beacon",
                title: translated("container.beacon"),
                size: 1,
                places: vec![Place::Own(0)],
                own: 1,
                blocks: vec![pos],
                ..Opening::default()
            },
        );
    }

    pub fn open_villager(&mut self, id: i32, villager: i32, title: String, name: Option<String>) {
        self.open(
            id,
            Opening {
                kind: WindowKind::Trading,
                id: "minecraft:villager",
                title: name.map_or_else(|| translated(&title), |name| text::json(&name)),
                places: vec![Place::Own(0), Place::Own(1), Place::Result],
                own: 2,
                entity: Some(villager),
                ..Opening::default()
            },
        );
    }

    pub fn open_entity(&mut self, id: i32, target: i32) {
        let entity = &self.entities[&target];
        let count = entity.slots().map_or(0, Vec::len);
        let breed = entity.mob().and_then(|mob| mob.horse.as_ref()).map(|horse| horse.breed as usize);
        let (kind, window, title) = match (breed, count) {
            (Some(breed), _) => (WindowKind::Horse, "EntityHorse", HORSE_TITLES[breed.min(4)]),
            (_, 5) => (WindowKind::Chest, "minecraft:hopper", "container.minecart"),
            _ => (WindowKind::Chest, "minecraft:chest", "container.minecart"),
        };
        let title = entity.body.name.as_deref().map_or_else(|| translated(title), text::json);
        self.open(
            id,
            Opening {
                kind,
                id: window,
                title,
                size: count as u8,
                places: (0..count).map(|slot| Place::Entity(target, slot)).collect(),
                entity: Some(target),
                ..Opening::default()
            },
        );
    }

    pub fn chest_halves(&self, dimension: Dimension, pos: BlockPos) -> Vec<BlockPos> {
        let world = self.world(dimension);
        let block = world.block(pos).id();
        if !matches!(block, blocks::CHEST | blocks::TRAPPED_CHEST) {
            return vec![pos];
        }

        let other = SIDES.into_iter().find(|side| world.block(pos.side(*side)).id() == block);
        match other {
            None => vec![pos],
            Some(side @ (Face::West | Face::North)) => vec![pos.side(side), pos],
            Some(side) => vec![pos, pos.side(side)],
        }
    }

    pub fn open_container(&mut self, id: i32, pos: BlockPos) {
        let dimension = self.players[&id].body.dimension;
        let halves = self.chest_halves(dimension, pos);
        let world = self.world(dimension);
        let is_lidded = |pos: &BlockPos| {
            let state = world.block(*pos);
            let covered = || world.block(pos.up()).is_cube() || self.is_sat_upon(dimension, *pos);
            matches!(state.id(), blocks::CHEST | blocks::TRAPPED_CHEST) && covered()
        };
        let Some(entity) = world.block_entity(pos).filter(|_| !halves.iter().any(is_lidded)) else {
            return;
        };

        let (kind, window, title) = match entity {
            BlockEntity::Container(container) if container.kind == ContainerKind::Chest && halves.len() == 2 => {
                (WindowKind::Chest, container.kind.window(), "container.chestDouble")
            }
            BlockEntity::Container(container) => (WindowKind::Chest, container.kind.window(), container.kind.title()),
            BlockEntity::Furnace(_) => (WindowKind::Furnace, "minecraft:furnace", "container.furnace"),
            BlockEntity::Brewing(_) => (WindowKind::Brewing, "minecraft:brewing_stand", "container.brewing"),
            _ => return,
        };
        let name = entity.name().filter(|_| rules().handling.names_are_shown);
        let title = name.map_or_else(|| translated(title), text::json);
        let count = entity.slots().map_or(0, Vec::len);
        let places: Vec<Place> =
            halves.iter().flat_map(|half| (0..count).map(|slot| Place::Block(*half, slot))).collect();
        let opened = self.open(
            id,
            Opening {
                kind,
                id: window,
                title,
                size: places.len() as u8,
                places,
                own: 0,
                blocks: halves,
                ..Opening::default()
            },
        );
        if opened {
            self.show_lid(id, true);
        }
    }

    pub fn is_container_open(&self, dimension: Dimension, pos: BlockPos) -> bool {
        self.players.values().any(|player| {
            let window = player.window.as_ref();
            player.body.dimension == dimension && window.is_some_and(|window| window.blocks.contains(&pos))
        })
    }

    fn show_lid(&mut self, id: i32, opened: bool) {
        let player = &self.players[&id];
        let dimension = player.body.dimension;
        let Some(window) = &player.window else {
            return;
        };

        let block = window.block;
        if !matches!(block, blocks::CHEST | blocks::TRAPPED_CHEST | blocks::ENDER_CHEST) || player.is_spectator() {
            return;
        }

        let positions = window.blocks.clone();
        let viewers = self.players.values().filter(|other| {
            let same = other.window.as_ref().is_some_and(|window| window.blocks == positions);
            same && other.body.dimension == dimension && !other.is_spectator()
        });
        let count = viewers.count() - !opened as usize;
        let first = positions[0];
        if block == blocks::TRAPPED_CHEST {
            self.watch_trapped_chest(dimension, &positions, count as u8);
        }

        self.world_block_action(dimension, first, 1, count as u8, block);
        if opened && count == 1 || !opened && count == 0 {
            let name = ["random.chestclosed", "random.chestopen"][opened as usize];
            let pitch = self.random.float() * 0.1 + 0.9;
            self.sound(dimension, first.center(), name, 0.5, pitch);
        }
    }

    fn watch_trapped_chest(&mut self, dimension: Dimension, positions: &[BlockPos], viewers: u8) {
        for pos in positions {
            if let Some(BlockEntity::Container(chest)) = self.world_mut(dimension).block_entity_mut(*pos) {
                chest.viewers = viewers.min(15);
            }

            self.power_changed(dimension, *pos);
        }
    }

    fn world_block_action(&self, dimension: Dimension, pos: BlockPos, first: u8, second: u8, block: u16) {
        self.send_near(dimension, pos.center(), 64.0, None, wire().block_action(pos, first, second, block));
    }

    pub fn close_window(&mut self, id: i32, notify: bool) {
        self.show_lid_closing(id);
        if !self.players.contains_key(&id) {
            return;
        }

        self.forget_view(id, self.players[&id].window.is_some());
        let player = self.players.get_mut(&id).unwrap();
        let window = player.window.take();
        let trader = window.as_ref().and_then(|window| window.entity).filter(|villager| {
            let mob = self.entities.get(villager).and_then(|entity| entity.mob());
            mob.is_some_and(|mob| mob.trades.is_some())
        });
        if let Some(trades) = trader.and_then(|villager| self.mob_of(villager).trades.as_mut()) {
            trades.customer = None;
        }

        let player = self.players.get_mut(&id).unwrap();
        if let Some(window) = window.as_ref().filter(|_| notify) {
            player.send(wire().close_window(window.id));
        }

        player.result = None;
        player.refused = None;
        player.drag.slots.clear();
        if window.is_some() {
            player.shown.clear();
        }

        let own = window.map_or(Vec::new(), |window| window.own);
        let loose = own.into_iter().chain([player.cursor.take()]).chain(std::mem::take(&mut player.crafting));
        let loose: Vec<ItemStack> = loose.flatten().collect();
        loose.into_iter().for_each(|stack| self.give(id, stack));
    }

    fn show_lid_closing(&mut self, id: i32) {
        if self.players.get(&id).is_some_and(|player| player.window.is_some()) {
            self.show_lid(id, false);
        }
    }

    pub fn resend_held(&mut self, id: i32) {
        let player = &self.players[&id];
        let index = STORAGE + player.inventory.held;
        player.send(wire().set_slot(0, index as i16, player.inventory.held_item()));
    }
}
