use super::blocks;
use super::items::{self, *};
use super::recipes::{ANY, Ingredient, Recipe, SMELTED};
use crate::item::{ItemStack, Slot};
use crate::version::{current, rules};

type Smelted = (i16, i16, i16, i16);

const ORES: [Smelted; 17] = [
    (blocks::IRON_ORE as i16, ANY, IRON_INGOT, 0),
    (blocks::GOLD_ORE as i16, ANY, GOLD_INGOT, 0),
    (blocks::DIAMOND_ORE as i16, ANY, DIAMOND, 0),
    (blocks::SAND as i16, ANY, blocks::GLASS as i16, 0),
    (blocks::COBBLESTONE as i16, ANY, blocks::STONE as i16, 0),
    (98, 0, 98, 2),
    (blocks::CLAY as i16, ANY, blocks::HARDENED_CLAY as i16, 0),
    (blocks::CACTUS as i16, ANY, DYE, 2),
    (blocks::LOG as i16, ANY, COAL, 1),
    (blocks::LOG2 as i16, ANY, COAL, 1),
    (blocks::EMERALD_ORE as i16, ANY, EMERALD, 0),
    (blocks::NETHERRACK as i16, ANY, NETHER_BRICK, 0),
    (blocks::COAL_ORE as i16, ANY, COAL, 0),
    (blocks::REDSTONE_ORE as i16, ANY, REDSTONE, 0),
    (blocks::LAPIS_ORE as i16, ANY, DYE, 4),
    (blocks::QUARTZ_ORE as i16, ANY, QUARTZ, 0),
    (blocks::SPONGE as i16, 1, blocks::SPONGE as i16, 0),
];

const FOODS: [Smelted; 9] = [
    (PORKCHOP, ANY, COOKED_PORKCHOP, 0),
    (BEEF, ANY, COOKED_BEEF, 0),
    (CHICKEN, ANY, COOKED_CHICKEN, 0),
    (MUTTON, ANY, COOKED_MUTTON, 0),
    (RABBIT, ANY, COOKED_RABBIT, 0),
    (POTATO, ANY, BAKED_POTATO, 0),
    (CLAY_BALL, ANY, BRICK, 0),
    (FISH, 0, COOKED_FISH, 0),
    (FISH, 1, COOKED_FISH, 1),
];

pub fn recipes() -> impl Iterator<Item = Recipe> {
    let all = ORES.into_iter().chain(FOODS);

    let never = current().data.never_smelted;

    all.filter(|(id, ..)| !never.contains(&(*id as u16))).map(|(id, damage, made, made_damage)| Recipe {
        width: SMELTED,
        parts: vec![Some(Ingredient { id, damage })],
        result: ItemStack::new(made, 1, made_damage),
    })
}

pub fn result(input: &ItemStack) -> Slot {
    super::recipes::smelt(input)
}

pub fn experience(output: &ItemStack) -> f32 {
    match output.id {
        IRON_INGOT | REDSTONE => 0.7,
        GOLD_INGOT | DIAMOND | EMERALD => 1.0,
        BRICK => 0.3,
        COOKED_PORKCHOP | COOKED_BEEF | COOKED_CHICKEN | COOKED_MUTTON | COOKED_RABBIT | BAKED_POTATO => 0.35,
        COOKED_FISH | 172 => 0.35,
        DYE | QUARTZ => 0.2,
        COAL if output.damage == 1 => 0.15,
        _ => 0.1,
    }
}

pub fn burn_time(fuel: &ItemStack) -> i32 {
    match fuel.id {
        LAVA_BUCKET => 20000,
        COAL => 1600,
        173 => 16000,
        BLAZE_ROD => 2400,
        STICK => 100,
        126 => 150,
        6 => [100, 0][rules().bare.one_sapling as usize],
        id if id < 256 && is_wooden(id as u16) => 300,
        id if matches!(items::tool(id), Some((_, Tier::Wood))) => {
            [200, 0][rules().olden.wooden_tools_never_burn as usize]
        }
        _ => 0,
    }
}

fn is_wooden(id: u16) -> bool {
    let named = blocks::BlockState::new(id, 0).info();

    named.speeds.get(&271).is_some_and(|speed| *speed == 2.0)
        && named.hardness.is_some_and(|hardness| hardness > 0.0)
        && !matches!(id, blocks::MELON_BLOCK | blocks::PUMPKIN | blocks::LIT_PUMPKIN | blocks::CACTUS)
        && !matches!(id, blocks::VINE | blocks::WATERLILY | blocks::COCOA)
}
