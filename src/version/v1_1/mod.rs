pub mod incoming;
pub mod wire;

use super::v1_2_3::{self, SANDSTONE, SAWN_LOG};
use super::v1_2_5::{BOOK, PLANKS, SIGN, STAIRS};
use super::v1_3_2::{BUTTON, MAP};
use super::v1_4_2::{CHEST, WHOLE};
use super::v1_4_5::NETHER_BRICK_SLAB;
use super::v1_7_10::{CAKE, CRACKED_BRICKS};
use super::{Archery, Data, Ground, Olden, OwnBoxes, OwnRecipe, Rules, Saves, Version, Wild, with};
use crate::data::{blocks, items};
use crate::game::mob::MobKind;

pub const SLAB: i16 = blocks::STONE_SLAB as i16;

pub const RULES: Rules = Rules {
    ground: Ground {
        jungles: false,
        taigas_freeze: true,
        lakes_reach_bedrock: true,
        warmth_blends: true,
        mines_bridge_gaps: false,
        wells: false,
        shade_deepens: true,
        ..v1_2_3::RULES.ground
    },
    olden: Olden {
        fires_ignore_climate: true,
        mirrored_doors_stand_open: true,
        steps_never_flip: true,
        tall_grass_stays: true,
        mushrooms_sprout_in_light: true,
        plain_blocks: &[blocks::PLANKS, blocks::SANDSTONE, blocks::MONSTER_EGG],
        snowmen_never_melt: true,
        ..v1_2_3::RULES.olden
    },
    wild: Wild {
        archery: Archery {
            shoots_from_ahead: false,
            ..v1_2_3::RULES.wild.archery
        },
        rare: &[],
        simple_minded: &[
            MobKind::Creeper,
            MobKind::Skeleton,
            MobKind::Spider,
            MobKind::Zombie,
            MobKind::PigZombie,
            MobKind::Enderman,
            MobKind::CaveSpider,
            MobKind::Silverfish,
            MobKind::Blaze,
            MobKind::Wolf,
            MobKind::SnowMan,
        ],
        own_sizes: &with::<_, 9>(v1_2_3::RULES.wild.own_sizes, &[(MobKind::Wolf, (0.8, 0.8))]),
        mobs_ignore_villages: true,
        simple_paths: true,
        wolves_never_mate: true,
        ..v1_2_3::RULES.wild
    },
    saves: Saves::Columns,
    build_height: 128,
    missing_mobs: &[
        MobKind::Rabbit,
        MobKind::Endermite,
        MobKind::Guardian,
        MobKind::Horse,
        MobKind::Bat,
        MobKind::Witch,
        MobKind::Wither,
        MobKind::Ocelot,
        MobKind::IronGolem,
    ],
    ..v1_2_3::RULES
};

pub const fn ladder(count: u8) -> OwnRecipe {
    OwnRecipe {
        width: 3,
        parts: &[
            items::STICK,
            0,
            items::STICK,
            items::STICK,
            items::STICK,
            items::STICK,
            items::STICK,
            0,
            items::STICK,
        ],
        result: (blocks::LADDER as i16, count, 0),
    }
}

pub const fn slab(source: &'static [i16; 3], damage: i16) -> OwnRecipe {
    OwnRecipe {
        width: 3,
        parts: source,
        result: (SLAB, 3, damage),
    }
}

const HALF: &[[f64; 6]] = &[[0.0, 0.0, 0.0, 1.0, 0.5, 1.0]];
const SNOW: OwnBoxes = (blocks::SNOW_LAYER, &[&[], &[], &[], HALF, HALF, HALF, HALF, HALF]);

pub const DATA: Data = Data {
    own_titles: &[
        ("container.chest", "Chest"),
        ("container.chestDouble", "Large chest"),
        ("container.minecart", "Minecart"),
        ("container.crafting", "Crafting"),
        ("container.furnace", "Furnace"),
        ("container.dispenser", "Trap"),
        ("container.enchant", "Enchant"),
        ("container.brewing", "Brewing Stand"),
    ],
    unknown_ids: &[123..=199, 384..=1000, 2267..=2267],
    own_recipes: &[
        BUTTON,
        MAP,
        BOOK,
        SIGN,
        STAIRS,
        SAWN_LOG,
        ladder(2),
        slab(&[blocks::STONE as i16; 3], 0),
        slab(&[SANDSTONE; 3], 1),
        slab(&[PLANKS; 3], 2),
        slab(&[blocks::COBBLESTONE as i16; 3], 3),
        slab(&[blocks::BRICK_BLOCK as i16; 3], 4),
        slab(&[blocks::STONE_BRICK as i16; 3], 5),
    ],
    unknown_recipes: &[
        CRACKED_BRICKS,
        (blocks::STONE_BUTTON as i16, 0),
        (blocks::SNOW_LAYER as i16, 0),
        (blocks::LADDER as i16, 0),
        (SLAB, 0),
        (SLAB, 1),
        (SLAB, 3),
        (SLAB, 4),
        (SLAB, 5),
        (SLAB, NETHER_BRICK_SLAB),
        (items::GOLDEN_APPLE, 1),
        (items::BOOK, 0),
        (items::SIGN, 0),
        (PLANKS, 0),
        (PLANKS, 1),
        (PLANKS, 2),
        (PLANKS, 3),
        (SANDSTONE, 1),
        (SANDSTONE, 2),
    ],
    never_stacked: &[items::FILLED_MAP, items::SIGN, items::BUCKET, items::SPAWN_EGG],
    own_boxes: &[
        CAKE,
        CHEST,
        SNOW,
        (blocks::LADDER, &[]),
        (blocks::PISTON, WHOLE),
        (blocks::STICKY_PISTON, WHOLE),
        (blocks::DRAGON_EGG, WHOLE),
    ],
    ..v1_2_3::DATA
};

pub static VERSION: Version = Version {
    name: "1.1",
    also: &[],
    protocol: 23,
    api: "1.1",
    wire: &wire::Packets,
    data: DATA,
    rules: RULES,
};
