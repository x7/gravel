use std::fs;
use std::path::Path;

use serde::Deserialize;

const DEFAULTS: &str = include_str!("../data/config.toml");

#[derive(Deserialize, Clone)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct Config {
    pub version: String,
    pub address: String,
    pub port: u16,
    pub motd: String,
    pub max_players: usize,
    pub online_mode: bool,
    pub bungeecord: bool,
    pub whitelist: bool,
    pub view_distance: i32,
    pub compression: i32,
    pub gamemode: String,
    pub difficulty: String,
    pub pvp: bool,
    pub hardcore: bool,
    pub allow_flight: bool,
    pub command_blocks: bool,
    pub announce_achievements: bool,
    pub spawn_protection: i32,
    pub idle_minutes: u64,
    pub world: World,
    pub plugins: Plugins,
}

#[derive(Deserialize, Clone, Default)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct Plugins {
    pub java: String,
}

#[derive(Deserialize, Clone)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct World {
    pub folder: String,
    pub generator: String,
    pub seed: String,
    pub structures: bool,
    pub nether: bool,
    pub end: bool,
    pub animals: bool,
    pub monsters: bool,
    pub autosave_minutes: u64,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            version: "1.8.9".into(),
            address: "0.0.0.0".into(),
            port: 25565,
            motd: "A Gravel server".into(),
            max_players: 20,
            online_mode: true,
            bungeecord: false,
            whitelist: false,
            view_distance: 8,
            compression: 256,
            gamemode: "survival".into(),
            difficulty: "normal".into(),
            pvp: true,
            hardcore: false,
            allow_flight: false,
            command_blocks: true,
            announce_achievements: true,
            spawn_protection: 0,
            idle_minutes: 0,
            world: World::default(),
            plugins: Plugins::default(),
        }
    }
}

impl Default for World {
    fn default() -> Self {
        World {
            folder: "world".into(),
            generator: "normal".into(),
            seed: String::new(),
            structures: true,
            nether: true,
            end: true,
            animals: true,
            monsters: true,
            autosave_minutes: 5,
        }
    }
}

pub fn load(path: &Path) -> Result<Config, String> {
    if !path.exists() {
        fs::write(path, DEFAULTS).map_err(|error| format!("Could not write {}: {error}", path.display()))?;
    }

    let text = fs::read_to_string(path).map_err(|error| format!("Could not read {}: {error}", path.display()))?;

    toml::from_str(&text).map_err(|error| format!("{} has a mistake:\n{error}", path.display()))
}

impl Config {
    pub fn difficulty_id(&self) -> u8 {
        let names = ["peaceful", "easy", "normal", "hard"];

        names.iter().position(|name| *name == self.difficulty).unwrap_or(2) as u8
    }

    pub fn seed(&self) -> i64 {
        if self.world.seed.is_empty() {
            return rand::random();
        }

        let hash =
            |text: &str| text.encode_utf16().fold(0i32, |sum, unit| sum.wrapping_mul(31).wrapping_add(unit as i32));

        self.world.seed.parse().unwrap_or_else(|_| hash(&self.world.seed) as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_config_matches_the_defaults() {
        let shipped: Config = toml::from_str(DEFAULTS).unwrap();
        let built_in = Config::default();

        assert_eq!(shipped.port, built_in.port);
        assert_eq!(shipped.view_distance, built_in.view_distance);
        assert_eq!(shipped.world.generator, built_in.world.generator);
    }
}
