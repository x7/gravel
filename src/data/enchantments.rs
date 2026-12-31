use std::sync::LazyLock;

use serde_json::Value;

use super::items::{self, ToolKind};
use super::table;
use crate::version;

pub struct Enchantment {
    pub id: i16,
    pub name: String,
    pub max_level: i16,
    pub weight: i32,
    min: (i32, i32),
    max: (i32, i32),
    pub category: String,
    exclude: Vec<String>,
}

static ENCHANTMENTS: LazyLock<Vec<Enchantment>> = LazyLock::new(|| {
    let list = table(|data| data.enchantments);
    let unknown = version::current().data.unknown_enchantments;
    let entries = list.as_array().unwrap().iter().map(read);

    entries.filter(|enchantment| !unknown.contains(&enchantment.id)).collect()
});

fn read(entry: &Value) -> Enchantment {
    let number = |value: &Value| value.as_i64().unwrap() as i32;
    let cost = |value: &Value| (number(&value["a"]), number(&value["b"]));
    let excluded = entry["exclude"].as_array().into_iter().flatten().filter_map(Value::as_str);

    Enchantment {
        id: number(&entry["id"]) as i16,
        name: entry["name"].as_str().unwrap().to_string(),
        max_level: number(&entry["maxLevel"]) as i16,
        weight: number(&entry["weight"]),
        min: cost(&entry["minCost"]),
        max: cost(&entry["maxCost"]),
        category: entry["category"].as_str().unwrap().to_string(),
        exclude: excluded.map(str::to_string).collect(),
    }
}

impl Enchantment {
    pub fn level_for(&self, power: i32) -> Option<i16> {
        let fits = |level: &i16| {
            let level = *level as i32;
            (self.min.0 * level + self.min.1..=self.max.0 * level + self.max.1).contains(&power)
        };

        (1..=self.max_level).rev().find(fits)
    }

    pub fn fits(&self, item: i16) -> bool {
        let armor = items::armor(item).map(|armor| armor.slot);
        let kind = items::tool(item).map(|(kind, _)| kind);
        match self.category.as_str() {
            "armor" => armor.is_some(),
            "armor_head" => armor == Some(0),
            "armor_chest" => armor == Some(1),
            "armor_feet" => armor == Some(3),
            "weapon" => kind == Some(ToolKind::Sword),
            "digger" => matches!(kind, Some(ToolKind::Pickaxe | ToolKind::Axe | ToolKind::Shovel)),
            "breakable" => items::durability(item) > 0,
            "bow" => item == items::BOW,
            "fishing_rod" => item == items::FISHING_ROD,
            _ => false,
        }
    }

    pub fn fits_by_hand(&self, item: i16) -> bool {
        let kind = items::tool(item).map(|(kind, _)| kind);
        let extra = match self.name.as_str() {
            "sharpness" | "smite" | "bane_of_arthropods" => kind == Some(ToolKind::Axe),
            "efficiency" | "silk_touch" => item == items::SHEARS,
            "thorns" => items::armor(item).is_some(),
            "unbreaking" => items::durability(item) > 0,
            _ => false,
        };

        extra || self.fits(item)
    }

    pub fn rejects(&self, other: &Enchantment) -> bool {
        self.exclude.contains(&other.name)
    }
}

pub fn all() -> &'static [Enchantment] {
    &ENCHANTMENTS
}

pub fn get(id: i16) -> Option<&'static Enchantment> {
    ENCHANTMENTS.iter().find(|enchantment| enchantment.id == id)
}

pub fn find(name: &str) -> Option<&'static Enchantment> {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    if let Ok(id) = name.parse() {
        return get(id);
    }

    ENCHANTMENTS.iter().find(|enchantment| enchantment.name == name)
}
