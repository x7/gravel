use crate::data::{blocks, enchantments, items};
use crate::game::enchanting::{choose, enchanted};
use crate::item::{ItemStack, Slot};
use crate::random::Dice;
use crate::version::rules;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Loot {
    Dungeon,
    Mineshaft,
    Smithy,
    Temple,
    Arrows,
    Corridor,
    Crossing,
    Library,
    Fortress,
}

pub type Entry = (i16, i32, i32, i32);

const DUNGEON: &[Entry] = &[
    (items::SADDLE, 1, 1, 10),
    (items::IRON_INGOT, 1, 4, 10),
    (items::BREAD, 1, 1, 10),
    (items::WHEAT, 1, 4, 10),
    (items::GUNPOWDER, 1, 4, 10),
    (items::STRING, 1, 4, 10),
    (items::BUCKET, 1, 1, 10),
    (items::GOLDEN_APPLE, 1, 1, 1),
    (items::REDSTONE, 1, 4, 10),
    (2256, 1, 1, 4),
    (2257, 1, 1, 4),
    (items::NAME_TAG, 1, 1, 10),
    (418, 1, 1, 2),
    (417, 1, 1, 5),
    (419, 1, 1, 1),
    (items::ENCHANTED_BOOK, 1, 1, 1),
];

const MINESHAFT: &[Entry] = &[
    (items::IRON_INGOT, 1, 5, 10),
    (items::GOLD_INGOT, 1, 3, 5),
    (items::REDSTONE, 4, 9, 5),
    (items::DYE, 4, 9, 5),
    (items::DIAMOND, 1, 2, 3),
    (items::COAL, 3, 8, 10),
    (items::BREAD, 1, 3, 15),
    (257, 1, 1, 1),
    (blocks::RAIL as i16, 4, 8, 1),
    (362, 2, 4, 10),
    (361, 2, 4, 10),
    (items::SADDLE, 1, 1, 3),
    (417, 1, 1, 1),
    (items::ENCHANTED_BOOK, 1, 1, 1),
];

const SMITHY: &[Entry] = &[
    (items::DIAMOND, 1, 3, 3),
    (items::IRON_INGOT, 1, 5, 10),
    (items::GOLD_INGOT, 1, 3, 5),
    (items::BREAD, 1, 3, 15),
    (items::APPLE, 1, 3, 15),
    (257, 1, 1, 5),
    (267, 1, 1, 5),
    (307, 1, 1, 5),
    (306, 1, 1, 5),
    (308, 1, 1, 5),
    (309, 1, 1, 5),
    (blocks::OBSIDIAN as i16, 3, 7, 5),
    (blocks::SAPLING as i16, 3, 7, 5),
    (items::SADDLE, 1, 1, 3),
    (417, 1, 1, 1),
    (418, 1, 1, 1),
    (419, 1, 1, 1),
];

const TEMPLE: &[Entry] = &[
    (items::DIAMOND, 1, 3, 3),
    (items::IRON_INGOT, 1, 5, 10),
    (items::GOLD_INGOT, 2, 7, 15),
    (items::EMERALD, 1, 3, 2),
    (items::BONE, 4, 6, 20),
    (items::ROTTEN_FLESH, 3, 7, 16),
    (items::SADDLE, 1, 1, 3),
    (417, 1, 1, 1),
    (418, 1, 1, 1),
    (419, 1, 1, 1),
    (items::ENCHANTED_BOOK, 1, 1, 1),
];

const CORRIDOR: &[Entry] = &[
    (items::ENDER_PEARL, 1, 1, 10),
    (items::DIAMOND, 1, 3, 3),
    (items::IRON_INGOT, 1, 5, 10),
    (items::GOLD_INGOT, 1, 3, 5),
    (items::REDSTONE, 4, 9, 5),
    (items::BREAD, 1, 3, 15),
    (items::APPLE, 1, 3, 15),
    (257, 1, 1, 5),
    (267, 1, 1, 5),
    (307, 1, 1, 5),
    (306, 1, 1, 5),
    (308, 1, 1, 5),
    (309, 1, 1, 5),
    (items::GOLDEN_APPLE, 1, 1, 1),
    (items::SADDLE, 1, 1, 1),
    (417, 1, 1, 1),
    (418, 1, 1, 1),
    (419, 1, 1, 1),
    (items::ENCHANTED_BOOK, 1, 1, 1),
];

const CROSSING: &[Entry] = &[
    (items::IRON_INGOT, 1, 5, 10),
    (items::GOLD_INGOT, 1, 3, 5),
    (items::REDSTONE, 4, 9, 5),
    (items::COAL, 3, 8, 10),
    (items::BREAD, 1, 3, 15),
    (items::APPLE, 1, 3, 15),
    (257, 1, 1, 1),
    (items::ENCHANTED_BOOK, 1, 1, 1),
];

const LIBRARY: &[Entry] = &[
    (items::BOOK, 1, 3, 20),
    (items::PAPER, 2, 7, 20),
    (items::MAP, 1, 1, 1),
    (items::COMPASS, 1, 1, 1),
    (items::ENCHANTED_BOOK, 1, 5, 2),
];

const FORTRESS: &[Entry] = &[
    (items::DIAMOND, 1, 3, 5),
    (items::IRON_INGOT, 1, 5, 5),
    (items::GOLD_INGOT, 1, 3, 15),
    (items::GOLDEN_SWORD, 1, 1, 5),
    (315, 1, 1, 5),
    (259, 1, 1, 5),
    (items::NETHER_WART, 3, 7, 5),
    (items::SADDLE, 1, 1, 10),
    (418, 1, 1, 8),
    (417, 1, 1, 5),
    (419, 1, 1, 3),
    (blocks::OBSIDIAN as i16, 2, 4, 2),
];

pub fn table(loot: Loot) -> &'static [Entry] {
    match loot {
        Loot::Dungeon => DUNGEON,
        Loot::Mineshaft => MINESHAFT,
        Loot::Smithy => SMITHY,
        Loot::Temple => TEMPLE,
        Loot::Arrows => &[(items::ARROW, 2, 7, 30)],
        Loot::Corridor => CORRIDOR,
        Loot::Crossing => CROSSING,
        Loot::Library => LIBRARY,
        Loot::Fortress => FORTRESS,
    }
}

fn pull(list: &[Entry], random: &mut dyn Dice) -> (i16, i32) {
    let mut pick = random.below(list.iter().map(|entry| entry.3).sum());
    let chosen = list.iter().find(|entry| {
        pick -= entry.3;
        pick < 0
    });
    let (id, low, high, _) = *chosen.unwrap();

    (id, random.between(low, high))
}

pub struct Order {
    list: Vec<Entry>,
    book: Option<ItemStack>,
    count: i32,
}

pub fn stock_dungeon(slots: &mut [Slot], random: &mut dyn Dice) {
    Order::roll(Loot::Dungeon, 8, 0, random).stock(slots, random);
}

pub fn rich_book(random: &mut dyn Dice) -> Vec<(i16, i16)> {
    choose(random, items::BOOK, 30)
}

pub fn plain_book(random: &mut dyn Dice) -> Vec<(i16, i16)> {
    let list = enchantments::all();
    let found = &list[random.below(list.len() as i32) as usize];
    let extra = match found.max_level {
        1 => 0,
        max => random.below(max as i32),
    };

    vec![(found.id, 1 + extra as i16)]
}

fn drawn_map(entry: &Entry) -> Entry {
    match entry.0 {
        items::MAP if !items::exists(items::MAP) => (items::FILLED_MAP, entry.1, entry.2, entry.3),
        _ => *entry,
    }
}

impl Order {
    pub fn roll(loot: Loot, low: i32, range: i32, random: &mut dyn Dice) -> Self {
        let rooms = &rules().rooms;
        let fits = |entry: &Entry| items::exists(entry.0) && !rooms.never_in_chests.contains(&entry.0);
        let list: Vec<Entry> = (rooms.loot)(loot).iter().map(drawn_map).filter(fits).collect();
        let has_book = list.iter().any(|entry| entry.0 == items::ENCHANTED_BOOK);
        let blank = ItemStack::new(items::BOOK, 1, 0);
        let book = has_book.then(|| enchanted(&blank, &(rooms.enchant_book)(random)));
        let extra = match range {
            0 => 0,
            _ => random.below(range),
        };

        Order {
            list,
            book,
            count: low + extra,
        }
    }

    pub fn stock(&self, slots: &mut [Slot], random: &mut dyn Dice) {
        for _ in 0..self.count {
            let (id, count) = pull(&self.list, random);
            let damage = [0, 4][(id == items::DYE) as usize];
            let stack = match &self.book {
                Some(book) if id == items::ENCHANTED_BOOK => book.clone(),
                _ => ItemStack::new(id, count as u8, damage),
            };
            let piles = [1, count][(stack.max_stack() == 1) as usize];
            for _ in 0..piles {
                slots[random.below(slots.len() as i32) as usize] = Some(stack.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::random::Random;

    #[test]
    fn chests_are_never_empty_and_hold_known_items() {
        let mut random = Random::new(5);
        let all = [
            Loot::Dungeon,
            Loot::Mineshaft,
            Loot::Smithy,
            Loot::Temple,
            Loot::Arrows,
            Loot::Corridor,
            Loot::Crossing,
            Loot::Library,
            Loot::Fortress,
        ];
        for loot in all {
            let mut slots: Vec<Slot> = vec![None; 27];
            Order::roll(loot, 2, 5, &mut random).stock(&mut slots, &mut random);
            let found: Vec<&ItemStack> = slots.iter().flatten().collect();
            assert!(!found.is_empty() && found.iter().all(|stack| items::exists(stack.id)), "{loot:?}");
        }
    }
}
