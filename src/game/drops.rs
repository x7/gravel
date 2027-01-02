use super::combat::enchant;
use crate::data::blocks::{self, *};
use crate::data::items;
use crate::item::{ItemStack, singles};
use crate::random::Random;
use crate::version::{current, rules};

pub struct Tool<'a> {
    pub stack: Option<&'a ItemStack>,
    pub by_player: bool,
}

impl Tool<'_> {
    pub const NONE: Self = Tool {
        stack: None,
        by_player: false,
    };

    pub fn held(stack: Option<&ItemStack>) -> Tool<'_> {
        Tool {
            stack,
            by_player: false,
        }
    }

    fn level(&self, enchantment: i16) -> i32 {
        self.stack.map_or(0, |stack| stack.enchantment(enchantment)) as i32
    }

    fn is(&self, id: i16) -> bool {
        self.stack.is_some_and(|stack| stack.id == id)
    }

    pub fn can_harvest(&self, state: BlockState) -> bool {
        let info = state.info();
        let id = self.stack.map_or(0, |stack| stack.id);

        !info.needs_tool || info.harvest_tools.contains(&id)
    }
}

fn item(id: i16, count: i32, damage: i16) -> Vec<ItemStack> {
    match count > 0 {
        true => vec![ItemStack::new(id, count as u8, damage)],
        false => Vec::new(),
    }
}

fn itself(state: BlockState, damage: u8) -> Vec<ItemStack> {
    item(state.id() as i16, 1, damage as i16)
}

pub fn can_be_silked(state: BlockState) -> bool {
    if rules().olden.never_silked.contains(&state.id()) {
        return false;
    }

    let special = matches!(
        state.id(),
        GLASS
            | STAINED_GLASS
            | GLASS_PANE
            | STAINED_PANE
            | ICE
            | PACKED_ICE
            | GLOWSTONE
            | SEA_LANTERN
            | BOOKSHELF
            | ENDER_CHEST
            | MELON_BLOCK
            | LEAVES
            | LEAVES2
            | SNOW
            | WEB
    );

    special || state.is_cube() && !matches!(state.id(), MOB_SPAWNER | FARMLAND)
}

fn silk_damage(state: BlockState) -> u8 {
    match state.id() {
        LEAVES | LEAVES2 if rules().handling.leaves_keep_marks => state.meta(),
        LEAVES | LEAVES2 => state.meta() & 3,
        LOG | LOG2 => state.meta() & 3,
        BROWN_MUSHROOM_BLOCK | RED_MUSHROOM_BLOCK => 0,
        GRASS | MYCELIUM | FURNACE | PUMPKIN | LIT_PUMPKIN | DISPENSER | DROPPER | ENDER_CHEST => 0,
        _ => state.meta(),
    }
}

fn lucky(base: i32, fortune: i32, random: &mut Random) -> i32 {
    base * (random.below(fortune + 2) - 1).max(0) + base
}

fn slabs(state: BlockState, silk: bool) -> Vec<ItemStack> {
    let halved = silk && rules().olden.silk_halves_slabs;

    item(state.id() as i16 + 1, [2, 1][halved as usize], (state.meta() & 7) as i16)
}

fn hidden_in(egg: BlockState) -> BlockState {
    match egg.meta() {
        0 => BlockState::new(STONE, 0),
        1 => BlockState::new(COBBLESTONE, 0),
        kind => BlockState::new(STONE_BRICK, kind - 2),
    }
}

pub fn drops(state: BlockState, tool: &Tool, random: &mut Random) -> Vec<ItemStack> {
    let loot = loot(state, tool, random);

    match state.id() {
        DOUBLE_PLANT => loot,
        _ => loot.into_iter().flat_map(singles).collect(),
    }
}

fn loot(state: BlockState, tool: &Tool, random: &mut Random) -> Vec<ItemStack> {
    if !tool.can_harvest(state) {
        return Vec::new();
    }

    if let Some((id, count, damage)) = (current().data.own_drops)(state) {
        return item(id, count as i32, damage as i16);
    }

    let fortune = tool.level(enchant::FORTUNE);
    let silk = tool.level(enchant::SILK_TOUCH) > 0;
    if state.is_double_slab() {
        return slabs(state, silk);
    }

    if silk && state.id() == MONSTER_EGG {
        let inside = hidden_in(state);
        return itself(inside, inside.meta());
    }

    if silk && can_be_silked(state) {
        let id = match state.id() {
            LIT_REDSTONE_ORE => REDSTONE_ORE,
            LIT_FURNACE => FURNACE,
            LIT_REDSTONE_LAMP => REDSTONE_LAMP,
            other => other,
        };
        return itself(BlockState::new(id, 0), silk_damage(state));
    }

    let meta = state.meta();
    match state.id() {
        STONE => match meta {
            0 => item(COBBLESTONE as i16, 1, 0),
            _ => itself(state, meta),
        },
        GRASS | FARMLAND => item(DIRT as i16, 1, 0),
        MYCELIUM => item(DIRT as i16, 1, 0),
        DIRT => itself(state, [0, 1, 2][meta as usize % 3]),
        GRAVEL if random.below((10 - fortune * 3).max(1)) == 0 => item(items::FLINT, 1, 0),
        COAL_ORE => item(items::COAL, lucky(1, fortune, random), 0),
        DIAMOND_ORE => item(items::DIAMOND, lucky(1, fortune, random), 0),
        EMERALD_ORE => item(items::EMERALD, lucky(1, fortune, random), 0),
        QUARTZ_ORE => item(items::QUARTZ, lucky(1, fortune, random), 0),
        LAPIS_ORE => {
            let base = random.between(4, 8);
            item(items::DYE, lucky(base, fortune, random).min(64), 4)
        }
        REDSTONE_ORE | LIT_REDSTONE_ORE => {
            let extra = random.below(fortune + 1);
            item(items::REDSTONE, random.between(4, 5) + extra, 0)
        }
        LOG | LOG2 => itself(state, meta & 3),
        LEAVES | LEAVES2 => leaf_drops(state, tool, fortune, random),
        TALL_GRASS | DOUBLE_PLANT => grass_drops(state, tool, fortune, random),
        DEAD_BUSH if tool.is(items::SHEARS) => itself(state, 0),
        VINE if tool.is(items::SHEARS) => itself(state, 0),
        WEB if tool.is(items::SHEARS) => itself(state, 0),
        WEB => item(items::STRING, 1, 0),
        GLOWSTONE => {
            let count = random.between(2, 4) + random.below(fortune + 1);
            item(items::GLOWSTONE_DUST, count.min(4), 0)
        }
        SEA_LANTERN => {
            let count = random.between(2, 3) + random.below(fortune + 1);
            item(items::PRISMARINE_CRYSTALS, count.min(5), 0)
        }
        MELON_BLOCK => {
            let count = random.between(3, 7) + random.below(fortune + 1);
            item(items::MELON, count.min(9), 0)
        }
        BOOKSHELF => item(items::BOOK, 3, 0),
        CLAY => item(items::CLAY_BALL, 4, 0),
        SNOW => item(items::SNOWBALL, 4, 0),
        SNOW_LAYER if !rules().primal.thin_snow_gives_balls => Vec::new(),
        SNOW_LAYER => item(items::SNOWBALL, (meta & 7) as i32 * rules().handling.snow_piles_up as i32 + 1, 0),
        ENDER_CHEST => item(OBSIDIAN as i16, 8, 0),
        SAPLING => itself(state, [meta & 7, 0][rules().bare.one_sapling as usize]),
        QUARTZ_BLOCK => itself(state, meta.min(2)),
        HAY_BLOCK => itself(state, 0),
        SKULL | STANDING_BANNER | WALL_BANNER => Vec::new(),
        ANVIL => itself(state, meta >> 2),
        BROWN_MUSHROOM_BLOCK | RED_MUSHROOM_BLOCK => item(state.id() as i16 - 60, (random.below(10) - 7).max(0), 0),
        WHEAT | CARROTS | POTATOES | NETHER_WART | COCOA | PUMPKIN_STEM | MELON_STEM => {
            let mut ret = crop_drops(state, fortune, random);
            if rules().bare.seeds_need_a_farmer && !tool.by_player {
                ret.retain(|stack| stack.id != items::WHEAT_SEEDS);
            }

            ret
        }
        _ => plain_drops(state, random),
    }
}

fn plain_drops(state: BlockState, random: &mut Random) -> Vec<ItemStack> {
    let meta = state.meta();
    if state.is_stairs() || state.is_fence_gate() {
        return itself(state, 0);
    }

    if state.is_door() {
        let id = match state.id() {
            WOODEN_DOOR => items::WOODEN_DOOR,
            IRON_DOOR => items::IRON_DOOR,
            other => other as i16 + 234,
        };
        return match meta & 8 {
            0 => item(id, 1, 0),
            _ => Vec::new(),
        };
    }

    match state.id() {
        GLASS | GLASS_PANE | STAINED_GLASS | STAINED_PANE | ICE | PACKED_ICE | MOB_SPAWNER | FIRE | CAKE => Vec::new(),
        PORTAL | END_PORTAL | PISTON_HEAD | PISTON_EXTENSION | MONSTER_EGG | BEDROCK | BARRIER => Vec::new(),
        FLOWING_WATER | WATER | FLOWING_LAVA | LAVA | END_PORTAL_FRAME | COMMAND_BLOCK => Vec::new(),
        TALL_GRASS | DEAD_BUSH | VINE => item(items::STICK, 0, random.below(1) as i16),
        STONE_SLAB | WOODEN_SLAB | STONE_SLAB2 => itself(state, meta & 7),
        BED => item(items::BED, (meta & 8 == 0) as i32, 0),
        REDSTONE_WIRE => item(items::REDSTONE, 1, 0),
        STANDING_SIGN | WALL_SIGN => item(items::SIGN, 1, 0),
        REEDS => item(items::REEDS, 1, 0),
        UNPOWERED_REPEATER | POWERED_REPEATER => item(items::REPEATER, 1, 0),
        UNPOWERED_COMPARATOR | POWERED_COMPARATOR => item(items::COMPARATOR, 1, 0),
        BREWING_STAND => item(items::BREWING_STAND, 1, 0),
        CAULDRON => item(items::CAULDRON, 1, 0),
        FLOWER_POT => {
            let plant = POTTED.get((meta as usize).wrapping_sub(1)).filter(|_| rules().pots_are_numbered);
            let plant = plant.map(|plant| ItemStack::new(plant.id() as i16, 1, plant.meta() as i16));

            item(items::FLOWER_POT, 1, 0).into_iter().chain(plant).collect()
        }
        TRIPWIRE => item(items::STRING, 1, 0),
        LIT_FURNACE => item(FURNACE as i16, 1, 0),
        LIT_REDSTONE_LAMP => item(REDSTONE_LAMP as i16, 1, 0),
        UNLIT_REDSTONE_TORCH => item(REDSTONE_TORCH as i16, 1, 0),
        DAYLIGHT_DETECTOR_INVERTED => item(DAYLIGHT_DETECTOR as i16, 1, 0),
        PLANKS | WOOL | STAINED_CLAY | CARPET | SAND | RED_FLOWER | SPONGE | COBBLESTONE_WALL => itself(state, meta),
        SANDSTONE | 98 | 168 | 179 => itself(state, meta),
        _ => itself(state, 0),
    }
}

fn leaf_drops(state: BlockState, tool: &Tool, fortune: i32, random: &mut Random) -> Vec<ItemStack> {
    let plain = rules().bare.one_sapling;
    let kind = [state.meta() & 3, 0][plain as usize];
    if tool.is(items::SHEARS) {
        return itself(state, kind);
    }

    let jungle = state.id() == LEAVES && kind == 3;
    let usual = [[20, 40][jungle as usize], 16][plain as usize];
    let chance = usual - (2 << fortune).min(10) * (fortune > 0) as i32;
    let sapling = kind + [0, 4][(state.id() == LEAVES2) as usize];
    let mut ret = Vec::new();
    if random.below(chance) == 0 {
        ret.extend(item(SAPLING as i16, 1, sapling as i16));
    }

    let oak = state.id() == LEAVES && kind == 0 || state.id() == LEAVES2 && kind == 1;
    let luck = [0, fortune][rules().handling.fortune_grows_food as usize];
    if oak && !rules().olden.oaks_bear_no_apples && random.below((200 - (10 << luck) * (luck > 0) as i32).max(40)) == 0
    {
        ret.extend(item(items::APPLE, 1, 0));
    }

    ret
}

fn grass_drops(state: BlockState, tool: &Tool, fortune: i32, random: &mut Random) -> Vec<ItemStack> {
    let meta = state.meta();
    let grassy = state.id() == TALL_GRASS || matches!(meta, 2 | 3);
    if state.id() == DOUBLE_PLANT && meta & 8 != 0 {
        return Vec::new();
    }

    if !grassy {
        return itself(state, meta);
    }

    if tool.is(items::SHEARS) {
        return match state.id() {
            TALL_GRASS => itself(state, meta),
            _ => item(TALL_GRASS as i16, 2, meta as i16 - 1),
        };
    }

    let count = 1 + random.below(fortune * 2 + 1);

    item(items::WHEAT_SEEDS, count * (random.below(8) == 0) as i32, 0)
}

fn crop_drops(state: BlockState, fortune: i32, random: &mut Random) -> Vec<ItemStack> {
    let meta = state.meta();
    let luckless = state.id() == POTATOES && !rules().handling.fortune_grows_food;
    let fortune = [fortune, 0][luckless as usize];
    let bonus = |random: &mut Random| (0..3 + fortune).filter(|_| random.below(15) <= 7).count() as i32;
    match state.id() {
        WHEAT if meta >= 7 => {
            let mut ret = item(items::WHEAT, 1, 0);
            ret.extend(item(items::WHEAT_SEEDS, bonus(random), 0));
            ret
        }
        WHEAT => item(items::WHEAT_SEEDS, 1, 0),
        CARROTS => item(items::CARROT, 1 + (meta >= 7) as i32 * bonus(random), 0),
        POTATOES => {
            let mut ret = item(items::POTATO, 1 + (meta >= 7) as i32 * bonus(random), 0);
            if meta >= 7 && random.below(50) == 0 {
                ret.extend(item(items::POISONOUS_POTATO, 1, 0));
            }

            ret
        }
        NETHER_WART if meta >= 3 => item(items::NETHER_WART, random.between(2, 4) + random.below(fortune + 1), 0),
        NETHER_WART => item(items::NETHER_WART, 1, 0),
        COCOA => item(items::DYE, [1, 3][(meta >> 2 >= 2) as usize], 3),
        _ => {
            let seeds = [items::MELON_SEEDS, items::PUMPKIN_SEEDS][(state.id() == PUMPKIN_STEM) as usize];
            let count = (0..3).filter(|_| random.below(15) <= meta as i32).count();

            item(seeds, count as i32, 0)
        }
    }
}

pub fn experience(state: BlockState, random: &mut Random) -> i32 {
    match state.id() {
        blocks::COAL_ORE => random.between(0, 2),
        blocks::DIAMOND_ORE | blocks::EMERALD_ORE => random.between(3, 7),
        blocks::LAPIS_ORE | blocks::QUARTZ_ORE => random.between(2, 5),
        blocks::REDSTONE_ORE | blocks::LIT_REDSTONE_ORE => random.between(1, 5),
        blocks::MOB_SPAWNER => random.between(15, 43),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stems_drop_up_to_three_seeds() {
        let mut random = Random::new(9);
        let mut count = |meta: u8| -> Vec<i32> {
            let stem = BlockState::new(PUMPKIN_STEM, meta);
            let mut seeds = || crop_drops(stem, 0, &mut random).iter().map(|stack| stack.count as i32).sum();

            (0..2000).map(|_| seeds()).collect()
        };
        let (grown, young) = (count(7), count(0));
        assert_eq!(grown.iter().max(), Some(&3));
        assert!((3000..3400).contains(&grown.iter().sum()));
        assert!((300..500).contains(&young.iter().sum()));
    }
}
