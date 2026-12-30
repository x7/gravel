use crate::data::items;
use crate::world::generator::structures::loot::{Entry, Loot, table};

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
    (2256, 1, 1, 10),
    (2257, 1, 1, 10),
    (items::NAME_TAG, 1, 1, 10),
    (418, 1, 1, 2),
    (417, 1, 1, 5),
    (419, 1, 1, 1),
    (items::ENCHANTED_BOOK, 1, 1, 1),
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
];

pub fn loot(kind: Loot) -> &'static [Entry] {
    match kind {
        Loot::Dungeon => DUNGEON,
        Loot::Fortress => FORTRESS,
        _ => table(kind),
    }
}
