use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use serde_json::{Map, Value, json};

use super::Game;
use super::combat::Damage;
use super::mob::{self, MobKind};
use super::player::Player;
use super::window::WindowKind;
use crate::data::blocks;
use crate::data::items::{self, Tier, ToolKind};
use crate::game::people;
use crate::log;
use crate::refused;
use crate::version::{rules, wire};
use crate::world::Dimension;
use crate::world::level::write_safely;
use crate::world::position::Vec3;

const VISITED: &str = "gravel.biome.";
const EXPLORED: [u8; 18] = [0, 1, 2, 3, 4, 5, 6, 7, 11, 12, 14, 16, 21, 27, 29, 30, 35, 37];

pub const ACHIEVEMENTS: [(&str, &str); 34] = [
    ("openInventory", ""),
    ("mineWood", "openInventory"),
    ("buildWorkBench", "mineWood"),
    ("buildPickaxe", "buildWorkBench"),
    ("buildFurnace", "buildPickaxe"),
    ("acquireIron", "buildFurnace"),
    ("buildHoe", "buildWorkBench"),
    ("makeBread", "buildHoe"),
    ("bakeCake", "buildHoe"),
    ("buildBetterPickaxe", "buildPickaxe"),
    ("cookFish", "buildFurnace"),
    ("onARail", "acquireIron"),
    ("buildSword", "buildWorkBench"),
    ("killEnemy", "buildSword"),
    ("killCow", "buildSword"),
    ("flyPig", "killCow"),
    ("snipeSkeleton", "killEnemy"),
    ("diamonds", "acquireIron"),
    ("diamondsToYou", "diamonds"),
    ("portal", "diamonds"),
    ("ghast", "portal"),
    ("blazeRod", "portal"),
    ("potion", "blazeRod"),
    ("theEnd", "blazeRod"),
    ("theEnd2", "theEnd"),
    ("enchantments", "diamonds"),
    ("overkill", "enchantments"),
    ("bookcase", "enchantments"),
    ("breedCow", "killCow"),
    ("spawnWither", "theEnd2"),
    ("killWither", "spawnWither"),
    ("fullBeacon", "killWither"),
    ("exploreAllBiomes", "theEnd"),
    ("overpowered", "buildBetterPickaxe"),
];

pub fn parent_of(name: &str) -> Option<&'static str> {
    ACHIEVEMENTS.iter().find(|entry| entry.0 == name).map(|entry| entry.1)
}

fn item_stat(name: &str) -> Option<(&str, &str)> {
    let start = name.match_indices('.').nth(1)?.0 + 1;

    name.starts_with("stat.").then(|| name.split_at(start))
}

pub fn saved_name(name: &str) -> String {
    let numbered = || {
        let (group, item) = item_stat(name).filter(|_| rules().numbered_saves)?;
        let id = items::find(item.strip_prefix("minecraft.")?)?;
        Some(format!("{group}{id}"))
    };

    numbered().unwrap_or_else(|| name.to_string())
}

pub fn full_name(name: &str) -> String {
    let named = || {
        let (group, id) = item_stat(name)?;
        Some(format!("{group}minecraft.{}", items::name(id.parse().ok()?)))
    };

    named().unwrap_or_else(|| name.to_string())
}

pub fn is_stat(name: &str) -> bool {
    const GROUPS: [&str; 6] = [
        "mineBlock",
        "craftItem",
        "useItem",
        "breakItem",
        "killEntity",
        "entityKilledBy",
    ];

    if let Some(name) = name.strip_prefix("achievement.") {
        return parent_of(name).is_some();
    }

    let Some(name) = name.strip_prefix("stat.") else {
        return false;
    };

    match name.split_once('.') {
        Some((group, rest)) => GROUPS.contains(&group) && !rest.is_empty(),
        None => !name.is_empty() && name.chars().all(|letter| letter.is_ascii_alphanumeric()),
    }
}

impl Game {
    fn stats_file(&self, player: &Player) -> PathBuf {
        self.folder.join("stats").join(format!("{}.json", people::label(player.profile.uuid)))
    }

    pub fn load_stats(&self, player: &Player) -> BTreeMap<String, i32> {
        let saved = fs::read(self.stats_file(player)).ok();
        let saved: Map<String, Value> = saved.and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or_default();
        let number = |value: &Value| value.as_i64().or(value["value"].as_i64()).unwrap_or(0) as i32;

        saved.iter().map(|(name, value)| (full_name(name), number(value))).collect()
    }

    pub fn save_stats(&self, player: &Player) {
        let named: BTreeMap<String, i32> =
            player.stats.iter().map(|(name, value)| (saved_name(name), *value)).collect();
        let data = serde_json::to_vec(&named).unwrap();
        if let Err(error) = write_safely(&self.stats_file(player), &data) {
            log::error(&format!("Could not save the statistics of {}: {error}", player.name()));
        }
    }

    pub fn send_stats(&self, id: i32) {
        let player = &self.players[&id];
        let known = player.stats.iter().filter(|(name, _)| !name.starts_with("gravel."));
        let stats: Vec<(&str, i32)> = known.map(|(name, value)| (name.as_str(), *value)).collect();
        player.send(wire().statistics(&stats));
    }

    pub fn count_stat(&mut self, id: i32, name: &str, amount: i32) {
        let Some(player) = self.players.get_mut(&id).filter(|_| amount != 0) else {
            return;
        };

        let before = player.stats.get(name).copied().unwrap_or(0);
        if refused!(self, "statistic", id, name, before, before.saturating_add(amount)) {
            return;
        }

        let player = self.players.get_mut(&id).unwrap();
        player.send(wire().gained(name, amount));
        match player.stats.get_mut(name) {
            Some(value) => *value = value.saturating_add(amount),
            None => {
                player.stats.insert(name.to_string(), amount);
            }
        }

        if self.keeps_score() {
            let holder = self.players[&id].name().to_string();
            self.bump_criteria(&holder, name, amount);
        }
    }

    pub fn count_item(&mut self, id: i32, group: &str, item: i16, amount: i32) {
        self.count_stat(id, &format!("stat.{group}.minecraft.{}", items::name(item)), amount);
    }

    pub fn has_earned(&self, id: i32, achievement: &str) -> bool {
        let player = self.players.get(&id);

        player.is_some_and(|player| player.stats.get(&format!("achievement.{achievement}")).is_some_and(|got| *got > 0))
    }

    pub fn award(&mut self, id: i32, achievement: &str) {
        let name = format!("achievement.{achievement}");
        if rules().clients_keep_stats {
            self.count_stat(id, &name, 1);
            return;
        }

        let parent = parent_of(achievement).unwrap_or("");
        let ready = parent.is_empty() || self.has_earned(id, parent);
        if !self.players.contains_key(&id) || !ready || self.has_earned(id, achievement) {
            return;
        }

        if refused!(self, "achievement", id, achievement) {
            return;
        }

        self.count_stat(id, &name, 1);
        self.players[&id].send(wire().statistics(&[(&name, 1)]));
        if !self.config.announce_achievements {
            return;
        }

        let badge = json!({ "text": "[", "color": "green", "extra": [{ "translate": name }, "]"] });
        let who = crate::text::component(&self.styled_name(id));
        let line = json!({ "translate": "chat.type.achievement", "with": [who, badge] });
        log::info(&format!("{} earned the achievement {achievement}", self.players[&id].name()));
        self.send_all(wire().raw_chat(&line.to_string(), 0));
    }

    pub fn take_achievement(&mut self, id: i32, achievement: &str) {
        let mut lost = vec![achievement.to_string()];
        let mut idx = 0;
        while idx < lost.len() {
            let children = ACHIEVEMENTS.iter().filter(|entry| entry.1 == lost[idx]).map(|entry| entry.0.to_string());
            lost.extend(children.collect::<Vec<_>>());
            idx += 1;
        }

        let player = self.players.get_mut(&id).unwrap();
        for name in lost {
            player.stats.insert(format!("achievement.{name}"), 0);
        }

        self.send_stats(id);
    }

    pub fn count_kill(&mut self, target: i32, attacker: Option<i32>, kind: MobKind) {
        let Some(killer) = attacker.filter(|attacker| self.players.contains_key(attacker)) else {
            return;
        };

        self.score_kill(killer, target);
        self.count_stat(killer, "stat.mobKills", 1);
        self.count_stat(killer, &format!("stat.killEntity.{}", mob::info_of(kind).name), 1);
        let hostile = mob::info_of(kind).hostile;
        match kind {
            MobKind::Cow => self.award(killer, "killCow"),
            MobKind::Wither => self.award(killer, "killWither"),
            MobKind::Dragon => self.award(killer, "theEnd2"),
            _ => {}
        }

        if hostile {
            self.award(killer, "killEnemy");
        }

        let far = self.body(target).zip(self.body(killer)).is_some_and(|(target, killer)| {
            let (x, z) = (target.pos.x - killer.pos.x, target.pos.z - killer.pos.z);
            x * x + z * z >= 2500.0
        });
        if kind == MobKind::Skeleton && far && !self.players[&killer].holds(items::DIAMOND_SWORD) {
            self.award(killer, "snipeSkeleton");
        }
    }

    pub fn score_death(&mut self, id: i32, damage: &Damage) {
        let holder = self.holder_name(id);
        let killer = damage.attacker.filter(|killer| *killer != id);
        self.count_stat(id, "stat.deaths", 1);
        self.bump_criteria(&holder, "deathCount", 1);
        self.players.get_mut(&id).unwrap().stats.insert("stat.timeSinceDeath".into(), 0);
        let Some(killer) = killer else {
            return;
        };

        if self.players.contains_key(&killer) {
            self.count_stat(killer, "stat.playerKills", 1);
            return self.score_kill(killer, id);
        }

        if let Some(entity) = self.entities.get(&killer) {
            let name = format!("stat.entityKilledBy.{}", entity.kind.name());
            self.count_stat(id, &name, 1);
        }
    }

    pub fn note_pickup(&mut self, id: i32, item: i16, count: u8, owner: Option<i32>) {
        self.count_item(id, "pickup", item, count as i32);
        match item {
            items::LEATHER => self.award(id, "killCow"),
            items::BLAZE_ROD => self.award(id, "blazeRod"),
            items::DIAMOND => {
                self.award(id, "diamonds");
                owner.filter(|owner| *owner != id).into_iter().for_each(|owner| self.award(owner, "diamondsToYou"));
            }
            _ if matches!(item as u16, blocks::LOG | blocks::LOG2) => self.award(id, "mineWood"),
            _ => {}
        }
    }

    pub fn note_crafting(&mut self, id: i32) {
        let player = &self.players[&id];
        let grid = player.window.as_ref().is_none_or(|window| window.kind == WindowKind::Crafting);
        let Some(result) = player.result.clone().filter(|_| grid) else {
            return;
        };

        self.count_item(id, "craftItem", result.id, result.count as i32);
        let goal = match (items::tool(result.id), result.id) {
            (Some((ToolKind::Pickaxe, Tier::Wood)), _) => "buildPickaxe",
            (Some((ToolKind::Pickaxe, _)), _) => "buildBetterPickaxe",
            (Some((ToolKind::Hoe, _)), _) => "buildHoe",
            (Some((ToolKind::Sword, _)), _) => "buildSword",
            (_, items::BREAD) => "makeBread",
            (_, items::CAKE) => "bakeCake",
            (_, items::GOLDEN_APPLE) if result.damage == 1 => "overpowered",
            (_, other) => match other as u16 {
                blocks::CRAFTING_TABLE => "buildWorkBench",
                blocks::FURNACE => "buildFurnace",
                blocks::ENCHANTING_TABLE => "enchantments",
                blocks::BOOKSHELF => "bookcase",
                _ => return,
            },
        };
        self.award(id, goal);
    }

    pub fn count_time(&mut self, id: i32) {
        let sneaking = self.players[&id].sneaking;
        self.count_stat(id, "stat.playOneMinute", 1);
        self.count_stat(id, "stat.timeSinceDeath", 1);
        self.count_stat(id, "stat.sneakTime", sneaking as i32);
        self.count_ride(id);
        if self.tick % 100 == id as i64 % 100 {
            self.note_biome(id);
        }
    }

    fn count_ride(&mut self, id: i32) {
        let body = &self.players[&id].body;
        let pos = body.pos;
        let vehicle = body.vehicle.and_then(|vehicle| self.entities.get(&vehicle));
        let on_rail = vehicle.is_some_and(|vehicle| vehicle.kind.name().starts_with("Minecart"));
        let ride = self.players[&id].ride.filter(|_| vehicle.is_some());
        let next = vehicle.map(|_| (ride.map_or(pos, |ride| ride.0), pos));
        if let Some((start, last)) = ride {
            self.count_steps(id, last);
            if on_rail && (pos - start).horizontal() >= 1000.0 {
                self.award(id, "onARail");
            }
        }

        self.players.get_mut(&id).unwrap().ride = next;
    }

    fn note_biome(&mut self, id: i32) {
        let body = &self.players[&id].body;
        if body.dimension != Dimension::Overworld || self.has_earned(id, "exploreAllBiomes") {
            return;
        }

        let biome = self.world(body.dimension).biome(body.block().x, body.block().z);
        let player = self.players.get_mut(&id).unwrap();
        player.stats.insert(format!("{VISITED}{biome}"), 1);
        if EXPLORED.iter().all(|biome| player.stats.contains_key(&format!("{VISITED}{biome}"))) {
            self.award(id, "exploreAllBiomes");
        }
    }

    pub fn award_near(&mut self, dimension: Dimension, spot: Vec3, reach: f64, achievement: &str) {
        let near = self.players.values().filter(|player| {
            player.body.dimension == dimension && player.body.pos.distance_squared(spot) < reach * reach
        });
        let near: Vec<i32> = near.map(|player| player.id()).collect();
        near.into_iter().for_each(|id| self.award(id, achievement));
    }

    pub fn count_steps(&mut self, id: i32, from: Vec3) {
        let player = &self.players[&id];
        let moved = player.body.pos - from;
        let flat = (moved.horizontal() * 100.0).round() as i32;
        let whole = (moved.length() * 100.0).round() as i32;
        let world = self.world(player.body.dimension);
        let vehicle = player.body.vehicle.and_then(|vehicle| self.entities.get(&vehicle));
        if let Some(vehicle) = vehicle {
            let name = match vehicle.kind.name() {
                "Boat" => "stat.boatOneCm",
                "Pig" => "stat.pigOneCm",
                "EntityHorse" => "stat.horseOneCm",
                _ => "stat.minecartOneCm",
            };
            return self.count_stat(id, name, whole);
        }

        let feet = world.block(player.body.block());
        let submerged = world.block_at(player.eyes()).is_water();
        let climbing = feet.is_climbable() && moved.y > 0.0;
        let (name, amount) = match (player.flying, player.body.on_ground) {
            _ if submerged => ("stat.diveOneCm", whole),
            _ if feet.is_water() => ("stat.swimOneCm", flat),
            _ if climbing => ("stat.climbOneCm", (moved.y * 100.0).round() as i32),
            (true, _) => ("stat.flyOneCm", whole),
            (_, true) if player.sprinting => ("stat.sprintOneCm", flat),
            (_, true) if player.sneaking => ("stat.crouchOneCm", flat),
            (_, true) => ("stat.walkOneCm", flat),
            _ if moved.y < 0.0 => ("stat.fallOneCm", (moved.y * -100.0).round() as i32),
            _ => return,
        };
        self.count_stat(id, name, amount);
    }
}
