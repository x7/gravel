pub mod incoming;
pub mod wire;

use super::{
    Aimed, Archery, Basics, Data, Ground, LeafMark, Missing, MobLoot, Rules, Version, Wild, b1_8, with, without,
};
use crate::data::blocks::STONE_SLAB;
use crate::data::items;
use crate::game::fight::{Fight, Strike};
use crate::game::herds::{Fauna, Herd, herd};
use crate::game::mob::MobKind;
use crate::random::Random;
use crate::world::generator::biome::{self, shape};

const FEW: [i32; 2] = [4, 4];
const FEATHERS: MobLoot = &[(items::FEATHER, 0, 2)];
const SIZES: usize = b1_8::RULES.wild.own_sizes.len() + 1;
const DROPS: usize = b1_8::RULES.wild.own_drops.len() + 3;
const MOBS: usize = b1_8::RULES.missing_mobs.len() + 3;
const BRICK: i16 = 4;
const STONE_BRICK: i16 = 5;
const NEWER_SLABS: [(i16, i16); 2] = [(STONE_SLAB as i16, BRICK), (STONE_SLAB as i16, STONE_BRICK)];
const UNKNOWN_RECIPES: usize = b1_8::DATA.unknown_recipes.len() + NEWER_SLABS.len();
const OWN_RECIPES: usize = b1_8::DATA.own_recipes.len() - NEWER_SLABS.len();
const SINGLE: usize = b1_8::DATA.never_stacked.len() + 9;

pub const fn prowler(kind: MobKind) -> Herd {
    herd(kind, 10, FEW)
}

fn strike(strike: &Strike, random: &mut Random) -> (f32, f32) {
    let (damage, extra) = b1_8::strike(strike, random);

    (damage + 1.0, extra)
}

pub const RULES: Rules = Rules {
    missing_commands: Missing {
        names: &["gamemode", "defaultgamemode", "xp", "effect", "enchant"],
        newer: Some(&b1_8::RULES.missing_commands),
    },
    last_effect: 0,
    leaf_mark: Some(LeafMark { mask: 8, sign: 8 }),
    basics: Basics {
        hunger: false,
        experience: false,
        creative: false,
        bows_draw: false,
        answers_keep_alive: false,
        chests_turn: false,
        fences_hold_plates: false,
        placed_leaves: |kind| kind | 8,
        bare_fences: false,
        woolly_webs: false,
        digging_lights_tnt: false,
        dust_ignores_repeaters: false,
        cake: 3,
        arrow_damage: Some(4),
        people_land_on_leaves: true,
    },
    ground: Ground {
        climatic: true,
        own_shapes: &[
            (biome::TAIGA, shape(0.1, 0.4, 0.0)),
            (biome::TUNDRA, shape(0.1, 0.3, 0.0)),
        ],
        ..b1_8::RULES.ground
    },
    wild: Wild {
        fauna: Fauna {
            monsters: &[
                prowler(MobKind::Spider),
                prowler(MobKind::Zombie),
                prowler(MobKind::Skeleton),
                prowler(MobKind::Creeper),
                prowler(MobKind::Slime),
            ],
            animals_everywhere: true,
            ..b1_8::RULES.wild.fauna
        },
        own_sizes: &with::<_, SIZES>(b1_8::RULES.wild.own_sizes, &[(MobKind::Chicken, (0.3, 0.4))]),
        own_drops: &with::<_, DROPS>(
            b1_8::RULES.wild.own_drops,
            &[
                (MobKind::Zombie, FEATHERS),
                (MobKind::Chicken, FEATHERS),
                (MobKind::Cow, &[(items::LEATHER, 0, 2)]),
            ],
        ),
        vanishing: &[
            MobKind::Pig,
            MobKind::Cow,
            MobKind::Sheep,
            MobKind::Chicken,
            MobKind::Wolf,
        ],
        steady_archers: true,
        archery: Archery {
            aims_at: Aimed::Eyes(0.2),
            arrow_fall: 0.03,
            ..b1_8::RULES.wild.archery
        },
        ..b1_8::RULES.wild
    },
    fight: Fight {
        criticals: false,
        strike,
        ..b1_8::RULES.fight
    },
    missing_mobs: &with::<_, MOBS>(
        b1_8::RULES.missing_mobs,
        &[MobKind::CaveSpider, MobKind::Enderman, MobKind::Silverfish],
    ),
    ..b1_8::RULES
};

pub const DATA: Data = Data {
    unknown_ids: &[97..=199, 360..=1000, 2258..=2267],
    own_foods: &[
        (items::APPLE, 4, 0.0),
        (items::MUSHROOM_STEW, 10, 0.0),
        (items::BREAD, 5, 0.0),
        (items::PORKCHOP, 3, 0.0),
        (items::COOKED_PORKCHOP, 8, 0.0),
        (items::GOLDEN_APPLE, 42, 0.0),
        (items::FISH, 2, 0.0),
        (items::COOKED_FISH, 5, 0.0),
        (items::COOKIE, 1, 0.0),
    ],
    never_stacked: &with::<_, SINGLE>(
        b1_8::DATA.never_stacked,
        &[
            items::APPLE,
            items::MUSHROOM_STEW,
            items::BREAD,
            items::PORKCHOP,
            items::COOKED_PORKCHOP,
            items::GOLDEN_APPLE,
            items::FISH,
            items::COOKED_FISH,
            items::SADDLE,
        ],
    ),
    own_stacks: &[(items::COOKIE, 8)],
    unknown_recipes: &with::<_, UNKNOWN_RECIPES>(b1_8::DATA.unknown_recipes, &NEWER_SLABS),
    own_recipes: &without::<OWN_RECIPES>(b1_8::DATA.own_recipes, &NEWER_SLABS),
    ..b1_8::DATA
};

pub static VERSION: Version = Version {
    name: "b1.7.3",
    also: &[
        "b1.7",
        "b1.7_01",
        "b1.7.2",
        "beta 1.7.3",
        "beta 1.7.2",
        "beta 1.7_01",
        "beta 1.7",
    ],
    protocol: 14,
    api: "b1.7.3",
    wire: &wire::Packets,
    data: DATA,
    rules: RULES,
};
