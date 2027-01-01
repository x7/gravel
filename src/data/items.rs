use std::collections::HashMap;
use std::sync::LazyLock;

use super::{blocks, ids, known, table};
use crate::nbt::Tag;
use crate::version::{current, rules};

ids! { i16;
    FLINT_AND_STEEL = 259, APPLE = 260, BOW = 261, ARROW = 262, COAL = 263, DIAMOND = 264,
    IRON_INGOT = 265, GOLD_INGOT = 266, STONE_SWORD = 272, DIAMOND_SWORD = 276, GOLDEN_SWORD = 283, GOLDEN_HOE = 294, STICK = 280, BOWL = 281, MUSHROOM_STEW = 282, STRING = 287,
    FEATHER = 288, GUNPOWDER = 289, WHEAT_SEEDS = 295, WHEAT = 296, FLINT = 318, PORKCHOP = 319,
    COOKED_PORKCHOP = 320, PAINTING = 321, GOLDEN_APPLE = 322, SIGN = 323, WOODEN_DOOR = 324, BUCKET = 325,
    WATER_BUCKET = 326, LAVA_BUCKET = 327, MINECART = 328, IRON_DOOR = 330, REDSTONE = 331, SNOWBALL = 332,
    BOAT = 333, LEATHER = 334, MILK_BUCKET = 335, BRICK = 336, CLAY_BALL = 337, REEDS = 338,
    BOOK = 340, SLIME_BALL = 341, EGG = 344, FISHING_ROD = 346, GLOWSTONE_DUST = 348,
    FISH = 349, COOKED_FISH = 350, DYE = 351, BONE = 352, SUGAR = 353, CAKE = 354, BED = 355, REPEATER = 356,
    SHEARS = 359, MELON = 360, PUMPKIN_SEEDS = 361, MELON_SEEDS = 362, BEEF = 363,
    COOKED_BEEF = 364, CHICKEN = 365, COOKED_CHICKEN = 366, ROTTEN_FLESH = 367, ENDER_PEARL = 368,
    BLAZE_ROD = 369, GHAST_TEAR = 370, GOLD_NUGGET = 371, NETHER_WART = 372, POTION = 373, GLASS_BOTTLE = 374,
    SPIDER_EYE = 375, FERMENTED_SPIDER_EYE = 376, BLAZE_POWDER = 377, MAGMA_CREAM = 378, BREWING_STAND = 379,
    CAULDRON = 380, ENDER_EYE = 381, SPECKLED_MELON = 382, SPAWN_EGG = 383, EXPERIENCE_BOTTLE = 384,
    FIRE_CHARGE = 385, WRITABLE_BOOK = 386, WRITTEN_BOOK = 387, EMERALD = 388, ITEM_FRAME = 389,
    FLOWER_POT = 390, CARROT = 391, POTATO = 392, BAKED_POTATO = 393, POISONOUS_POTATO = 394,
    GOLDEN_CARROT = 396, SKULL = 397, ENCHANTED_BOOK = 403, COMPARATOR = 404,
    NETHER_BRICK = 405, QUARTZ = 406, PRISMARINE_CRYSTALS = 410, RABBIT = 411,
    COOKED_RABBIT = 412, RABBIT_FOOT = 414, ARMOR_STAND = 416, NAME_TAG = 421, MUTTON = 423,
    COOKED_MUTTON = 424, BANNER = 425, BREAD = 297, SADDLE = 329, CHEST_MINECART = 342,
    PAPER = 339, FURNACE_MINECART = 343, COMPASS = 345, CLOCK = 347, COOKIE = 357, FILLED_MAP = 358, MAP = 395,
    CARROT_ON_A_STICK = 398, NETHER_STAR = 399, PUMPKIN_PIE = 400, FIREWORKS = 401, FIREWORK_CHARGE = 402,
    TNT_MINECART = 407, HOPPER_MINECART = 408, PRISMARINE_SHARD = 409, RABBIT_HIDE = 415,
    IRON_HORSE_ARMOR = 417, GOLDEN_HORSE_ARMOR = 418, DIAMOND_HORSE_ARMOR = 419, LEAD = 420,
    COMMAND_BLOCK_MINECART = 422,
    IRON_SHOVEL = 256, IRON_PICKAXE = 257, IRON_AXE = 258, IRON_SWORD = 267, DIAMOND_SHOVEL = 277, DIAMOND_PICKAXE = 278, DIAMOND_AXE = 279, IRON_HOE = 292, DIAMOND_HOE = 293, LEATHER_HELMET = 298, LEATHER_CHESTPLATE = 299, LEATHER_LEGGINGS = 300, LEATHER_BOOTS = 301, CHAIN_HELMET = 302, CHAIN_CHESTPLATE = 303, CHAIN_LEGGINGS = 304, CHAIN_BOOTS = 305, IRON_HELMET = 306, GOLDEN_HELMET = 314, IRON_CHESTPLATE = 307, IRON_LEGGINGS = 308, IRON_BOOTS = 309, DIAMOND_HELMET = 310, DIAMOND_CHESTPLATE = 311, DIAMOND_LEGGINGS = 312, DIAMOND_BOOTS = 313,
}

pub const RECORDS: std::ops::RangeInclusive<i16> = 2256..=2267;

struct ItemInfo {
    name: String,
    stack: u8,
}

pub struct Food {
    pub points: i32,
    pub saturation: f32,
}

static ITEMS: LazyLock<HashMap<i16, ItemInfo>> = LazyLock::new(|| {
    let (blocks, items) = (table(|data| data.blocks), table(|data| data.items));
    known(&blocks)
        .chain(known(&items))
        .map(|entry| {
            let info = ItemInfo {
                name: entry["name"].as_str().unwrap().to_string(),
                stack: entry["stackSize"].as_u64().filter(|size| *size > 0).unwrap_or(64) as u8,
            };
            (entry["id"].as_i64().unwrap() as i16, info)
        })
        .collect()
});

static NAMES: LazyLock<HashMap<&'static str, i16>> = LazyLock::new(|| {
    let mut ret = HashMap::new();
    for (id, item) in ITEMS.iter() {
        let best = ret.entry(item.name.as_str()).or_insert(*id);
        *best = (*best).max(*id);
    }

    ret
});

static FOODS: LazyLock<HashMap<i16, Food>> = LazyLock::new(|| {
    let list = table(|data| data.foods);
    let own = current().data.own_foods;
    let entries = list.as_array().unwrap().iter();

    entries
        .map(|entry| {
            let food = Food {
                points: entry["foodPoints"].as_i64().unwrap() as i32,
                saturation: entry["saturation"].as_f64().unwrap() as f32,
            };
            (entry["id"].as_i64().unwrap() as i16, food)
        })
        .chain(own.iter().map(|(id, points, saturation)| {
            let food = Food {
                points: *points,
                saturation: *saturation,
            };
            (*id, food)
        }))
        .collect()
});

pub fn exists(id: i16) -> bool {
    ITEMS.contains_key(&id)
}

pub fn name(id: i16) -> &'static str {
    ITEMS.get(&id).map_or("air", |item| item.name.as_str())
}

pub fn all_names() -> impl Iterator<Item = &'static str> {
    NAMES.keys().copied()
}

pub fn find(name: &str) -> Option<i16> {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    if let Ok(id) = name.parse::<i16>() {
        return exists(id).then_some(id);
    }

    NAMES.get(name).copied()
}

pub fn to_saved(id: i16) -> Tag {
    match rules().numbered_saves {
        true => Tag::Short(id),
        false => Tag::String(format!("minecraft:{}", name(id))),
    }
}

pub fn block_to_saved(id: u16) -> Tag {
    match to_saved(id as i16) {
        Tag::Short(id) => Tag::Int(id as i32),
        name => name,
    }
}

pub fn from_saved(saved: &Tag) -> Option<i16> {
    match saved {
        Tag::String(name) => find(name),
        other => other.as_i64().map(|id| id as i16),
    }
}

pub fn stack_size(id: i16) -> u8 {
    let own = current().data.own_stacks.iter().find(|(known, _)| *known == id);

    match id {
        _ if own.is_some() => own.map_or(1, |(_, size)| *size),
        _ if current().data.never_stacked.contains(&id) => 1,
        _ if current().data.fully_stacked.contains(&id) => 64,
        SIGN | SNOWBALL | EGG | ENDER_PEARL | BUCKET | WRITTEN_BOOK | ARMOR_STAND | BANNER => 16,
        BOW => 1,
        _ if durability(id) > 0 => 1,
        _ => ITEMS.get(&id).map_or(64, |item| item.stack),
    }
}

pub fn food(id: i16) -> Option<&'static Food> {
    if id < 256 {
        return None;
    }

    FOODS.get(&id)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tier {
    Wood,
    Stone,
    Iron,
    Diamond,
    Gold,
}

impl Tier {
    pub fn speed(self) -> f32 {
        match self {
            Tier::Wood => 2.0,
            Tier::Stone => 4.0,
            Tier::Iron => 6.0,
            Tier::Diamond => 8.0,
            Tier::Gold => 12.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToolKind {
    Sword,
    Shovel,
    Pickaxe,
    Axe,
    Hoe,
}

pub fn tool(id: i16) -> Option<(ToolKind, Tier)> {
    use Tier::*;
    use ToolKind::*;

    let ret = match id {
        256 => (Shovel, Iron),
        257 => (Pickaxe, Iron),
        258 => (Axe, Iron),
        267 => (Sword, Iron),
        268 => (Sword, Wood),
        269 => (Shovel, Wood),
        270 => (Pickaxe, Wood),
        271 => (Axe, Wood),
        272 => (Sword, Stone),
        273 => (Shovel, Stone),
        274 => (Pickaxe, Stone),
        275 => (Axe, Stone),
        276 => (Sword, Diamond),
        277 => (Shovel, Diamond),
        278 => (Pickaxe, Diamond),
        279 => (Axe, Diamond),
        283 => (Sword, Gold),
        284 => (Shovel, Gold),
        285 => (Pickaxe, Gold),
        286 => (Axe, Gold),
        290 => (Hoe, Wood),
        291 => (Hoe, Stone),
        292 => (Hoe, Iron),
        293 => (Hoe, Diamond),
        294 => (Hoe, Gold),
        _ => return None,
    };

    Some(ret)
}

pub fn digs(id: i16) -> bool {
    tool(id).is_some_and(|(kind, _)| kind != ToolKind::Hoe)
}

pub fn is_drink(id: i16) -> bool {
    matches!(id, POTION | MILK_BUCKET) && !current().data.never_drunk.contains(&id)
}

pub fn is_sword(id: i16) -> bool {
    matches!(tool(id), Some((ToolKind::Sword, _)))
}

pub fn attack_damage(id: i16) -> f32 {
    let Some((kind, tier)) = tool(id) else {
        return 0.0;
    };

    let material = match tier {
        Tier::Wood | Tier::Gold => 0.0,
        Tier::Stone => 1.0,
        Tier::Iron => 2.0,
        Tier::Diamond => 3.0,
    };

    match kind {
        ToolKind::Sword => 4.0 + material * rules().fight.sword_step,
        ToolKind::Axe => 3.0 + material,
        ToolKind::Pickaxe => 2.0 + material,
        ToolKind::Shovel => 1.0 + material,
        ToolKind::Hoe => 0.0,
    }
}

#[derive(Clone, Copy)]
pub struct Armor {
    pub slot: usize,
    pub points: i32,
}

pub fn armor(id: i16) -> Option<Armor> {
    if !(298..=317).contains(&id) {
        return None;
    }

    let (material, slot) = ((id - 298) as usize / 4, (id - 298) as usize % 4);

    Some(Armor {
        slot,
        points: rules().fight.armor.points[material][slot],
    })
}

pub fn armor_slot(id: i16) -> Option<usize> {
    if matches!(id, SKULL | 86) {
        return Some(0);
    }

    armor(id).map(|armor| armor.slot)
}

pub fn durability(id: i16) -> i16 {
    if current().data.never_worn.contains(&id) {
        return 0;
    }

    if let Some((_, tier)) = tool(id) {
        return match tier {
            Tier::Wood => 59,
            Tier::Stone => 131,
            Tier::Iron => 250,
            Tier::Diamond => 1561,
            Tier::Gold => 32,
        };
    }

    if let Some(armor) = armor(id) {
        let factor = rules().fight.armor.life[(id - 298) as usize / 4];
        return [11, 16, 15, 13][armor.slot] * factor;
    }

    match id {
        BOW => 384,
        FISHING_ROD | FLINT_AND_STEEL => 64,
        SHEARS => 238,
        398 => 25,
        _ => 0,
    }
}

pub fn enchantability(id: i16) -> i32 {
    if let Some((_, tier)) = tool(id) {
        return match tier {
            Tier::Wood => 15,
            Tier::Stone => 5,
            Tier::Iron => 14,
            Tier::Diamond => 10,
            Tier::Gold => 22,
        };
    }

    match id {
        298..=301 => 15,
        302..=305 => 12,
        306..=309 => 9,
        310..=313 => 10,
        314..=317 => 25,
        BOOK => exists(ENCHANTED_BOOK) as i32,
        BOW | FISHING_ROD => 1,
        _ => 0,
    }
}

pub fn as_block(id: i16) -> Option<u16> {
    (id > 0 && id < 256 && blocks::exists(id as u16)).then_some(id as u16)
}
