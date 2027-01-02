use bytes::Bytes;

use crate::data::blocks;
use crate::item::{Slot, slots_from_nbt, slots_to_nbt};
use crate::nbt::{Compound, Tag};
use crate::text;
use crate::version::{rules, wire};
use crate::world::position::BlockPos;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ContainerKind {
    Chest,
    Dispenser,
    Dropper,
    Hopper,
}

#[derive(Clone, Debug)]
pub struct Container {
    pub kind: ContainerKind,
    pub slots: Vec<Slot>,
    pub name: Option<String>,
    pub cooldown: i32,
    pub viewers: u8,
}

#[derive(Clone, Debug, Default)]
pub struct Furnace {
    pub slots: Vec<Slot>,
    pub name: Option<String>,
    pub burning: i32,
    pub burn_total: i32,
    pub cooked: i32,
}

#[derive(Clone, Debug, Default)]
pub struct Brewing {
    pub slots: Vec<Slot>,
    pub time_left: i32,
    pub ingredient: i16,
}

#[derive(Clone, Debug)]
pub enum BlockEntity {
    Container(Container),
    Furnace(Furnace),
    Brewing(Brewing),
    Sign([String; 4]),
    Other { id: String, data: Compound },
}

impl ContainerKind {
    fn id(self) -> &'static str {
        match self {
            ContainerKind::Chest => "Chest",
            ContainerKind::Dispenser => "Trap",
            ContainerKind::Dropper => "Dropper",
            ContainerKind::Hopper => "Hopper",
        }
    }

    pub fn size(self) -> usize {
        match self {
            ContainerKind::Chest => 27,
            ContainerKind::Hopper => 5,
            _ => 9,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            ContainerKind::Chest => "container.chest",
            ContainerKind::Dispenser => "container.dispenser",
            ContainerKind::Dropper => "container.dropper",
            ContainerKind::Hopper => "container.hopper",
        }
    }

    pub fn window(self) -> &'static str {
        match self {
            ContainerKind::Chest => "minecraft:chest",
            ContainerKind::Dispenser => "minecraft:dispenser",
            ContainerKind::Dropper => "minecraft:dropper",
            ContainerKind::Hopper => "minecraft:hopper",
        }
    }
}

const SIGN_LINES: [&str; 4] = ["Text1", "Text2", "Text3", "Text4"];

fn read_line(saved: Option<&str>) -> String {
    let saved = saved.unwrap_or("");
    match (rules().plain_texts, saved) {
        (true, _) => text::json(saved),
        (false, "" | "null") => "\"\"".to_string(),
        _ => saved.to_string(),
    }
}

fn write_line(line: &str) -> String {
    match rules().plain_texts {
        true => text::legacy_from_json(line),
        false => line.to_string(),
    }
}

fn fill(size: usize, compound: &Compound) -> Vec<Slot> {
    let mut slots = vec![None; size];
    for (index, stack) in slots_from_nbt(compound.list("Items")) {
        if let Some(slot) = slots.get_mut(index as usize) {
            *slot = Some(stack);
        }
    }

    slots
}

fn items(slots: &[Slot]) -> Tag {
    slots_to_nbt(slots.iter().enumerate().map(|(idx, slot)| (idx as i8, slot)))
}

impl BlockEntity {
    pub fn container(kind: ContainerKind, name: Option<String>) -> Self {
        BlockEntity::Container(Container {
            kind,
            slots: vec![None; kind.size()],
            name,
            cooldown: 0,
            viewers: 0,
        })
    }

    pub fn for_block(block: u16, name: Option<String>) -> Option<Self> {
        let other = |id: &str| BlockEntity::Other {
            id: id.to_string(),
            data: Compound::new(),
        };
        let ret = match block {
            blocks::CHEST | blocks::TRAPPED_CHEST => BlockEntity::container(ContainerKind::Chest, name),
            blocks::DISPENSER => BlockEntity::container(ContainerKind::Dispenser, name),
            blocks::DROPPER => BlockEntity::container(ContainerKind::Dropper, name),
            blocks::HOPPER => BlockEntity::container(ContainerKind::Hopper, name),
            blocks::FURNACE | blocks::LIT_FURNACE => BlockEntity::Furnace(Furnace {
                slots: vec![None; 3],
                name,
                ..Furnace::default()
            }),
            blocks::BREWING_STAND => BlockEntity::Brewing(Brewing {
                slots: vec![None; 4],
                ..Brewing::default()
            }),
            blocks::STANDING_SIGN | blocks::WALL_SIGN => BlockEntity::Sign(Default::default()),
            blocks::ENCHANTING_TABLE => other("EnchantTable"),
            blocks::ENDER_CHEST => other("EnderChest"),
            blocks::BEACON => other("Beacon"),
            blocks::MOB_SPAWNER => other("MobSpawner"),
            blocks::SKULL => other("Skull"),
            blocks::FLOWER_POT if !rules().pots_are_numbered => other("FlowerPot"),
            blocks::JUKEBOX if !rules().early.jukeboxes_keep_no_data => other("RecordPlayer"),
            blocks::NOTEBLOCK => other("Music"),
            blocks::STANDING_BANNER | blocks::WALL_BANNER => other("Banner"),
            blocks::COMMAND_BLOCK => other("Control"),
            blocks::UNPOWERED_COMPARATOR | blocks::POWERED_COMPARATOR => other("Comparator"),
            blocks::DAYLIGHT_DETECTOR | blocks::DAYLIGHT_DETECTOR_INVERTED => other("DLDetector"),
            blocks::END_PORTAL => other("Airportal"),
            _ => return None,
        };

        Some(ret)
    }

    pub fn from_nbt(compound: &Compound) -> Option<(BlockPos, BlockEntity)> {
        let axis = |name| compound.int(name).map(|value| value as i32);
        let pos = BlockPos::new(axis("x")?, axis("y")?, axis("z")?);
        let name = compound.string("CustomName").map(str::to_string);
        let number = |name| compound.int_or(name, 0) as i32;
        let container = |kind: ContainerKind| {
            BlockEntity::Container(Container {
                kind,
                slots: fill(kind.size(), compound),
                name: name.clone(),
                cooldown: number("TransferCooldown"),
                viewers: 0,
            })
        };
        let entity = match compound.string("id")? {
            "Chest" => container(ContainerKind::Chest),
            "Trap" => container(ContainerKind::Dispenser),
            "Dropper" => container(ContainerKind::Dropper),
            "Hopper" => container(ContainerKind::Hopper),
            "Furnace" => {
                let slots = fill(3, compound);
                let fuel = slots[1].as_ref().map_or(0, crate::data::smelting::burn_time);
                BlockEntity::Furnace(Furnace {
                    slots,
                    name,
                    burning: number("BurnTime"),
                    burn_total: fuel.max(number("BurnTime")),
                    cooked: number("CookTime"),
                })
            }
            "Cauldron" => BlockEntity::Brewing(Brewing {
                slots: fill(4, compound),
                time_left: number("BrewTime"),
                ingredient: 0,
            }),
            "Sign" => BlockEntity::Sign(SIGN_LINES.map(|line| read_line(compound.string(line)))),
            id => BlockEntity::Other {
                id: id.to_string(),
                data: compound.clone(),
            },
        };

        Some((pos, entity))
    }

    pub fn to_nbt(&self, pos: BlockPos) -> Compound {
        let mut ret = match self {
            BlockEntity::Container(container) => Compound::new()
                .with("id", container.kind.id())
                .with("Items", items(&container.slots))
                .with("TransferCooldown", container.cooldown),
            BlockEntity::Furnace(furnace) => Compound::new()
                .with("id", "Furnace")
                .with("Items", items(&furnace.slots))
                .with("BurnTime", furnace.burning as i16)
                .with("CookTime", furnace.cooked as i16)
                .with("CookTimeTotal", 200i16),
            BlockEntity::Brewing(brewing) => Compound::new()
                .with("id", "Cauldron")
                .with("Items", items(&brewing.slots))
                .with("BrewTime", brewing.time_left as i16),
            BlockEntity::Sign(lines) => {
                let named = lines.iter().zip(SIGN_LINES);
                named.fold(Compound::new().with("id", "Sign"), |sign, (line, name)| sign.with(name, write_line(line)))
            }
            BlockEntity::Other { id, data } => data.clone().with("id", id.as_str()),
        };
        if let Some(name) = self.name() {
            ret.set("CustomName", name);
        }

        ret.with("x", pos.x).with("y", pos.y).with("z", pos.z)
    }

    pub fn slots_kind(&self) -> Option<&'static str> {
        match self {
            BlockEntity::Container(container) => Some(container.kind.id()),
            BlockEntity::Furnace(_) => Some("Furnace"),
            _ => None,
        }
    }

    pub fn name(&self) -> Option<&str> {
        match self {
            BlockEntity::Container(container) => container.name.as_deref(),
            BlockEntity::Furnace(furnace) => furnace.name.as_deref(),
            _ => None,
        }
    }

    pub fn slots(&self) -> Option<&Vec<Slot>> {
        match self {
            BlockEntity::Container(container) => Some(&container.slots),
            BlockEntity::Furnace(furnace) => Some(&furnace.slots),
            BlockEntity::Brewing(brewing) => Some(&brewing.slots),
            _ => None,
        }
    }

    pub fn slots_mut(&mut self) -> Option<&mut Vec<Slot>> {
        match self {
            BlockEntity::Container(container) => Some(&mut container.slots),
            BlockEntity::Furnace(furnace) => Some(&mut furnace.slots),
            BlockEntity::Brewing(brewing) => Some(&mut brewing.slots),
            _ => None,
        }
    }

    pub fn packet(&self, pos: BlockPos) -> Option<Bytes> {
        if rules().primal.players_keep_their_items {
            return Some(wire().block_entity(pos, 0, &self.to_nbt(pos)));
        }

        let BlockEntity::Other { id, .. } = self else {
            let BlockEntity::Sign(lines) = self else {
                return None;
            };
            let filled = lines.clone().map(|line| match line.is_empty() {
                true => text::json(""),
                false => line,
            });
            return Some(wire().sign(pos, &filled));
        };

        let action = match id.as_str() {
            "MobSpawner" => 1,
            "Control" => 2,
            "Beacon" => 3,
            "Skull" => 4,
            "FlowerPot" => 5,
            "Banner" => 6,
            _ => return None,
        };

        Some(wire().block_entity(pos, action, &self.to_nbt(pos)))
    }
}
