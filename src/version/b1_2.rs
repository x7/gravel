use super::v1_1::{SLAB, slab};
use super::{Data, Ground, OwnRecipe, Pace, Raw, Rules, Saves, Version, Wild, b1_3, b1_4, b1_7, with, without};
use crate::data::blocks;
use crate::data::items::ToolKind;
use crate::game::herds::Fauna;
use crate::game::mob::MobKind;

const STONE: i16 = blocks::STONE as i16;
const PLANKS: i16 = blocks::PLANKS as i16;
const COBBLE: i16 = blocks::COBBLESTONE as i16;
const KEPT: usize = b1_3::DATA.own_recipes.len() - 4;
const PLATES: [(i16, i16); 2] = [
    (blocks::STONE_PRESSURE_PLATE as i16, 0),
    (blocks::WOODEN_PRESSURE_PLATE as i16, 0),
];
const UNKNOWN_RECIPES: usize = b1_3::DATA.unknown_recipes.len() + 2;

pub const RULES: Rules = Rules {
    saves: Saves::Files,
    raw: Raw {
        digs_tick_by_tick: true,
        punches_leave_fire: true,
        paths_get_mixed_up: true,
        squids_give_milk: true,
    },
    wild: Wild {
        fauna: Fauna {
            monsters: &[
                b1_7::prowler(MobKind::Spider),
                b1_7::prowler(MobKind::Zombie),
                b1_7::prowler(MobKind::Skeleton),
                b1_7::prowler(MobKind::Creeper),
            ],
            ..b1_3::RULES.wild.fauna
        },
        simple_reach: 2.5,
        ..b1_3::RULES.wild
    },
    pace: Pace {
        smallest_step: 1,
        ..b1_3::RULES.pace
    },
    ground: Ground {
        turned_shores: true,
        sand_never_hardens: true,
        ..b1_3::RULES.ground
    },
    ..b1_3::RULES
};

fn dig_speed(kind: ToolKind, block: u16, speed: f32) -> Option<f32> {
    if (kind, block) == (ToolKind::Pickaxe, blocks::SANDSTONE) {
        return Some(1.0);
    }

    (b1_3::DATA.own_speeds)(kind, block, speed)
}

const fn plate(parts: &'static [i16; 3], result: i16) -> OwnRecipe {
    OwnRecipe {
        width: 3,
        parts,
        result: (result, 1, 0),
    }
}

pub const DATA: Data = Data {
    unknown_ids: &[26..=34, 36..=36, 93..=199, 355..=1000, 2258..=2267],
    own_speeds: dig_speed,
    own_drops: |state| match state.id() {
        blocks::STONE_SLAB | blocks::DOUBLE_STONE_SLAB => Some((SLAB, 1, 0)),
        _ => (b1_3::DATA.own_drops)(state),
    },
    own_recipes: &with::<_, { KEPT + 3 }>(
        &without::<KEPT>(b1_3::DATA.own_recipes, &[(SLAB, 0), (SLAB, 1), (SLAB, 2), (SLAB, 3)]),
        &[
            slab(&[COBBLE; 3], 0),
            plate(&[STONE; 3], PLATES[0].0),
            plate(&[PLANKS; 3], PLATES[1].0),
        ],
    ),
    unknown_recipes: &with::<_, UNKNOWN_RECIPES>(b1_3::DATA.unknown_recipes, &PLATES),
    ..b1_3::DATA
};

pub static VERSION: Version = Version {
    name: "b1.2_01",
    also: &["b1.2", "b1.2_02", "beta 1.2_01", "beta 1.2_02", "beta 1.2"],
    protocol: 8,
    api: "b1.2_01",
    wire: &b1_4::wire::Packets,
    data: DATA,
    rules: RULES,
};
