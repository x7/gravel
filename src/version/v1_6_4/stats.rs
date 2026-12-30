use crate::data::items;

const OLD_ACHIEVEMENTS: [&str; 27] = [
    "openInventory",
    "mineWood",
    "buildWorkBench",
    "buildPickaxe",
    "buildFurnace",
    "acquireIron",
    "buildHoe",
    "makeBread",
    "bakeCake",
    "buildBetterPickaxe",
    "cookFish",
    "onARail",
    "buildSword",
    "killEnemy",
    "killCow",
    "flyPig",
    "snipeSkeleton",
    "diamonds",
    "portal",
    "ghast",
    "blazeRod",
    "potion",
    "theEnd",
    "theEnd2",
    "enchantments",
    "overkill",
    "bookcase",
];

const FIRST_ACHIEVEMENT: i32 = 0x50_0000;

fn grouped(name: &str) -> Option<i32> {
    let (group, item) = name.split_once(".minecraft.")?;
    let first = match group {
        "mineBlock" => 0x100_0000,
        "craftItem" => 0x101_0000,
        "useItem" => 0x102_0000,
        "breakItem" => 0x103_0000,
        _ => return None,
    };

    Some(first + items::find(item)? as i32)
}

pub fn number(name: &str) -> Option<i32> {
    if let Some(name) = name.strip_prefix("achievement.") {
        let idx = OLD_ACHIEVEMENTS.iter().position(|known| *known == name)?;
        return Some(FIRST_ACHIEVEMENT + idx as i32);
    }

    let name = name.strip_prefix("stat.")?;

    match name {
        "damageDealt" => Some(2020),
        "damageTaken" => Some(2021),
        "deaths" => Some(2022),
        "mobKills" => Some(2023),
        "playerKills" => Some(2024),
        "fishCaught" => Some(2025),
        _ => grouped(name),
    }
}
