pub mod incoming;
pub mod wire;

use super::v1_3_2::swords_cut_all;
use super::{Data, Ground, Handling, Olden, OwnRecipe, Pace, Rooms, Rules, Version, Wild, v1_0, with};
use crate::data::blocks::{self, BlockState};
use crate::data::items::{self, ToolKind};
use crate::game::fight::{Armor, Fight, Strike};
use crate::game::herds::{Fauna, PROWLERS, herd};
use crate::game::mob::MobKind;
use crate::item::Slot;
use crate::random::JavaRandom;
use crate::random::Random;
use crate::world::generator::biome::{self, shape};
use crate::world::generator::structures::keep;

const FEW: [i32; 2] = [4, 4];
const SAME_ARMOR: [i32; 4] = [3, 8, 6, 3];
const BROWN: i16 = blocks::BROWN_MUSHROOM as i16;
const RED: i16 = blocks::RED_MUSHROOM as i16;
const NEVER: usize = v1_0::RULES.rooms.never_in_chests.len() + 1;
const OWN_RECIPES: usize = v1_0::DATA.own_recipes.len() + 2;
const UNKNOWN_RECIPES: usize = v1_0::DATA.unknown_recipes.len() + 2;

fn shelter(points: i32, worn: &[Slot]) -> i32 {
    let lives = worn.iter().flatten().map(|stack| (items::durability(stack.id) as i32, stack.damage as i32));
    let (whole, used) = lives.fold((0, 0), |sum, (life, damage)| (sum.0 + life, sum.1 + damage));
    if points == 0 || whole == 0 {
        return 0;
    }

    (points - 1) * (whole - used) / whole + 1
}

pub fn strike(strike: &Strike, random: &mut Random) -> (f32, f32) {
    let calm = Strike {
        critical: false,
        ..*strike
    };
    let (damage, extra) = (v1_0::RULES.fight.strike)(&calm, random);

    match strike.critical {
        true => ((damage * 1.5).floor() + 1.0, extra),
        false => (damage, extra),
    }
}

pub const RULES: Rules = Rules {
    handling: Handling {
        repair_bonus: None,
        ..v1_0::RULES.handling
    },
    level_cost: |level| 10 * (level + 1),
    ground: Ground {
        own_shapes: &[
            (biome::OCEAN, shape(-1.0, 0.5, 0.5)),
            (biome::EXTREME_HILLS, shape(0.2, 1.8, 0.2)),
            (biome::TAIGA, shape(0.1, 0.4, 0.3)),
        ],
        has_cold_zones: false,
        fortresses: false,
        second_flower: BlockState::new(blocks::YELLOW_FLOWER, 0),
        starts_mine: |random| random.below(80) == 0,
        ..v1_0::RULES.ground
    },
    rooms: Rooms {
        deepest_mine: 10,
        crossings_turn: false,
        fourth_way: JavaRandom::bool,
        keep_choices: keep::EARLY_CHOICES,
        never_in_chests: &with::<_, NEVER>(v1_0::RULES.rooms.never_in_chests, &[items::PUMPKIN_SEEDS]),
        ..v1_0::RULES.rooms
    },
    olden: Olden {
        hasty_blocks: &[
            blocks::CACTUS,
            blocks::REEDS,
            blocks::LEAVES,
            blocks::VINE,
            blocks::LIT_REDSTONE_ORE,
            blocks::LAVA,
            blocks::FLOWING_LAVA,
            blocks::ICE,
            blocks::SNOW,
            blocks::SNOW_LAYER,
        ],
        growth_radius: 9,
        early_fences: true,
        beds_bring_nightmares: true,
        deaths_go_unsaid: true,
        ..v1_0::RULES.olden
    },
    pace: Pace {
        mob_range: 160.0,
        vehicles: (160.0, 5),
        ..v1_0::RULES.pace
    },
    wild: Wild {
        fauna: Fauna {
            monsters: &[
                PROWLERS[0],
                PROWLERS[1],
                PROWLERS[2],
                PROWLERS[3],
                PROWLERS[4],
                herd(MobKind::Enderman, 20, FEW),
            ],
            nether: &[herd(MobKind::Ghast, 10, FEW), herd(MobKind::PigZombie, 10, FEW)],
            slime_ceiling: 16,
            reach: 8,
            ..v1_0::RULES.wild.fauna
        },
        never_breeds: true,
        own_health: &[
            (MobKind::Spider, 20.0),
            (MobKind::CaveSpider, 20.0),
            (MobKind::Enderman, 20.0),
            (MobKind::Silverfish, 20.0),
            (MobKind::Giant, 200.0),
            (MobKind::Sheep, 10.0),
        ],
        bites: &[
            (MobKind::Wolf, 2.0),
            (MobKind::Zombie, 5.0),
            (MobKind::PigZombie, 5.0),
            (MobKind::Enderman, 5.0),
            (MobKind::Silverfish, 0.0),
        ],
        own_drops: &[(MobKind::PigZombie, &[(items::COOKED_PORKCHOP, 0, 2)])],
        mobs_wear_nothing: true,
        strolls_every: 60,
        endermen_take: &[
            1, 2, 3, 4, 5, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 24, 35, 37, 38, 39, 40, 41, 42, 45, 46, 47, 48,
            56, 57, 58, 73, 74, 79, 81, 82, 86, 87, 88, 89, 91, 98, 99, 100, 103,
        ],
        endermen_burn: true,
        endermen_dodge: false,
        boats_survive_crashes: true,
        vanishing: &[MobKind::Wolf],
        slimes_like_peace: true,
        ..v1_0::RULES.wild
    },
    fight: Fight {
        armor: Armor {
            points: [SAME_ARMOR; 5],
            life: [3, 6, 12, 24, 6],
            shelter,
            wear: |damage| damage as i16,
        },
        sword_step: 2.0,
        leaps_are_critical: true,
        strike,
        sprint_push: 1.0,
        easy: |damage| (damage / 3.0).floor() + 1.0,
        ..v1_0::RULES.fight
    },
    missing_mobs: &with::<_, 15>(
        v1_0::RULES.missing_mobs,
        &[
            MobKind::Blaze,
            MobKind::MagmaCube,
            MobKind::Mooshroom,
            MobKind::SnowMan,
            MobKind::Villager,
            MobKind::Dragon,
        ],
    ),
    ..v1_0::RULES
};

fn dig_speed(kind: ToolKind, block: u16, speed: f32) -> Option<f32> {
    let fits = match kind {
        ToolKind::Axe => matches!(block, 5 | 17 | 47 | 54),
        ToolKind::Shovel => matches!(block, 2 | 3 | 12 | 13 | 60 | 78 | 80 | 82),
        ToolKind::Pickaxe => {
            matches!(block, 1 | 4 | 14..=16 | 21 | 22 | 24 | 41..=44 | 48 | 56 | 57 | 79 | 87)
        }
        ToolKind::Sword => return swords_cut_all(kind, block, speed),
        ToolKind::Hoe => return None,
    };

    Some([1.0, speed][fits as usize])
}

fn own_drops(state: BlockState) -> Option<(i16, u8, u8)> {
    let id = match state.id() {
        blocks::BOOKSHELF => return Some((items::BOOK, 0, 0)),
        blocks::OAK_STAIRS => blocks::PLANKS,
        blocks::STONE_STAIRS => blocks::COBBLESTONE,
        blocks::BRICK_STAIRS => blocks::BRICK_BLOCK,
        blocks::STONE_BRICK_STAIRS => return Some((blocks::STONE_BRICK as i16, 1, state.meta())),
        blocks::GLASS_PANE => blocks::GLASS_PANE,
        _ => return None,
    };

    Some((id as i16, 1, 0))
}

const fn stew(parts: &'static [i16; 3]) -> OwnRecipe {
    OwnRecipe {
        width: 1,
        parts,
        result: (items::MUSHROOM_STEW, 1, 0),
    }
}

pub const DATA: Data = Data {
    unknown_ids: &[110..=199, 369..=1000, 2258..=2267],
    own_hardness: &[(blocks::OBSIDIAN, 10.0)],
    needs_pickaxe: &[blocks::GLOWSTONE],
    own_speeds: dig_speed,
    own_drops,
    fully_stacked: &[items::ENDER_PEARL],
    never_drunk: &[items::MILK_BUCKET],
    never_worn: &[items::BOW],
    never_smelted: &[blocks::COAL_ORE, blocks::LAPIS_ORE, blocks::REDSTONE_ORE],
    own_recipes: &with::<_, OWN_RECIPES>(
        v1_0::DATA.own_recipes,
        &[stew(&[BROWN, RED, items::BOWL]), stew(&[RED, BROWN, items::BOWL])],
    ),
    unknown_recipes: &with::<_, UNKNOWN_RECIPES>(
        v1_0::DATA.unknown_recipes,
        &[(items::MUSHROOM_STEW, 0), (items::PUMPKIN_SEEDS, 0)],
    ),
    ..v1_0::DATA
};

pub static VERSION: Version = Version {
    name: "b1.8.1",
    also: &["b1.8", "beta 1.8.1", "beta 1.8"],
    protocol: 17,
    api: "b1.8.1",
    wire: &wire::Packets,
    data: DATA,
    rules: RULES,
};
