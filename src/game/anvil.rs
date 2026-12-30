use super::Game;
use crate::data::blocks::{self, BlockState};
use crate::data::enchantments::{self, Enchantment};
use crate::data::items::{self, Tier};
use crate::item::{ItemStack, take_from};
use crate::version::rules;

pub const TOO_EXPENSIVE: i32 = 40;

pub struct Work {
    pub stack: ItemStack,
    pub cost: i32,
    pub material: u8,
}

impl Work {
    pub fn on(item: &ItemStack) -> Self {
        Work {
            stack: item.clone(),
            cost: 0,
            material: 0,
        }
    }
}

pub fn past_work(stack: &ItemStack) -> i32 {
    stack.tag.as_ref().map_or(0, |tag| tag.int_or("RepairCost", 0) as i32)
}

pub fn material_of(id: i16) -> Option<i16> {
    if let Some((_, tier)) = items::tool(id) {
        return Some(match tier {
            Tier::Wood => blocks::PLANKS as i16,
            Tier::Stone => blocks::COBBLESTONE as i16,
            Tier::Iron => items::IRON_INGOT,
            Tier::Diamond => items::DIAMOND,
            Tier::Gold => items::GOLD_INGOT,
        });
    }

    match id {
        298..=301 => Some(items::LEATHER),
        302..=309 => Some(items::IRON_INGOT),
        310..=313 => Some(items::DIAMOND),
        314..=317 => Some(items::GOLD_INGOT),
        _ => None,
    }
}

pub fn price_of(enchantment: &Enchantment) -> i32 {
    match enchantment.weight {
        10.. => 1,
        5.. => 2,
        2.. => 4,
        _ => 8,
    }
}

pub fn remember_work(stack: &mut ItemStack, past: i32) {
    let mut tag = stack.tag.as_deref().cloned().unwrap_or_default();
    tag.set("RepairCost", past);
    stack.tag = Some(tag.into());
}

fn repair(work: &mut Work, material: &ItemStack) -> Option<()> {
    let step = items::durability(work.stack.id) / 4;
    while work.stack.damage > 0 && work.material < material.count {
        work.stack.damage = (work.stack.damage - step).max(0);
        work.material += 1;
    }

    work.cost += work.material as i32;

    (work.material > 0).then_some(())
}

fn combine(work: &mut Work, other: &ItemStack, creative: bool) -> Option<()> {
    let max = items::durability(work.stack.id);
    let is_book = other.id == items::ENCHANTED_BOOK;
    if !is_book && (other.id != work.stack.id || max == 0) {
        return None;
    }

    if !is_book {
        let left = (max - work.stack.damage) + (max - other.damage) + max * 12 / 100;
        let damage = (max - left).max(0);
        work.cost += [0, 2][(damage < work.stack.damage) as usize];
        work.stack.damage = damage.min(work.stack.damage);
    }

    let added = match is_book {
        true => other.stored_enchantments(),
        false => other.enchantments(),
    };
    for (id, level) in added {
        add_enchantment(work, (id, level), is_book, creative);
    }

    Some(())
}

fn add_enchantment(work: &mut Work, (id, level): (i16, i16), from_book: bool, creative: bool) {
    let Some(enchantment) = enchantments::get(id) else {
        return;
    };

    let to_book = work.stack.id == items::ENCHANTED_BOOK;
    let present = match to_book {
        true => work.stack.stored_enchantments(),
        false => work.stack.enchantments(),
    };
    let current = present.iter().find(|entry| entry.0 == id).map_or(0, |entry| entry.1);
    let combined = [level.max(current), level + 1][(level == current) as usize].min(enchantment.max_level);
    let others = present.iter().filter(|entry| entry.0 != id).filter_map(|entry| enchantments::get(entry.0));
    let clashes = others.filter(|other| enchantment.rejects(other)).count() as i32;
    work.cost += clashes;
    if clashes > 0 && !creative || !enchantment.fits_by_hand(work.stack.id) && !to_book && !creative {
        return;
    }

    let price = price_of(enchantment);
    let price = [price, (price / 2).max(1)][from_book as usize];
    work.cost += price * combined as i32;
    work.stack.set_enchantment(id, combined);
}

fn rename(work: &mut Work, name: Option<&str>) -> bool {
    let Some(name) = name else {
        return false;
    };

    let current = work.stack.display_name().unwrap_or("").to_string();
    if name == current {
        return false;
    }

    work.stack.set_display_name(Some(name).filter(|name| !name.is_empty()));
    work.cost += 1;

    true
}

pub fn work_on(item: &ItemStack, other: Option<&ItemStack>, name: Option<&str>, creative: bool) -> Option<Work> {
    let mut work = Work::on(item);
    if let Some(other) = other {
        let repairs = material_of(item.id) == Some(other.id);
        match repairs {
            true => repair(&mut work, other)?,
            false => combine(&mut work, other, creative)?,
        }
    }

    let before = work.cost;
    let renamed = rename(&mut work, name);
    if work.cost == 0 {
        return None;
    }

    let past = past_work(item).max(other.map_or(0, past_work));
    work.cost += past_work(item) + other.map_or(0, past_work);
    if renamed && before == 0 {
        work.cost = work.cost.min(TOO_EXPENSIVE - 1);
    }

    remember_work(&mut work.stack, [past * 2 + 1, past][(before == 0) as usize]);

    Some(work)
}

impl Game {
    pub fn refresh_anvil(&mut self, id: i32) {
        let player = self.players.get_mut(&id).unwrap();
        let creative = player.is_creative();
        let Some(window) = &mut player.window else {
            return;
        };

        let item = window.own[0].as_ref();
        let work =
            item.and_then(|item| (rules().anvil)(item, window.own[1].as_ref(), window.name.as_deref(), creative));
        window.cost = work.as_ref().map_or(0, |work| work.cost);
        window.material = work.as_ref().map_or(0, |work| work.material);
        player.result = work.filter(|work| creative || work.cost < TOO_EXPENSIVE).map(|work| work.stack);
    }

    pub fn finish_anvil(&mut self, id: i32) {
        let player = self.players.get_mut(&id).unwrap();
        let creative = player.is_creative();
        let Some(window) = &mut player.window else {
            return;
        };

        let (cost, pos) = (window.cost, window.blocks[0]);
        let used = [window.material, 64][(window.material == 0) as usize];
        window.own[0] = None;
        take_from(&mut window.own[1], used);
        window.name = None;
        if !creative {
            player.add_levels(-cost);
        }

        let dimension = player.body.dimension;
        self.world_event(dimension, pos, 1021, 0, None);
        if creative || self.random.float() >= 0.12 {
            return;
        }

        let state = self.world(dimension).block(pos);
        let left = match state.meta() >> 2 {
            2.. => BlockState::AIR,
            _ => state.with_meta(state.meta() + 4),
        };
        self.change_block(dimension, pos, left);
    }

    pub fn rename_in_anvil(&mut self, id: i32, name: &str) {
        let name: String = name.chars().filter(|letter| *letter != '§' && !letter.is_control()).take(30).collect();
        let player = self.players.get_mut(&id).unwrap();
        if let Some(window) = &mut player.window {
            window.name = Some(name);
            self.refresh_result(id);
        }
    }
}
