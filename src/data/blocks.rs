use crate::version::{self, rules};
use std::collections::HashMap;
use std::sync::LazyLock;

use serde_json::Value;

use super::{ids, items, known, table};

ids! { u16;
    AIR = 0, STONE = 1, GRASS = 2, DIRT = 3, COBBLESTONE = 4, PLANKS = 5, SAPLING = 6, BEDROCK = 7,
    FLOWING_WATER = 8, WATER = 9, FLOWING_LAVA = 10, LAVA = 11, SAND = 12, GRAVEL = 13, GOLD_ORE = 14,
    IRON_ORE = 15, COAL_ORE = 16, LOG = 17, LEAVES = 18, SPONGE = 19, GLASS = 20, LAPIS_ORE = 21,
    DISPENSER = 23, SANDSTONE = 24, NOTEBLOCK = 25, BED = 26, GOLDEN_RAIL = 27, DETECTOR_RAIL = 28,
    STICKY_PISTON = 29, WEB = 30, TALL_GRASS = 31, DEAD_BUSH = 32, PISTON = 33, PISTON_HEAD = 34, WOOL = 35,
    PISTON_EXTENSION = 36, YELLOW_FLOWER = 37, RED_FLOWER = 38, BROWN_MUSHROOM = 39, RED_MUSHROOM = 40,
    DOUBLE_STONE_SLAB = 43, STONE_SLAB = 44, TNT = 46, BOOKSHELF = 47, OBSIDIAN = 49,
    TORCH = 50, FIRE = 51, MOB_SPAWNER = 52, OAK_STAIRS = 53, CHEST = 54, REDSTONE_WIRE = 55, DIAMOND_ORE = 56,
    CRAFTING_TABLE = 58, WHEAT = 59, FARMLAND = 60, FURNACE = 61, LIT_FURNACE = 62, STANDING_SIGN = 63,
    WOODEN_DOOR = 64, LADDER = 65, RAIL = 66, WALL_SIGN = 68, LEVER = 69,
    STONE_PRESSURE_PLATE = 70, IRON_DOOR = 71, WOODEN_PRESSURE_PLATE = 72, REDSTONE_ORE = 73,
    LIT_REDSTONE_ORE = 74, UNLIT_REDSTONE_TORCH = 75, REDSTONE_TORCH = 76, STONE_BUTTON = 77, SNOW_LAYER = 78,
    ICE = 79, SNOW = 80, CACTUS = 81, CLAY = 82, REEDS = 83, JUKEBOX = 84, FENCE = 85, PUMPKIN = 86,
    NETHERRACK = 87, SOUL_SAND = 88, GLOWSTONE = 89, PORTAL = 90, LIT_PUMPKIN = 91, CAKE = 92,
    UNPOWERED_REPEATER = 93, POWERED_REPEATER = 94, STAINED_GLASS = 95, TRAPDOOR = 96, MONSTER_EGG = 97,
    BROWN_MUSHROOM_BLOCK = 99, RED_MUSHROOM_BLOCK = 100, IRON_BARS = 101, GLASS_PANE = 102, MELON_BLOCK = 103,
    PUMPKIN_STEM = 104, MELON_STEM = 105, VINE = 106, FENCE_GATE = 107, MYCELIUM = 110, WATERLILY = 111,
    NETHER_BRICK_FENCE = 113, NETHER_WART = 115, ENCHANTING_TABLE = 116, BREWING_STAND = 117, CAULDRON = 118,
    END_PORTAL = 119, END_PORTAL_FRAME = 120, END_STONE = 121, DRAGON_EGG = 122, REDSTONE_LAMP = 123,
    LIT_REDSTONE_LAMP = 124, DOUBLE_WOODEN_SLAB = 125, WOODEN_SLAB = 126, COCOA = 127, EMERALD_ORE = 129,
    ENDER_CHEST = 130, TRIPWIRE_HOOK = 131, TRIPWIRE = 132, COMMAND_BLOCK = 137, BEACON = 138,
    COBBLESTONE_WALL = 139, FLOWER_POT = 140, CARROTS = 141, POTATOES = 142, WOODEN_BUTTON = 143, SKULL = 144,
    ANVIL = 145, TRAPPED_CHEST = 146, LIGHT_PLATE = 147, HEAVY_PLATE = 148, UNPOWERED_COMPARATOR = 149,
    POWERED_COMPARATOR = 150, DAYLIGHT_DETECTOR = 151, REDSTONE_BLOCK = 152, QUARTZ_ORE = 153, HOPPER = 154,
    QUARTZ_BLOCK = 155, ACTIVATOR_RAIL = 157, DROPPER = 158, STAINED_CLAY = 159, STAINED_PANE = 160,
    LEAVES2 = 161, LOG2 = 162, SLIME = 165, BARRIER = 166, IRON_TRAPDOOR = 167, SEA_LANTERN = 169,
    HAY_BLOCK = 170, CARPET = 171, HARDENED_CLAY = 172, PACKED_ICE = 174, DOUBLE_PLANT = 175,
    STANDING_BANNER = 176, WALL_BANNER = 177, DAYLIGHT_DETECTOR_INVERTED = 178, RED_SANDSTONE = 179, DOUBLE_STONE_SLAB2 = 181,
    STONE_SLAB2 = 182, STONE_BRICK = 98, IRON_BLOCK = 42, NETHER_BRICK = 112, GOLD_BLOCK = 41,
    MOSSY_COBBLESTONE = 48, DIAMOND_BLOCK = 57, BRICK_BLOCK = 45, STONE_STAIRS = 67, NETHER_BRICK_STAIRS = 114, EMERALD_BLOCK = 133,
    SANDSTONE_STAIRS = 128, PRISMARINE = 168, STONE_BRICK_STAIRS = 109, BRICK_STAIRS = 108, SPRUCE_STAIRS = 134,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct BlockState(pub u16);

pub struct BlockInfo {
    pub name: String,
    pub hardness: Option<f32>,
    pub resistance: f32,
    pub light: u8,
    pub opacity: u8,
    pub solid: bool,
    pub cube: bool,
    pub needs_tool: bool,
    pub harvest_tools: Vec<i16>,
    pub speeds: HashMap<i16, f32>,
    pub shapes: Vec<Vec<[f64; 6]>>,
}

static BLOCKS: LazyLock<Vec<Option<BlockInfo>>> = LazyLock::new(load);
static LIGHT: LazyLock<[(u8, u8); 256]> = LazyLock::new(|| {
    let mut ret = [(0, 0); 256];
    for (id, block) in BLOCKS.iter().enumerate() {
        let light = block.as_ref().map(|block| (block.light, block.opacity));
        ret[id] = light.unwrap_or_default();
    }

    ret
});

pub const POTTED: [BlockState; 11] = [
    BlockState::new(RED_FLOWER, 0),
    BlockState::new(YELLOW_FLOWER, 0),
    BlockState::new(SAPLING, 0),
    BlockState::new(SAPLING, 1),
    BlockState::new(SAPLING, 2),
    BlockState::new(SAPLING, 3),
    BlockState::new(RED_MUSHROOM, 0),
    BlockState::new(BROWN_MUSHROOM, 0),
    BlockState::new(CACTUS, 0),
    BlockState::new(DEAD_BUSH, 0),
    BlockState::new(TALL_GRASS, 2),
];

impl BlockState {
    pub const AIR: BlockState = BlockState(0);

    pub const fn new(id: u16, meta: u8) -> Self {
        BlockState(id << 4 | (meta & 15) as u16)
    }

    pub const fn id(self) -> u16 {
        self.0 >> 4
    }

    pub const fn meta(self) -> u8 {
        (self.0 & 15) as u8
    }

    pub const fn with_meta(self, meta: u8) -> Self {
        BlockState::new(self.id(), meta)
    }

    pub const fn is_air(self) -> bool {
        self.id() == AIR
    }

    pub fn info(self) -> &'static BlockInfo {
        let info = BLOCKS.get(self.id() as usize).and_then(Option::as_ref);

        info.unwrap_or_else(|| BLOCKS[0].as_ref().unwrap())
    }

    pub fn light(self) -> u8 {
        LIGHT[self.id() as usize & 255].0
    }

    pub fn opacity(self) -> u8 {
        LIGHT[self.id() as usize & 255].1
    }

    pub fn is_water(self) -> bool {
        matches!(self.id(), FLOWING_WATER | WATER)
    }

    pub fn is_lava(self) -> bool {
        matches!(self.id(), FLOWING_LAVA | LAVA)
    }

    pub fn is_liquid(self) -> bool {
        self.is_water() || self.is_lava()
    }

    pub fn is_cube(self) -> bool {
        self.info().cube
    }

    pub fn is_sturdy(self) -> bool {
        match self.id() {
            GLOWSTONE => false,
            TNT => rules().early.leaves_hold_things,
            END_PORTAL_FRAME => rules().handling.frames_hold_things,
            SOUL_SAND | MOB_SPAWNER | SLIME | BARRIER => true,
            _ => self.is_cube(),
        }
    }

    pub fn is_solid(self) -> bool {
        match self.id() {
            SNOW_LAYER | CARPET => false,
            WEB | STANDING_SIGN | WALL_SIGN | STANDING_BANNER | WALL_BANNER => true,
            _ => self.blocks_movement() || self.is_pressure_plate(),
        }
    }

    pub fn is_stairs(self) -> bool {
        matches!(self.id(), 53 | 67 | 108 | 109 | 114 | 128 | 134..=136 | 156 | 163 | 164 | 180)
    }

    pub fn is_double_slab(self) -> bool {
        matches!(self.id(), DOUBLE_STONE_SLAB | DOUBLE_WOODEN_SLAB | DOUBLE_STONE_SLAB2)
    }

    pub fn is_slab(self) -> bool {
        matches!(self.id(), STONE_SLAB | WOODEN_SLAB | STONE_SLAB2)
    }

    pub fn is_door(self) -> bool {
        matches!(self.id(), WOODEN_DOOR | IRON_DOOR | 193..=197)
    }

    pub fn is_fence_gate(self) -> bool {
        matches!(self.id(), FENCE_GATE | 183..=187)
    }

    pub fn is_fence(self) -> bool {
        matches!(self.id(), FENCE | NETHER_BRICK_FENCE | 188..=192)
    }

    pub fn is_pane(self) -> bool {
        matches!(self.id(), IRON_BARS | GLASS_PANE | STAINED_PANE)
    }

    pub fn is_rail(self) -> bool {
        matches!(self.id(), RAIL | GOLDEN_RAIL | DETECTOR_RAIL | ACTIVATOR_RAIL)
    }

    pub fn is_leaves(self) -> bool {
        matches!(self.id(), LEAVES | LEAVES2)
    }

    pub fn is_log(self) -> bool {
        matches!(self.id(), LOG | LOG2)
    }

    pub fn is_climbable(self) -> bool {
        matches!(self.id(), LADDER | VINE)
    }

    pub fn is_pressure_plate(self) -> bool {
        matches!(self.id(), STONE_PRESSURE_PLATE | WOODEN_PRESSURE_PLATE | LIGHT_PLATE | HEAVY_PLATE)
    }

    pub fn is_button(self) -> bool {
        matches!(self.id(), STONE_BUTTON | WOODEN_BUTTON)
    }

    pub fn is_replaceable(self) -> bool {
        match self.id() {
            AIR | FLOWING_WATER | WATER | FLOWING_LAVA | LAVA | FIRE | VINE => true,
            TALL_GRASS | DEAD_BUSH => !rules().olden.tall_grass_stays,
            SNOW_LAYER => self.meta() & 7 == 0,
            DOUBLE_PLANT => matches!(self.meta(), 2 | 3),
            _ => false,
        }
    }

    pub fn blocks_movement(self) -> bool {
        self.info().solid
    }

    pub fn noise(self) -> Noise {
        let name = match self.id() {
            GRASS | SAPLING | SPONGE | LEAVES | TALL_GRASS..=DEAD_BUSH | YELLOW_FLOWER..=RED_MUSHROOM => "grass",
            WHEAT | REEDS | TNT | VINE | WATERLILY | MYCELIUM | NETHER_WART | LEAVES2 | HAY_BLOCK => "grass",
            DOUBLE_PLANT => "grass",
            DIRT | GRAVEL | FARMLAND | CLAY => "gravel",
            SAND | SOUL_SAND => "sand",
            WOOL | CACTUS | CAKE | CARPET => "cloth",
            SNOW | SNOW_LAYER => "snow",
            GLASS | ICE | GLOWSTONE | GLASS_PANE | END_PORTAL_FRAME => "glass",
            REDSTONE_LAMP | LIT_REDSTONE_LAMP | STAINED_GLASS | STAINED_PANE | SEA_LANTERN | PACKED_ICE => "glass",
            GOLDEN_RAIL | DETECTOR_RAIL | RAIL | ACTIVATOR_RAIL | GOLD_BLOCK | IRON_BLOCK | DIAMOND_BLOCK => "metal",
            MOB_SPAWNER | IRON_BARS | EMERALD_BLOCK | REDSTONE_BLOCK | IRON_TRAPDOOR | IRON_DOOR => "metal",
            HOPPER => ["metal", "wood"][rules().handling.hoppers_sound_wooden as usize],
            ANVIL => "anvil",
            SLIME => "slime",
            LADDER => "ladder",
            PLANKS | LOG | LOG2 | BED | BOOKSHELF | TORCH | REDSTONE_TORCH | UNLIT_REDSTONE_TORCH => "wood",
            OAK_STAIRS | CHEST | TRAPPED_CHEST | CRAFTING_TABLE | WOODEN_DOOR | STANDING_SIGN | WALL_SIGN => "wood",
            FENCE | FENCE_GATE | TRAPDOOR | PUMPKIN | LIT_PUMPKIN | MELON_BLOCK | LEVER | WOODEN_BUTTON => "wood",
            DOUBLE_WOODEN_SLAB | WOODEN_SLAB | WOODEN_PRESSURE_PLATE | LIGHT_PLATE | HEAVY_PLATE => "wood",
            UNPOWERED_REPEATER | POWERED_REPEATER | UNPOWERED_COMPARATOR | POWERED_COMPARATOR => "wood",
            BROWN_MUSHROOM_BLOCK | RED_MUSHROOM_BLOCK | DAYLIGHT_DETECTOR | DAYLIGHT_DETECTOR_INVERTED => "wood",
            134..=136 | 163 | 164 | 183..=197 => "wood",
            _ => "stone",
        };

        Noise::of(name)
    }

    pub fn slipperiness(self) -> f64 {
        match self.id() {
            ICE | PACKED_ICE => 0.98,
            SLIME => 0.8,
            _ => 0.6,
        }
    }
}

pub struct Noise {
    pub step: &'static str,
    pub placing: &'static str,
    pub volume: f32,
    pub pitch: f32,
}

impl Noise {
    fn of(name: &str) -> Self {
        let (step, placing) = match name {
            "grass" => ("step.grass", "dig.grass"),
            "gravel" => ("step.gravel", "dig.gravel"),
            "sand" => ("step.sand", "dig.sand"),
            "cloth" => ("step.cloth", "dig.cloth"),
            "snow" => ("step.snow", "dig.snow"),
            "wood" => ("step.wood", "dig.wood"),
            "ladder" => ("step.ladder", "dig.wood"),
            "glass" => ("step.stone", "step.stone"),
            "anvil" => ("step.anvil", "random.anvil_land"),
            "slime" => ("mob.slime.small", "mob.slime.big"),
            _ => ("step.stone", "dig.stone"),
        };

        Noise {
            step,
            placing,
            volume: [1.0, 0.3][(name == "anvil") as usize],
            pitch: [1.0, 1.5][(name == "metal") as usize],
        }
    }
}

fn opacity(id: u16) -> u8 {
    match id {
        WEB => !rules().basics.woolly_webs as u8,
        LEAVES | LEAVES2 => 1,
        FLOWING_WATER | WATER | ICE => 3,
        AIR | SAPLING | GLASS | BED | GOLDEN_RAIL | DETECTOR_RAIL | STICKY_PISTON => 0,
        FLOWING_LAVA | LAVA => 0,
        TALL_GRASS..=PISTON_HEAD | PISTON_EXTENSION..=RED_MUSHROOM => 0,
        TORCH..=MOB_SPAWNER | CHEST | REDSTONE_WIRE | WHEAT => 0,
        STANDING_SIGN..=RAIL | WALL_SIGN..=WOODEN_PRESSURE_PLATE => 0,
        UNLIT_REDSTONE_TORCH..=SNOW_LAYER | CACTUS | REEDS | FENCE | PORTAL => 0,
        CAKE..=TRAPDOOR | IRON_BARS | GLASS_PANE => 0,
        PUMPKIN_STEM..=FENCE_GATE | WATERLILY | NETHER_BRICK_FENCE => 0,
        NETHER_WART..=END_PORTAL_FRAME | DRAGON_EGG | COCOA => 0,
        ENDER_CHEST..=TRIPWIRE | BEACON..=POTATOES => 0,
        WOODEN_BUTTON..=DAYLIGHT_DETECTOR | HOPPER | ACTIVATOR_RAIL => 0,
        STAINED_PANE | SLIME..=IRON_TRAPDOOR | CARPET => 0,
        DOUBLE_PLANT..=DAYLIGHT_DETECTOR_INVERTED | 183..=197 => 0,
        _ => 15,
    }
}

fn emitted_light(id: u16, listed: u8) -> u8 {
    match id {
        FURNACE | REDSTONE_ORE | UNLIT_REDSTONE_TORCH | REDSTONE_LAMP | RED_MUSHROOM => 0,
        PORTAL => 11,
        END_PORTAL => 15,
        POWERED_REPEATER | POWERED_COMPARATOR => 9,
        _ => listed,
    }
}

fn is_cube(id: u16) -> bool {
    let state = BlockState::new(id, 0);
    let full = !state.is_stairs() && !state.is_slab() && !matches!(id, FARMLAND | SOUL_SAND);

    if id == WEB {
        return rules().basics.woolly_webs;
    }

    let leafy = id == LEAVES && rules().early.leaves_hold_things;

    leafy || full && opacity(id) == 15 && !matches!(id, REDSTONE_BLOCK)
}

fn read_shapes(collisions: &Value, name: &str) -> Vec<Vec<[f64; 6]>> {
    let boxes = |index: &Value| -> Vec<[f64; 6]> {
        let key = index.as_i64().unwrap_or(0).to_string();
        let list = collisions["shapes"][&key].as_array().cloned().unwrap_or_default();

        list.iter().map(|values| std::array::from_fn(|idx| values[idx].as_f64().unwrap_or(0.0))).collect()
    };

    match &collisions["blocks"][name] {
        Value::Array(list) => list.iter().map(boxes).collect(),
        single => vec![boxes(single)],
    }
}

fn own_speeds(block: u16) -> impl Iterator<Item = (i16, f32)> {
    let own = version::current().data.own_speeds;
    let tools = (items::IRON_SHOVEL..=items::GOLDEN_HOE).filter_map(|id| Some((id, items::tool(id)?)));

    tools.filter_map(move |(id, (kind, tier))| Some((id, own(kind, block, tier.speed())?)))
}

fn pickaxes() -> impl Iterator<Item = i16> {
    let digs = |id: &i16| items::tool(*id).is_some_and(|(kind, _)| kind == items::ToolKind::Pickaxe);

    (items::IRON_SHOVEL..=items::GOLDEN_HOE).filter(digs)
}

fn read_block(entry: &Value, speeds: &Value, collisions: &Value) -> BlockInfo {
    let id = entry["id"].as_u64().unwrap() as u16;
    let name = entry["name"].as_str().unwrap().to_string();
    let material = entry["material"].as_str().unwrap_or("");
    let hardness = entry["hardness"].as_f64().map(|value| value as f32);
    let tools = entry["harvestTools"].as_object();
    let listed = entry["resistance"].as_f64().unwrap_or(0.0) as f32;
    let resistance = match listed == 0.0 {
        true => hardness.unwrap_or(3_600_000.0),
        false => listed,
    };
    let speeds = speeds[material].as_object().into_iter().flatten();
    let listed = speeds.map(|(tool, speed)| (tool.parse().unwrap(), speed.as_f64().unwrap() as f32));

    BlockInfo {
        shapes: read_shapes(collisions, &name),
        name,
        hardness: hardness.filter(|value| *value >= 0.0),
        resistance,
        light: emitted_light(id, entry["emitLight"].as_u64().unwrap_or(0) as u8),
        opacity: opacity(id),
        solid: entry["boundingBox"] == "block",
        cube: is_cube(id),
        needs_tool: tools.is_some(),
        harvest_tools: tools.into_iter().flatten().filter_map(|tool| tool.0.parse().ok()).collect(),
        speeds: listed.chain(own_speeds(id)).collect(),
    }
}

fn load() -> Vec<Option<BlockInfo>> {
    let (list, speeds, collisions) =
        (table(|data| data.blocks), table(|data| data.materials), table(|data| data.shapes));
    let mut ret: Vec<Option<BlockInfo>> = (0..256).map(|_| None).collect();
    for entry in known(&list) {
        let id = entry["id"].as_u64().unwrap() as usize;
        ret[id] = Some(read_block(entry, &speeds, &collisions));
    }

    for (id, hardness) in version::current().data.own_hardness {
        if let Some(block) = &mut ret[*id as usize] {
            block.hardness = Some(*hardness);
            block.needs_tool &= *hardness > 0.0;
            block.resistance = [block.resistance, 0.0][(*hardness == 0.0) as usize];
        }
    }

    for id in version::current().data.needs_pickaxe {
        if let Some(block) = &mut ret[*id as usize] {
            block.needs_tool = true;
            block.harvest_tools = pickaxes().collect();
        }
    }

    for (id, boxes) in version::current().data.own_boxes {
        if let Some(block) = &mut ret[*id as usize] {
            block.shapes = boxes.iter().map(|list| list.to_vec()).collect();
        }
    }

    ret
}

pub fn exists(id: u16) -> bool {
    BLOCKS.get(id as usize).is_some_and(Option::is_some)
}

pub fn find(name: &str) -> Option<u16> {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    let index = BLOCKS.iter().position(|block| block.as_ref().is_some_and(|block| block.name == name));

    index.map(|id| id as u16)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::items;

    const BEFORE_1_4: [&str; 12] = [
        "1.3.2", "1.2.5", "1.2.3", "1.1", "1.0", "b1.8.1", "b1.7.3", "b1.6.6", "b1.5_01", "b1.4_01", "b1.3_01",
        "b1.2_01",
    ];

    fn speed(tool: i16, block: u16) -> f32 {
        BlockState::new(block, 0).info().speeds.get(&tool).copied().unwrap_or(1.0)
    }

    #[test]
    fn tools_dig_as_fast_as_in_the_real_game() {
        let name = version::current().name;
        let slabs =
            [6.0, 1.0][(name.starts_with("b1.") || name.starts_with("1.7") || name.starts_with("1.8")) as usize];
        let sword = [1.0, 1.5][BEFORE_1_4.contains(&name) as usize];
        assert_eq!(speed(items::IRON_SWORD, STONE), sword);
        assert_eq!(speed(items::IRON_AXE, STONE_SLAB), slabs);
        assert_eq!(speed(items::SHEARS, LEAVES), 15.0);
        assert_eq!(speed(items::SHEARS, WOOL), 5.0);
    }

    #[test]
    fn stairs_are_as_strong_as_their_blocks() {
        let pairs = [
            (OAK_STAIRS, PLANKS),
            (STONE_STAIRS, COBBLESTONE),
            (BRICK_STAIRS, BRICK_BLOCK),
        ];
        for (stairs, whole) in pairs.into_iter().filter(|(stairs, _)| exists(*stairs)) {
            let [stairs, whole] = [stairs, whole].map(|id| BlockState::new(id, 0).info().resistance);
            assert_eq!(stairs, whole);
        }
    }
}
