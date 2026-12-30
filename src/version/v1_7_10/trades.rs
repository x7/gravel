use crate::data::{blocks, items};
use crate::game::trading::Deal::{self, *};

const WOOL: i16 = blocks::WOOL as i16;

const FARMER: &[(Deal, f32)] = &[
    (Buys(items::WHEAT, 18, 21), 0.9),
    (Buys(WOOL, 14, 21), 0.5),
    (Buys(items::CHICKEN, 14, 17), 0.5),
    (Buys(items::COOKED_FISH, 9, 12), 0.4),
    (Bundles(items::BREAD, 3, 4), 0.9),
    (Bundles(items::MELON, 5, 8), 0.3),
    (Bundles(items::APPLE, 5, 8), 0.3),
    (Bundles(items::COOKIE, 8, 10), 0.3),
    (Sells(items::SHEARS, 3, 3), 0.3),
    (Sells(items::FLINT_AND_STEEL, 3, 3), 0.3),
    (Bundles(items::COOKED_CHICKEN, 7, 8), 0.3),
    (Bundles(items::ARROW, 9, 12), 0.5),
    (Swaps(blocks::GRAVEL as i16, 10, items::FLINT, 4, 5), 0.5),
];

const LIBRARIAN: &[(Deal, f32)] = &[
    (Buys(items::PAPER, 24, 35), 0.8),
    (Buys(items::BOOK, 11, 12), 0.8),
    (Buys(items::WRITTEN_BOOK, 1, 1), 0.3),
    (Sells(blocks::BOOKSHELF as i16, 3, 3), 0.8),
    (Bundles(blocks::GLASS as i16, 4, 5), 0.2),
    (Sells(items::COMPASS, 10, 11), 0.2),
    (Sells(items::CLOCK, 10, 11), 0.2),
    (Book, 0.07),
];

const PRIEST: &[(Deal, f32)] = &[
    (Sells(items::ENDER_EYE, 7, 10), 0.3),
    (Bundles(items::EXPERIENCE_BOTTLE, 2, 4), 0.2),
    (Bundles(items::REDSTONE, 2, 4), 0.4),
    (Bundles(blocks::GLOWSTONE as i16, 2, 3), 0.3),
    (Improves(items::IRON_SWORD, 2, 4), 0.05),
    (Improves(items::DIAMOND_SWORD, 2, 4), 0.05),
    (Improves(items::IRON_CHESTPLATE, 2, 4), 0.05),
    (Improves(items::DIAMOND_CHESTPLATE, 2, 4), 0.05),
    (Improves(items::IRON_AXE, 2, 4), 0.05),
    (Improves(items::DIAMOND_AXE, 2, 4), 0.05),
    (Improves(items::IRON_PICKAXE, 2, 4), 0.05),
    (Improves(items::DIAMOND_PICKAXE, 2, 4), 0.05),
];

const SMITH: &[(Deal, f32)] = &[
    (Buys(items::COAL, 16, 23), 0.7),
    (Buys(items::IRON_INGOT, 8, 9), 0.5),
    (Buys(items::GOLD_INGOT, 8, 9), 0.5),
    (Buys(items::DIAMOND, 4, 5), 0.5),
    (Sells(items::IRON_SWORD, 7, 10), 0.5),
    (Sells(items::DIAMOND_SWORD, 12, 13), 0.5),
    (Sells(items::IRON_AXE, 6, 7), 0.3),
    (Sells(items::DIAMOND_AXE, 9, 11), 0.3),
    (Sells(items::IRON_PICKAXE, 7, 8), 0.5),
    (Sells(items::DIAMOND_PICKAXE, 10, 11), 0.5),
    (Sells(items::IRON_SHOVEL, 4, 5), 0.2),
    (Sells(items::DIAMOND_SHOVEL, 7, 7), 0.2),
    (Sells(items::IRON_HOE, 4, 5), 0.2),
    (Sells(items::DIAMOND_HOE, 7, 7), 0.2),
    (Sells(items::IRON_BOOTS, 4, 5), 0.2),
    (Sells(items::DIAMOND_BOOTS, 7, 7), 0.2),
    (Sells(items::IRON_HELMET, 4, 5), 0.2),
    (Sells(items::DIAMOND_HELMET, 7, 7), 0.2),
    (Sells(items::IRON_CHESTPLATE, 10, 13), 0.2),
    (Sells(items::DIAMOND_CHESTPLATE, 16, 18), 0.2),
    (Sells(items::IRON_LEGGINGS, 8, 9), 0.2),
    (Sells(items::DIAMOND_LEGGINGS, 11, 13), 0.2),
    (Sells(items::CHAIN_BOOTS, 5, 6), 0.1),
    (Sells(items::CHAIN_HELMET, 5, 6), 0.1),
    (Sells(items::CHAIN_CHESTPLATE, 11, 14), 0.1),
    (Sells(items::CHAIN_LEGGINGS, 9, 10), 0.1),
];

const BUTCHER: &[(Deal, f32)] = &[
    (Buys(items::COAL, 16, 23), 0.7),
    (Buys(items::PORKCHOP, 14, 17), 0.5),
    (Buys(items::BEEF, 14, 17), 0.5),
    (Sells(items::SADDLE, 6, 7), 0.1),
    (Sells(items::LEATHER_CHESTPLATE, 4, 4), 0.3),
    (Sells(items::LEATHER_BOOTS, 2, 3), 0.3),
    (Sells(items::LEATHER_HELMET, 2, 3), 0.3),
    (Sells(items::LEATHER_LEGGINGS, 2, 3), 0.3),
    (Bundles(items::COOKED_PORKCHOP, 6, 7), 0.3),
    (Bundles(items::COOKED_BEEF, 6, 7), 0.3),
];

pub static JOBS: [&[(Deal, f32)]; 5] = [FARMER, LIBRARIAN, PRIEST, SMITH, BUTCHER];
