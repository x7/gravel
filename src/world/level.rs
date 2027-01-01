use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::position::{BlockPos, Vec3};
use crate::config::World as WorldConfig;
use crate::game::people;
use crate::nbt::{self, Compound, Tag};
use crate::version::{Saves, rules};

#[derive(Clone)]
pub struct Level {
    pub seed: i64,
    pub spawn: Option<BlockPos>,
    pub age: i64,
    pub day_time: i64,
    pub raining: bool,
    pub thundering: bool,
    pub weather_left: i64,
    pub rules: BTreeMap<String, String>,
    pub border: Border,
    pub dragon_spawned: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Border {
    pub x: f64,
    pub z: f64,
    pub size: f64,
    pub target: f64,
    pub time_left: i64,
    pub damage: f64,
    pub buffer: f64,
    pub warning_time: i32,
    pub warning_blocks: i32,
}

impl Default for Border {
    fn default() -> Self {
        Border {
            x: 0.0,
            z: 0.0,
            size: 6.0e7,
            target: 6.0e7,
            time_left: 0,
            damage: 0.2,
            buffer: 5.0,
            warning_time: 15,
            warning_blocks: 5,
        }
    }
}

impl Border {
    pub fn resize(&mut self, target: f64, seconds: i64) {
        self.size = [target, self.size][(seconds > 0) as usize];
        self.target = target;
        self.time_left = seconds * 20;
    }

    pub fn room(&self, pos: Vec3) -> f64 {
        self.size / 2.0 - (pos.x - self.x).abs().max((pos.z - self.z).abs())
    }
}

const RULES: [(&str, &str); 15] = [
    ("commandBlockOutput", "true"),
    ("doDaylightCycle", "true"),
    ("doEntityDrops", "true"),
    ("doFireTick", "true"),
    ("doMobLoot", "true"),
    ("doMobSpawning", "true"),
    ("doTileDrops", "true"),
    ("keepInventory", "false"),
    ("logAdminCommands", "true"),
    ("mobGriefing", "true"),
    ("naturalRegeneration", "true"),
    ("randomTickSpeed", "3"),
    ("reducedDebugInfo", "false"),
    ("sendCommandFeedback", "true"),
    ("showDeathMessages", "true"),
];

fn known_rules() -> impl Iterator<Item = (&'static str, &'static str)> {
    RULES.into_iter().filter(|(name, _)| !rules().missing_game_rules.has(name))
}

impl Level {
    pub fn new(seed: i64) -> Self {
        Level {
            seed,
            spawn: None,
            age: 0,
            day_time: 0,
            raining: false,
            thundering: false,
            weather_left: 12000,
            rules: known_rules().map(|(name, value)| (name.to_string(), value.to_string())).collect(),
            border: Border::default(),
            dragon_spawned: false,
        }
    }

    pub fn rule(&self, name: &str) -> bool {
        let usual = || RULES.iter().find(|(known, _)| *known == name).map(|(_, value)| *value);

        self.rules.get(name).map(String::as_str).or_else(usual) == Some("true")
    }

    pub fn load(folder: &Path) -> io::Result<Option<Level>> {
        let path = folder.join("level.dat");
        if !path.exists() {
            return Ok(None);
        }

        let root = nbt::read_gzip(&fs::read(path)?)?;
        let empty = Compound::new();
        let data = root.compound("Data").unwrap_or(&empty);
        if data.number("DataVersion").is_some() {
            return Err(io::Error::other(
                "this world was made by Minecraft 1.9 or newer, use an older world or another folder",
            ));
        }

        let axis = |name| data.int_or(name, 0) as i32;
        let mut level = Level::new(data.int_or("RandomSeed", 0));
        level.spawn = Some(BlockPos::new(axis("SpawnX"), axis("SpawnY"), axis("SpawnZ")));
        level.age = data.int_or("Time", 0);
        level.day_time = data.int_or("DayTime", level.age);
        let cloudy = |name| data.int_or(name, 0) != 0 && !rules().bare.skies_stay_clear;
        level.raining = cloudy("raining");
        level.thundering = cloudy("thundering");
        level.weather_left = data.int_or("rainTime", 12000);
        for (name, value) in data.compound("GameRules").into_iter().flat_map(Compound::iter) {
            if let Some(value) = value.as_str() {
                level.rules.insert(name.to_string(), value.to_string());
            }
        }

        level.dragon_spawned = data.int_or("DragonSpawned", 0) != 0;
        let size = data.number("BorderSize").unwrap_or(level.border.size);
        level.border = Border {
            x: data.number("BorderCenterX").unwrap_or(0.0),
            z: data.number("BorderCenterZ").unwrap_or(0.0),
            size,
            target: data.number("BorderSizeLerpTarget").unwrap_or(size),
            time_left: data.int_or("BorderSizeLerpTime", 0),
            damage: data.number("BorderDamagePerBlock").unwrap_or(0.2),
            buffer: data.number("BorderSafeZone").unwrap_or(5.0),
            warning_time: data.number("BorderWarningTime").unwrap_or(15.0) as i32,
            warning_blocks: data.number("BorderWarningBlocks").unwrap_or(5.0) as i32,
        };

        Ok(Some(level))
    }

    pub fn save(&self, folder: &Path, world: &WorldConfig) -> io::Result<()> {
        let spawn = self.spawn.unwrap_or_default();
        let mut chosen = Compound::new();
        self.rules.iter().for_each(|(name, value)| chosen.set(name, value.as_str()));
        let (terrain, edition) = [("default", 1), ("flat", 0)][(world.generator == "flat") as usize];
        let (terrain, version) = match rules().saves {
            Saves::Sections => (terrain.to_string(), 19133),
            Saves::Columns | Saves::Files => (terrain.to_uppercase(), 19132),
        };
        let mut data = Compound::new()
            .with("version", version)
            .with("LevelName", world.folder.as_str())
            .with("generatorName", terrain.as_str())
            .with("generatorVersion", edition)
            .with("initialized", true)
            .with("MapFeatures", world.structures)
            .with("RandomSeed", self.seed)
            .with("SpawnX", spawn.x)
            .with("SpawnY", spawn.y)
            .with("SpawnZ", spawn.z)
            .with("Time", self.age)
            .with("DayTime", self.day_time)
            .with("raining", self.raining)
            .with("thundering", self.thundering)
            .with("rainTime", self.weather_left as i32)
            .with("thunderTime", self.weather_left as i32)
            .with("BorderCenterX", self.border.x)
            .with("BorderCenterZ", self.border.z)
            .with("BorderSize", self.border.size)
            .with("BorderSizeLerpTarget", self.border.target)
            .with("BorderSizeLerpTime", self.border.time_left)
            .with("BorderDamagePerBlock", self.border.damage)
            .with("BorderSafeZone", self.border.buffer)
            .with("BorderWarningTime", self.border.warning_time as f64)
            .with("BorderWarningBlocks", self.border.warning_blocks as f64)
            .with("DragonSpawned", self.dragon_spawned)
            .with("GameRules", chosen);
        if rules().one_clock {
            data.set("Time", self.day_time);
            data.remove("DayTime");
        }

        if rules().saves == Saves::Files {
            data.remove("version");
        }

        write_safely(&folder.join("level.dat"), &nbt::write_gzip(&Compound::new().with("Data", data))?)
    }
}

pub fn write_safely(path: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }

    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".new");
    let temporary = PathBuf::from(temporary);
    fs::write(&temporary, data)?;

    fs::rename(temporary, path)
}

pub fn players(folder: &Path) -> PathBuf {
    folder.join(["playerdata", "players"][rules().people_by_name as usize])
}

pub fn read_player(folder: &Path, uuid: u128) -> Option<Compound> {
    let data = fs::read(players(folder).join(format!("{}.dat", people::label(uuid)))).ok()?;

    nbt::read_gzip(&data).ok()
}

pub fn write_player(folder: &Path, uuid: u128, root: &Compound) -> io::Result<()> {
    write_safely(&players(folder).join(format!("{}.dat", people::label(uuid))), &nbt::write_gzip(root)?)
}

pub fn double_list(values: &[f64]) -> Tag {
    Tag::List(values.iter().map(|value| Tag::Double(*value)).collect())
}
