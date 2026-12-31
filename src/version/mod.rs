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

use crate::data::blocks::BlockState;
use crate::game::anvil::Work;
use crate::game::cats::Cats;
use crate::game::fight::Fight;
use crate::game::mob::MobKind;
use crate::game::trading::{Deal, Market};
use crate::item::{ItemStack, Slot};
use crate::net::packets::Wire;
use crate::random::{Dice, JavaRandom};
use crate::world::generator::biome::Shape;
use crate::world::generator::canvas::Canvas;
use crate::world::generator::structures::loot::{Entry, Loot};
use crate::world::position::{BlockPos, Face};

pub struct OwnRecipe {
    pub width: i32,
    pub parts: &'static [i16],
    pub result: (i16, u8, i16),
}

pub struct Data {
    pub blocks: &'static str,
    pub items: &'static str,
    pub foods: &'static str,
    pub own_foods: &'static [(i16, i32, f32)],
    pub materials: &'static str,
    pub shapes: &'static str,
    pub recipes: &'static str,
    pub enchantments: &'static str,
    pub unknown_ids: &'static [RangeInclusive<i64>],
    pub unknown_recipes: &'static [(i16, i16)],
    pub own_recipes: &'static [OwnRecipe],
    pub never_stacked: &'static [i16],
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

pub static ALL: [&Version; 15] = [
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

pub type Vein = (BlockState, i32, i32, i32);

pub struct Ground {
    pub classic: bool,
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
    pub deserts_have_lakes: bool,
    pub nether_hides_treasure: bool,
    pub nether_forks_share_dice: bool,
    pub tall_plant_top: u8,
    pub tulips: [u8; 4],
    pub pumpkin_faces: [u8; 4],
    pub forest_flowers: &'static [BlockState],
    pub own_shapes: &'static [(u8, Shape)],
    pub temples: bool,
    pub sandstone_towns: bool,
    pub emeralds: bool,
    pub cocoa: bool,
}

pub struct Rooms {
    pub loot: fn(Loot) -> &'static [Entry],
    pub fortress_chests: bool,
    pub mine_chests_ride: bool,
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

pub struct Handling {
    pub simple_dispensers: bool,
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
    pub repair_bonus: i32,
    pub breeding_and_fishing_teach: bool,
    pub bobbers_stick: bool,
    pub trapdoors_fit_slabs: bool,
    pub frames_hold_things: bool,
    pub cauldrons_take_every_click: bool,
    pub vehicles_drop_in_creative: bool,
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
}

pub struct Wild {
    pub baby_zombies: bool,
    pub chicken_jockeys: bool,
    pub slimes_follow_moon: bool,
    pub squids_need_water: bool,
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
    pub pigmen_leave_portals: bool,
    pub zombies_infect: bool,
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
    pub anvil: fn(&ItemStack, Option<&ItemStack>, Option<&str>, bool) -> Option<Work>,
    pub trades: Market,
    pub repriced: &'static [Deal],
    pub handling: Handling,
    pub olden: Olden,
    pub wild: Wild,
    pub fight: Fight,
    pub ground: Ground,
    pub rooms: Rooms,
}
