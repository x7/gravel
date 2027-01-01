use crate::data::items;
use crate::game::enchanting::enchanted;
use crate::item::{ItemStack, Slot};
use crate::random::Dice;
use crate::world::generator::structures::loot::plain_book;

const TRIES: usize = 8;
const COCOA: i16 = 3;

pub fn stock_dungeon(slots: &mut [Slot], random: &mut dyn Dice) {
    for _ in 0..TRIES {
        if let Some(found) = find(random) {
            slots[random.below(slots.len() as i32) as usize] = Some(found);
        }
    }
}

fn find(random: &mut dyn Dice) -> Option<ItemStack> {
    let kind = random.below(11 + items::exists(items::ENCHANTED_BOOK) as i32);
    let odds = match kind {
        7 => 100,
        8 => 2,
        9 => 10,
        _ => 1,
    };
    let missing = kind == 10 && !items::exists(items::COOKIE);
    if missing || odds > 1 && random.below(odds) != 0 {
        return None;
    }

    let (id, most, damage) = match kind {
        0 => (items::SADDLE, 1, 0),
        1 => (items::IRON_INGOT, 4, 0),
        2 => (items::BREAD, 1, 0),
        3 => (items::WHEAT, 4, 0),
        4 => (items::GUNPOWDER, 4, 0),
        5 => (items::STRING, 4, 0),
        6 => (items::BUCKET, 1, 0),
        7 => (items::GOLDEN_APPLE, 1, 0),
        8 => (items::REDSTONE, 4, 0),
        9 => (2256 + random.below(2) as i16, 1, 0),
        10 => (items::DYE, 1, COCOA),
        _ => return Some(enchanted(&ItemStack::new(items::BOOK, 1, 0), &plain_book(random))),
    };
    let count = match most {
        1 => 1,
        _ => random.below(most) + 1,
    };

    Some(ItemStack::new(id, count as u8, damage))
}
