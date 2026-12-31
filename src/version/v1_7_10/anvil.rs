use std::iter;

use crate::data::enchantments::{self, Enchantment};
use crate::data::items;
use crate::game::anvil::{TOO_EXPENSIVE, Work, material_of, past_work, price_of, remember_work};
use crate::item::ItemStack;

const TOOL_NAME_PRICE: i32 = 7;
const NAME_DISCOUNT: i32 = 9;

fn enchantments_of(stack: &ItemStack) -> Vec<(i16, i16)> {
    match stack.id {
        items::ENCHANTED_BOOK => stack.stored_enchantments(),
        _ => stack.enchantments(),
    }
}

fn price_from(kind: &Enchantment, is_book: bool) -> i32 {
    let price = price_of(kind);

    [price, (price / 2).max(1)][is_book as usize]
}

fn is_filled_book(stack: &ItemStack) -> bool {
    stack.id == items::ENCHANTED_BOOK && !stack.stored_enchantments().is_empty()
}

fn repair(work: &mut Work, material: &ItemStack) -> Option<()> {
    let step = items::durability(work.stack.id) / 4;
    let kinds = enchantments_of(&work.stack).len() as i32;
    while work.stack.damage > 0 && work.material < material.count {
        let fixed = work.stack.damage.min(step);
        work.stack.damage -= fixed;
        work.material += 1;
        work.cost += (fixed as i32 / 100).max(1) + kinds;
    }

    (work.material > 0).then_some(())
}

fn join_damage(work: &mut Work, other: &ItemStack) {
    let max = items::durability(work.stack.id);
    let added = (max - other.damage) + (max as i32 * 12 / 100) as i16;
    let damage = (work.stack.damage - added).max(0);
    if damage < work.stack.damage {
        work.stack.damage = damage;
        work.cost += (added as i32 / 100).max(1);
    }
}

fn combine(work: &mut Work, other: &ItemStack, creative: bool) -> Option<()> {
    let durable = items::durability(work.stack.id) > 0;
    let is_book = is_filled_book(other);
    if !is_book && (other.id != work.stack.id || !durable) {
        return None;
    }

    if !is_book {
        join_damage(work, other);
    }

    let added = enchantments_of(other);
    let known = |(id, level)| Some((enchantments::get(id)?, level));
    for (kind, level) in added.into_iter().filter_map(known) {
        add_enchantment(work, kind, level, price_from(kind, is_book), creative);
    }

    Some(())
}

fn add_enchantment(work: &mut Work, kind: &Enchantment, level: i16, price: i32, creative: bool) {
    let present = enchantments_of(&work.stack);
    let current = present.iter().find(|entry| entry.0 == kind.id).map_or(0, |entry| entry.1);
    let combined = [level.max(current), level + 1][(level == current) as usize];
    let gained = (combined - current) as i32;
    let others = present.iter().filter(|entry| entry.0 != kind.id).filter_map(|entry| enchantments::get(entry.0));
    let clashes = others.filter(|other| kind.rejects(other)).count() as i32;
    work.cost += clashes * gained;
    if clashes > 0 || !kind.fits_by_hand(work.stack.id) && work.stack.id != items::ENCHANTED_BOOK && !creative {
        return;
    }

    work.cost += price * gained;
    work.stack.set_enchantment(kind.id, combined.min(kind.max_level));
}

fn rename(work: &mut Work, name: &str) -> (i32, i32) {
    let current = work.stack.display_name().unwrap_or("").to_string();
    if name == current {
        return (0, 0);
    }

    let price = match items::durability(work.stack.id) > 0 {
        true => TOOL_NAME_PRICE,
        false => work.stack.count as i32 * 5,
    };
    let was_named = !current.is_empty() && !name.is_empty();
    work.stack.set_display_name(Some(name).filter(|name| !name.is_empty()));

    (price, [0, price / 2][was_named as usize])
}

fn past_price(result: &ItemStack, past: i32, is_book: bool) -> i32 {
    let present = enchantments_of(result);
    let price = |(nth, (id, level)): (i32, &(i16, i16))| {
        nth + *level as i32 * enchantments::get(*id).map_or(1, |kind| price_from(kind, is_book))
    };
    let ret = past + (1..).zip(&present).map(price).sum::<i32>();

    [ret, (ret / 2).max(1)][is_book as usize]
}

pub fn work_on(item: &ItemStack, other: Option<&ItemStack>, name: Option<&str>, creative: bool) -> Option<Work> {
    let mut work = Work::on(item);
    if let Some(other) = other {
        let repairs = items::durability(item.id) > 0 && material_of(item.id) == Some(other.id);
        match repairs {
            true => repair(&mut work, other)?,
            false => combine(&mut work, other, creative)?,
        }
    }

    let (name_price, renaming) = rename(&mut work, name.unwrap_or(""));
    let only_renamed = work.cost == 0;
    work.cost += name_price;
    if work.cost == 0 {
        return None;
    }

    let past = past_work(item) + other.map_or(0, past_work) + renaming;
    work.cost += past_price(&work.stack, past, other.is_some_and(is_filled_book));
    if only_renamed {
        work.cost = work.cost.min(TOO_EXPENSIVE - 1);
    }

    let past = iter::once(item).chain(other).map(past_work).max().unwrap_or(0);
    let discount = [0, NAME_DISCOUNT][work.stack.display_name().is_some() as usize];
    remember_work(&mut work.stack, (past - discount).max(0) + 2);

    Some(work)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::blocks;
    use crate::nbt::Compound;

    fn stack(text: &str) -> ItemStack {
        let words: Vec<i32> = text.split([':', ',']).map(|word| word.parse().unwrap()).collect();
        let mut ret = ItemStack::new(words[0] as i16, words[2] as u8, words[1] as i16);
        if words[3] >= 0 {
            ret.tag = Some(Compound::new().with("RepairCost", words[3]).into());
        }

        let kinds = words[4..].as_chunks().0;
        kinds.iter().for_each(|[id, level]| ret.set_enchantment(*id as i16, *level as i16));

        ret
    }

    fn named(text: &str) -> Option<ItemStack> {
        let (body, name) = text.split_once('/')?;
        let mut ret = stack(body);
        ret.set_display_name(Some(name).filter(|name| !name.is_empty()));

        Some(ret)
    }

    #[test]
    fn prices_match_the_real_game() {
        if !blocks::exists(blocks::ANVIL) {
            return;
        }

        let exists = |id: i16| enchantments::all().iter().any(|enchantment| enchantment.id == id);
        let known = |stack: ItemStack| enchantments_of(&stack).iter().all(|(id, _)| exists(*id));
        for line in include_str!("anvil_samples.txt").lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            let [creative, item, other, name, cost, material, result] = parts[..] else {
                panic!("odd sample {line}");
            };
            if ![item, other].into_iter().filter_map(named).all(known) {
                continue;
            }

            let (creative, cost) = (creative == "1", cost.parse::<i32>().unwrap());
            let work = work_on(&named(item).unwrap(), named(other).as_ref(), Some(name.trim_matches('"')), creative);
            let work = work.filter(|work| creative || work.cost < TOO_EXPENSIVE);
            let Some(wanted) = named(result) else {
                assert!(work.is_none(), "{line}");
                continue;
            };

            let work = work.unwrap_or_else(|| panic!("{line}"));
            assert_eq!((work.cost, work.material.to_string().as_str()), (cost, material), "{line}");
            assert_eq!((work.stack.damage, past_work(&work.stack)), (wanted.damage, past_work(&wanted)), "{line}");
            assert_eq!(work.stack.display_name(), wanted.display_name(), "{line}");
            let sorted = |stack: &ItemStack| {
                let mut ret = enchantments_of(stack);
                ret.sort();
                ret
            };
            assert_eq!(sorted(&work.stack), sorted(&wanted), "{line}");
        }
    }
}
