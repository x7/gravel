mod v1_5_1;
mod v1_5_2;
mod v1_6_1;
mod v1_6_2;
mod v1_6_4;
mod v1_7_10;
mod v1_7_5;
mod v1_8_9;

use std::sync::OnceLock;

use crate::data::blocks::BlockState;
use crate::game::anvil::Work;
use crate::game::fight::Fight;
use crate::game::mob::MobKind;
use crate::game::trading::Market;
use crate::item::{ItemStack, Slot};
use crate::net::packets::Wire;
use crate::random::Dice;
use crate::world::generator::canvas::Canvas;
use crate::world::generator::structures::loot::{Entry, Loot};
use crate::world::position::{BlockPos, Face};

pub struct Data {
    pub blocks: &'static str,
    pub items: &'static str,
    pub foods: &'static str,
    pub materials: &'static str,
    pub shapes: &'static str,
    pub recipes: &'static str,
    pub enchantments: &'static str,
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

pub static ALL: [&Version; 8] = [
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

pub fn is_missing(lists: &[&[&str]], name: &str) -> bool {
    lists.iter().any(|list| list.contains(&name))
}

pub type Vein = (BlockState, i32, i32, i32);

pub struct Ground {
    pub classic: bool,
    pub ceiling: i32,
    pub veins: &'static [Vein],
    pub veins_reach_their_end: bool,
    pub red_sandstone: bool,
    pub monuments: bool,
    pub digs_any_soil: bool,
    pub big_oaks_share_size: bool,
    pub compass: [Face; 4],
    pub trees_push_through: bool,
    pub boulders_sink_last: bool,
    pub swamp_puddles: bool,
    pub deserts_have_lakes: bool,
    pub tall_plant_top: u8,
    pub tulips: [u8; 4],
    pub pumpkin_faces: [u8; 4],
    pub forest_flowers: &'static [BlockState],
}

pub struct Rooms {
    pub loot: fn(Loot) -> &'static [Entry],
    pub fortress_chests: bool,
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

pub struct Rules {
    pub spectators: bool,
    pub picks_entities: bool,
    pub lifts_whole_heights: bool,
    pub enchanting_takes_lapis: bool,
    pub missing_commands: &'static [&'static [&'static str]],
    pub missing_game_rules: &'static [&'static [&'static str]],
    pub last_effect: u8,
    pub missing_mobs: &'static [MobKind],
    pub tnt_blast_height: f64,
    pub charged_creepers_behead: bool,
    pub numbered_saves: bool,
    pub exact_numbers: bool,
    pub plain_texts: bool,
    pub hooks_saved_in_wall: bool,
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
    pub fight: Fight,
    pub ground: Ground,
    pub rooms: Rooms,
}
