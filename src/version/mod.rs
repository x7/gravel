mod a1_2_1;
mod a1_2_2;
mod a1_2_3;
mod a1_2_4;
mod a1_2_5;
pub mod a1_2_6;
mod b1_0;
mod b1_1;
mod b1_1_01;
mod b1_2;
mod b1_3;
mod b1_4;
mod b1_5;
mod b1_6;
mod b1_7;
mod b1_8;
mod v1_0;
mod v1_1;
mod v1_2_3;
mod v1_2_5;
mod v1_3_2;
mod v1_4_2;
mod v1_4_3;
mod v1_4_5;
mod v1_4_7;
mod v1_5_1;
mod v1_5_2;
mod v1_6_1;
mod v1_6_2;
mod v1_6_4;
mod v1_7_10;
mod v1_7_5;
mod v1_8_9;

use std::ops::RangeInclusive;
use std::sync::OnceLock;
use std::time::Duration;

use crate::data::blocks::BlockState;
use crate::data::items::ToolKind;
use crate::game::anvil::Work;
use crate::game::cats::Cats;
use crate::game::fight::Fight;
use crate::game::herds::Fauna;
use crate::game::mob::MobKind;
use crate::game::trading::{Deal, Market};
use crate::item::{ItemStack, Slot};
use crate::net::packets::Wire;
use crate::random::{Dice, JavaRandom};
use crate::world::generator::biome::Shape;
use crate::world::generator::canvas::Canvas;
use crate::world::generator::structures::keep;
use crate::world::generator::structures::loot::{Entry, Loot};
use crate::world::position::{BlockPos, Face};

#[derive(Clone, Copy)]
pub struct OwnRecipe {
    pub width: i32,
    pub parts: &'static [i16],
    pub result: (i16, u8, i16),
}

pub const fn with<T: Copy, const N: usize>(list: &[T], more: &[T]) -> [T; N] {
    assert!(N == list.len() + more.len());
    let mut ret = [more[0]; N];
    let mut idx = 0;
    while idx < N {
        ret[idx] = match idx < list.len() {
            true => list[idx],
            false => more[idx - list.len()],
        };
        idx += 1;
    }

    ret
}

const fn makes_any(recipe: OwnRecipe, results: &[(i16, i16)]) -> bool {
    let mut idx = 0;
    while idx < results.len() {
        if recipe.result.0 == results[idx].0 && recipe.result.2 == results[idx].1 {
            return true;
        }

        idx += 1;
    }

    false
}

pub const fn without<const N: usize>(list: &[OwnRecipe], results: &[(i16, i16)]) -> [OwnRecipe; N] {
    let mut ret = [list[0]; N];
    let (mut idx, mut len) = (0, 0);
    while idx < list.len() {
        if !makes_any(list[idx], results) {
            ret[len] = list[idx];
            len += 1;
        }

        idx += 1;
    }

    assert!(len == N);

    ret
}

pub type OwnBoxes = (u16, &'static [&'static [[f64; 6]]]);

pub struct Data {
    pub blocks: &'static str,
    pub items: &'static str,
    pub foods: &'static str,
    pub own_foods: &'static [(i16, i32, f32)],
    pub own_hardness: &'static [(u16, f32)],
    pub needs_pickaxe: &'static [u16],
    pub never_burns: &'static [u16],
    pub own_speeds: fn(ToolKind, u16, f32) -> Option<f32>,
    pub own_drops: fn(BlockState) -> Option<(i16, u8, u8)>,
    pub materials: &'static str,
    pub shapes: &'static str,
    pub own_boxes: &'static [OwnBoxes],
    pub recipes: &'static str,
    pub enchantments: &'static str,
    pub unknown_ids: &'static [RangeInclusive<i64>],
    pub unknown_recipes: &'static [(i16, i16)],
    pub own_recipes: &'static [OwnRecipe],
    pub never_smelted: &'static [u16],
    pub never_stacked: &'static [i16],
    pub fully_stacked: &'static [i16],
    pub own_stacks: &'static [(i16, u8)],
    pub own_titles: &'static [(&'static str, &'static str)],
    pub never_drunk: &'static [i16],
    pub never_worn: &'static [i16],
    pub unknown_enchantments: &'static [i16],
}

pub struct Version {
    pub name: &'static str,
    pub also: &'static [&'static str],
    pub protocol: i32,
    pub api: &'static str,
    pub wire: &'static dyn Wire,
    pub data: Data,
    pub rules: Rules,
}

pub static ALL: [&Version; 33] = [
    &a1_2_1::VERSION,
    &a1_2_2::VERSION,
    &a1_2_3::VERSION,
    &a1_2_4::VERSION,
    &a1_2_5::VERSION,
    &a1_2_6::VERSION,
    &b1_0::VERSION,
    &b1_1_01::VERSION,
    &b1_1::VERSION,
    &b1_2::VERSION,
    &b1_3::VERSION,
    &b1_4::VERSION,
    &b1_5::VERSION,
    &b1_6::VERSION,
    &b1_7::VERSION,
    &b1_8::VERSION,
    &v1_0::VERSION,
    &v1_1::VERSION,
    &v1_2_3::VERSION,
    &v1_2_5::VERSION,
    &v1_3_2::VERSION,
    &v1_4_2::VERSION,
    &v1_4_3::VERSION,
    &v1_4_5::VERSION,
    &v1_4_7::VERSION,
    &v1_5_1::VERSION,
    &v1_5_2::VERSION,
    &v1_6_1::VERSION,
    &v1_6_2::VERSION,
    &v1_6_4::VERSION,
    &v1_7_5::VERSION,
    &v1_7_10::VERSION,
    &v1_8_9::VERSION,
];
static CURRENT: OnceLock<&Version> = OnceLock::new();

pub fn find(name: &str) -> Option<&'static Version> {
    ALL.into_iter().find(|version| version.name == name || version.also.contains(&name))
}

pub fn select(version: &'static Version) {
    let _ = CURRENT.set(version);
}

fn fallback() -> &'static Version {
    let name = std::env::var("GRAVEL_VERSION").ok().filter(|_| cfg!(test));

    name.map_or(&v1_8_9::VERSION, |name| find(&name).expect("GRAVEL_VERSION is not a version Gravel knows"))
}

pub fn current() -> &'static Version {
    CURRENT.get_or_init(fallback)
}

#[cfg(test)]
pub fn before(name: &str) -> bool {
    let place = |wanted: &str| ALL.iter().position(|version| version.name == wanted).unwrap();

    place(current().name) < place(name)
}

pub fn wire() -> &'static dyn Wire {
    current().wire
}

pub fn rules() -> &'static Rules {
    &current().rules
}

pub struct Missing {
    pub names: &'static [&'static str],
    pub newer: Option<&'static Missing>,
}

impl Missing {
    pub fn has(&self, name: &str) -> bool {
        self.names.contains(&name) || self.newer.is_some_and(|newer| newer.has(name))
    }
}

pub type MobLoot = &'static [(i16, i32, i32)];
pub type Vein = (BlockState, i32, i32, i32);

pub struct Ground {
    pub classic: bool,
    pub climatic: bool,
    pub skewed_clay: bool,
    pub rounds_to_zero: bool,
    pub turned_shores: bool,
    pub woods_agree: bool,
    pub sand_never_hardens: bool,
    pub ceiling: i32,
    pub veins: &'static [Vein],
    pub veins_reach_their_end: bool,
    pub red_sandstone: bool,
    pub monuments: bool,
    pub silverfish_veins: usize,
    pub starts_mine: fn(&mut JavaRandom) -> bool,
    pub digs_any_soil: bool,
    pub big_oaks_share_size: bool,
    pub compass: [Face; 4],
    pub trees_push_through: bool,
    pub boulders_sink_last: bool,
    pub swamp_puddles: bool,
    pub lakes: bool,
    pub lava_bakes_shores: bool,
    pub deserts_have_lakes: bool,
    pub nether_hides_treasure: bool,
    pub nether_caves_share_dice: bool,
    pub tall_plant_top: u8,
    pub tulips: [u8; 4],
    pub pumpkin_faces: [u8; 4],
    pub forest_flowers: &'static [BlockState],
    pub own_shapes: &'static [(u8, Shape)],
    pub jungles: bool,
    pub hills_and_beaches: bool,
    pub has_cold_zones: bool,
    pub homes: &'static [u8],
    pub taigas_freeze: bool,
    pub shade_deepens: bool,
    pub mines_bridge_gaps: bool,
    pub wells: bool,
    pub farms_mix_crops: bool,
    pub warmth_blends: bool,
    pub lakes_reach_bedrock: bool,
    pub temples: bool,
    pub fortresses: bool,
    pub sandstone_towns: bool,
    pub emeralds: bool,
    pub cocoa: bool,
    pub second_flower: BlockState,
}

pub struct Rooms {
    pub loot: fn(Loot) -> &'static [Entry],
    pub fortress_chests: bool,
    pub smithy_chests: bool,
    pub lowest_house: i32,
    pub firm_roads: bool,
    pub mine_chests_ride: bool,
    pub deepest_mine: i32,
    pub crossings_turn: bool,
    pub fourth_way: fn(&mut JavaRandom) -> bool,
    pub keep_choices: &'static [keep::Odds],
    pub never_in_chests: &'static [i16],
    pub stock_dungeon: fn(&mut [Slot], &mut dyn Dice),
    pub chest_facing: fn(&Canvas, BlockPos) -> Face,
    pub furnaces_face_the_room: bool,
    pub torches_find_walls: bool,
    pub enchant_book: fn(&mut dyn Dice) -> Vec<(i16, i16)>,
    pub temple_trim: u16,
    pub unturned: u8,
    pub wells_never_sandy: bool,
    pub hut_pot: u8,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Copies {
    Never,
    Alike,
    Numbered,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Saves {
    Sections,
    Columns,
    Files,
}

pub struct Handling {
    pub punches_flip_switches: bool,
    pub simple_dispensers: bool,
    pub spawn_reach: fn(i32) -> i32,
    pub repeaters_lock: bool,
    pub beacon_step: f64,
    pub springs_stack: bool,
    pub meal_ripens: bool,
    pub fortune_grows_food: bool,
    pub snow_piles_up: bool,
    pub efficiency_elsewhere: f32,
    pub sneaking_skips_blocks: bool,
    pub drops_whole_stacks: bool,
    pub armor_goes_on_by_hand: bool,
    pub names_are_shown: bool,
    pub deaths_tell_more: bool,
    pub joins_end_with_dot: bool,
    pub liquids_are_items: bool,
    pub books_take_one_enchantment: bool,
    pub shallow_water_breaks_falls: bool,
    pub deepest_snow: u8,
    pub torch_posts: &'static [u16],
    pub anvil_side: fn(Face) -> Face,
    pub buttons_lie_flat: bool,
    pub levers_land_anyhow: bool,
    pub trapdoors_hang_high: bool,
    pub logs_follow_eyes: bool,
    pub remembers_held_slot: bool,
    pub hears_own_noises: bool,
    pub hoppers_sound_wooden: bool,
    pub repair_bonus: Option<i32>,
    pub breeding_and_fishing_teach: bool,
    pub bobbers_stick: bool,
    pub trapdoors_fit_slabs: bool,
    pub frames_hold_things: bool,
    pub cauldrons_take_every_click: bool,
    pub vehicles_drop_in_creative: bool,
    pub carts_start_high: bool,
    pub leaves_keep_marks: bool,
    pub silk_wakes_silverfish: bool,
    pub shears_wear_on_wool: bool,
    pub mushroom_cap: u8,
    pub leather_takes_dye: bool,
    pub book_copies: Copies,
    pub compass_draws_map: bool,
    pub map_middle: fn(f64, i32) -> i32,
}

pub struct Olden {
    pub never_silked: &'static [u16],
    pub silk_halves_slabs: bool,
    pub instant_blocks_wear_tools: bool,
    pub only_mobs_hold_experience: bool,
    pub dispensers_only_throw: bool,
    pub boats_break_apart: bool,
    pub vehicles_take_every_hit: bool,
    pub items_lie_apart: bool,
    pub arrows_miss_plates: bool,
    pub warts_need_the_nether: bool,
    pub ice_survives_the_nether: bool,
    pub eggs_hatch_plain: bool,
    pub blasts_ignore_difficulty: bool,
    pub blasts_push_weakly: bool,
    pub cauldrons_ignore_rain: bool,
    pub logs_always_stand: bool,
    pub flipped_tops_hold_nothing: bool,
    pub plates_need_wooden_fences: bool,
    pub lava_burns_the_bucket: bool,
    pub wooden_tools_never_burn: bool,
    pub harsh_enchanting: bool,
    pub shift_clicks_only_smelt: bool,
    pub furnaces_ignore_shift_clicks: bool,
    pub saddles_fit_piglets: bool,
    pub villagers_never_trade: bool,
    pub no_adventures: bool,
    pub creative_players_get_chased: bool,
    pub mirrored_doors_stand_open: bool,
    pub steps_never_flip: bool,
    pub tall_grass_stays: bool,
    pub levers_never_hang: bool,
    pub mushrooms_sprout_in_light: bool,
    pub plain_blocks: &'static [u16],
    pub snowmen_never_melt: bool,
    pub ore_needs_a_step: bool,
    pub steps_trample_crops: bool,
    pub gates_ignore_redstone: bool,
    pub new_rails_stay_unpowered: bool,
    pub stems_need_farmland: bool,
    pub oaks_bear_no_apples: bool,
    pub arrows_never_ignite: bool,
    pub fires_ignore_difficulty: bool,
    pub fires_ignore_climate: bool,
    pub lucky_enchanting: bool,
    pub hasty_blocks: &'static [u16],
    pub growth_radius: i32,
    pub early_fences: bool,
    pub brewing_ticks: i32,
    pub beds_bring_nightmares: bool,
    pub deaths_go_unsaid: bool,
    pub whispers_are_plain: bool,
}

pub struct Basics {
    pub hunger: bool,
    pub experience: bool,
    pub creative: bool,
    pub bows_draw: bool,
    pub answers_keep_alive: bool,
    pub chests_turn: bool,
    pub fences_hold_plates: bool,
    pub placed_leaves: fn(u8) -> u8,
    pub bare_fences: bool,
    pub woolly_webs: bool,
    pub digging_lights_tnt: bool,
    pub dust_ignores_repeaters: bool,
    pub cake: i32,
    pub arrow_damage: Option<i32>,
    pub people_land_on_leaves: bool,
}

pub struct Early {
    pub hasty_fires: bool,
    pub leaves_hold_things: bool,
    pub jukeboxes_keep_no_data: bool,
    pub machines_swallow_contents: bool,
    pub arrows_know_their_archer: bool,
    pub only_chests_take_shift_clicks: bool,
    pub grass_needs_open_air: bool,
    pub mushrooms_stay_put: bool,
    pub solid_to_the_top: bool,
    pub hoes_find_seeds: bool,
    pub switches_land_anyhow: bool,
    pub creepers_hold_their_breath: bool,
    pub rail_push: f64,
    pub boats_bob: bool,
    pub riders_land_softly: bool,
    pub one_world: bool,
    pub beds_speak_for_themselves: bool,
    pub even_spots_crash_games: bool,
}

pub struct Bare {
    pub skies_stay_clear: bool,
    pub people_land_on_water: bool,
    pub one_sapling: bool,
    pub seeds_need_a_farmer: bool,
    pub pumpkins_look_away: bool,
    pub fluids_hold_anything: bool,
    pub ladders_skip_gaps: bool,
    pub nobody_times_flight: bool,
    pub snow_bears_nothing: bool,
    pub current_push: f64,
}

pub struct Dawn {
    pub beds_forget: bool,
    pub sheep_come_in_gray: bool,
    pub slimes_hide_their_size: bool,
}

pub struct Raw {
    pub digs_tick_by_tick: bool,
    pub punches_leave_fire: bool,
    pub paths_get_mixed_up: bool,
    pub squids_give_milk: bool,
}

#[derive(Clone, Copy)]
pub struct LeafMark {
    mask: u8,
    sign: u8,
}

impl LeafMark {
    pub fn is_on(self, meta: u8) -> bool {
        meta & self.mask == self.sign
    }

    pub fn with(self, meta: u8) -> u8 {
        meta | self.sign
    }

    pub fn without(self, meta: u8) -> u8 {
        meta & !self.sign
    }
}

pub struct Crude {
    pub saddles_need_a_hit: bool,
    pub wool_is_white: bool,
    pub riders_are_marked: bool,
}

pub struct StateSignal {
    pub flag: i8,
    pub on: u8,
    pub off: u8,
}

const fn signal(flag: i8, on: u8, off: u8) -> StateSignal {
    StateSignal { flag, on, off }
}

pub struct Primal {
    pub players_keep_their_items: bool,
    pub nobody_gets_hurt: bool,
    pub armor_hides_death: bool,
    pub safe_ticks: i32,
    pub silence_limit: Duration,
    pub leaves_rot: bool,
    pub eggs_fly: bool,
    pub missiles_fly: bool,
    pub hits_push_players: bool,
    pub thin_snow_gives_balls: bool,
    pub mobs_show_their_gear: bool,
    pub state_signals: &'static [StateSignal],
}

pub struct Wild {
    pub simple_paths: bool,
    pub doors_stop_mobs: bool,
    pub lava_tempts_mobs: bool,
    pub slimes_like_peace: bool,
    pub lingering: &'static [MobKind],
    pub burning_pigs_stay_raw: bool,
    pub baby_zombies: bool,
    pub chicken_jockeys: bool,
    pub slimes_follow_moon: bool,
    pub squids_need_water: bool,
    pub squids_stay: bool,
    pub saddles_drop: bool,
    pub hits_shear_sheep: bool,
    pub eggs_make_babies: bool,
    pub skilled_archers: bool,
    pub zombie_sight: f64,
    pub zombies_call_for_help: bool,
    pub burning_zombies_ignite: bool,
    pub gear: Gear,
    pub rare: &'static [Rare],
    pub pork: [i32; 2],
    pub pig_food: &'static [i16],
    pub chicken_food: &'static [i16],
    pub babies_eat: bool,
    pub lovers_keep_eating: bool,
    pub mooshrooms_wear_shears: bool,
    pub witches_cackle: bool,
    pub own_footsteps: bool,
    pub armed_mobs_swing: &'static [MobKind],
    pub bites: &'static [(MobKind, f32)],
    pub stares_freeze_endermen: bool,
    pub endermen_gasp: bool,
    pub enderman_rush: [f64; 2],
    pub pigman_rush: f64,
    pub tiny_slimes_hop_quietly: bool,
    pub wolves_wear_collars: bool,
    pub cats: Cats,
    pub lightning_makes_witches: bool,
    pub simple_minded: &'static [MobKind],
    pub simple_reach: f64,
    pub pigmen_leave_portals: bool,
    pub mobs_ignore_villages: bool,
    pub wolves_never_mate: bool,
    pub own_sizes: &'static [(MobKind, (f64, f64))],
    pub slime_width: f64,
    pub wither_skeleton_height: f64,
    pub big_babies: bool,
    pub big_children: bool,
    pub sheep_never_graze: bool,
    pub fleece: [i32; 2],
    pub magma_cubes_keep_cream: bool,
    pub creeper_records: i32,
    pub zombies_infect: bool,
    pub fauna: Fauna,
    pub never_breeds: bool,
    pub own_health: &'static [(MobKind, f32)],
    pub own_drops: &'static [(MobKind, MobLoot)],
    pub mobs_wear_nothing: bool,
    pub strolls_every: i32,
    pub endermen_take: &'static [u16],
    pub endermen_burn: bool,
    pub endermen_dodge: bool,
    pub boats_survive_crashes: bool,
    pub boats_survive_falls: bool,
    pub vanishing: &'static [MobKind],
    pub vanishing_after: i64,
    pub steady_archers: bool,
    pub archery: Archery,
}

pub enum Aimed {
    Feet,
    Eyes(f64),
    Chest,
}

pub struct Archery {
    pub aims_at: Aimed,
    pub shoots_from_ahead: bool,
    pub arrow_fall: f64,
}

pub struct Pace {
    pub mob_range: f64,
    pub vehicles: (f64, i64),
    pub arrows: i64,
    pub thrown: i64,
    pub smallest_step: i32,
}

pub struct Rare {
    pub mob: MobKind,
    pub items: &'static [i16],
    pub may_glow: bool,
}

pub enum Gear {
    Bare,
    ByDifficulty(&'static GearOdds),
    ByPlace(fn(&Place) -> f32),
}

pub struct GearOdds {
    pub armor: [f32; 4],
    pub enchanted_armor: [f32; 4],
    pub enchanted_weapon: [f32; 4],
}

pub struct Place {
    pub difficulty: u8,
    pub day_time: i64,
    pub inhabited: i64,
    pub moonlight: f32,
}

pub struct Rules {
    pub spectators: bool,
    pub picks_entities: bool,
    pub whole_spot_shift: [f64; 2],
    pub enchanting_takes_lapis: bool,
    pub missing_commands: Missing,
    pub missing_game_rules: Missing,
    pub last_effect: u8,
    pub missing_mobs: &'static [MobKind],
    pub tnt_blast_height: f64,
    pub charged_creepers_behead: bool,
    pub numbered_saves: bool,
    pub saves: Saves,
    pub build_height: i32,
    pub one_clock: bool,
    pub exact_numbers: bool,
    pub plain_texts: bool,
    pub hooks_saved_in_wall: bool,
    pub hooks_turned_around: bool,
    pub carts_saved_by_number: bool,
    pub people_by_name: bool,
    pub clients_keep_stats: bool,
    pub only_fish_bite: bool,
    pub pots_are_numbered: bool,
    pub clicks_leave_vehicles: bool,
    pub panic_speed: Option<f64>,
    pub biggest_portal: [i32; 2],
    pub portals_know_their_side: bool,
    pub level_cost: fn(i32) -> i32,
    pub leaf_mark: Option<LeafMark>,
    pub anvil: fn(&ItemStack, Option<&ItemStack>, Option<&str>, bool) -> Option<Work>,
    pub trades: Market,
    pub repriced: &'static [Deal],
    pub primal: Primal,
    pub crude: Crude,
    pub raw: Raw,
    pub dawn: Dawn,
    pub bare: Bare,
    pub early: Early,
    pub basics: Basics,
    pub handling: Handling,
    pub olden: Olden,
    pub wild: Wild,
    pub pace: Pace,
    pub fight: Fight,
    pub ground: Ground,
    pub rooms: Rooms,
}
