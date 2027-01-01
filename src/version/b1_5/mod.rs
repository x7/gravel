pub mod incoming;
pub mod wire;

use super::{Aimed, Archery, Basics, Data, Early, Ground, OwnRecipe, Pace, Rules, Version, Wild, b1_6, with};
use crate::data::blocks;
use crate::data::items::{self, ToolKind};

const STACKS: usize = b1_6::DATA.own_stacks.len() + 1;
const RECIPES: usize = b1_6::DATA.own_recipes.len() + 2;
const UNKNOWN_RECIPES: usize = b1_6::DATA.unknown_recipes.len() + 2;
const UNBURNT: usize = b1_6::DATA.never_burns.len() + 2;

pub const RULES: Rules = Rules {
    early: Early {
        hasty_fires: true,
        leaves_hold_things: true,
        jukeboxes_keep_no_data: true,
        machines_swallow_contents: true,
        arrows_know_their_archer: true,
        only_chests_take_shift_clicks: true,
        grass_needs_open_air: true,
        mushrooms_stay_put: true,
        solid_to_the_top: true,
        hoes_find_seeds: true,
        switches_land_anyhow: true,
        creepers_hold_their_breath: true,
        rail_push: 0.04,
        boats_bob: true,
        riders_land_softly: true,
        one_world: true,
        beds_speak_for_themselves: true,
        even_spots_crash_games: true,
    },
    basics: Basics {
        woolly_webs: false,
        ..b1_6::RULES.basics
    },
    wild: Wild {
        archery: Archery {
            aims_at: Aimed::Feet,
            ..b1_6::RULES.wild.archery
        },
        ..b1_6::RULES.wild
    },
    pace: Pace {
        arrows: 5,
        thrown: 5,
        ..b1_6::RULES.pace
    },
    ground: Ground {
        rounds_to_zero: true,
        ..b1_6::RULES.ground
    },
    ..b1_6::RULES
};

fn dig_speed(kind: ToolKind, block: u16, speed: f32) -> Option<f32> {
    if (kind, block) == (ToolKind::Shovel, blocks::FARMLAND) {
        return Some(1.0);
    }

    (b1_6::DATA.own_speeds)(kind, block, speed)
}

const fn packed(parts: &'static [i16; 9], block: u16) -> OwnRecipe {
    OwnRecipe {
        width: 3,
        parts,
        result: (block as i16, 1, 0),
    }
}

pub const DATA: Data = Data {
    unknown_ids: &[29..=29, 31..=34, 36..=36, 96..=199, 358..=1000, 2258..=2267],
    needs_pickaxe: &[blocks::WOODEN_PRESSURE_PLATE],
    never_burns: &with::<_, UNBURNT>(b1_6::DATA.never_burns, &[blocks::OAK_STAIRS, blocks::FENCE]),
    own_speeds: dig_speed,
    own_drops: |state| match state.id() {
        blocks::GLOWSTONE => Some((items::GLOWSTONE_DUST, 1, 0)),
        _ => (b1_6::DATA.own_drops)(state),
    },
    own_stacks: &with::<_, STACKS>(b1_6::DATA.own_stacks, &[(items::FISHING_ROD, 64)]),
    own_recipes: &with::<_, RECIPES>(
        b1_6::DATA.own_recipes,
        &[
            packed(&[items::STRING; 9], blocks::WOOL),
            packed(&[items::GLOWSTONE_DUST; 9], blocks::GLOWSTONE),
        ],
    ),
    unknown_recipes: &with::<_, UNKNOWN_RECIPES>(
        b1_6::DATA.unknown_recipes,
        &[(blocks::WOOL as i16, 0), (blocks::GLOWSTONE as i16, 0)],
    ),
    ..b1_6::DATA
};

pub static VERSION: Version = Version {
    name: "b1.5_01",
    also: &["b1.5", "beta 1.5_01", "beta 1.5"],
    protocol: 11,
    api: "b1.5_01",
    wire: &wire::Packets,
    data: DATA,
    rules: RULES,
};
