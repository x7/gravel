use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use bytes::Bytes;

use super::{Game, stats};
use crate::log;
use crate::nbt::{self, Compound, Tag};
use crate::net::format_uuid;
use crate::text;
use crate::version::wire;
use crate::world::level::write_safely;

pub const SLOTS: usize = 19;
pub const MAIN: i32 = 0;

#[derive(Clone)]
pub struct Objective {
    pub criteria: String,
    pub title: String,
    pub hearts: bool,
}

#[derive(Clone, Copy, Default)]
pub struct Score {
    pub value: i32,
    pub locked: bool,
}

#[derive(Clone)]
pub struct Team {
    pub title: String,
    pub prefix: String,
    pub suffix: String,
    pub friendly_fire: bool,
    pub see_invisible: bool,
    pub name_tags: String,
    pub deaths: String,
    pub color: i8,
    pub members: BTreeSet<String>,
}

#[derive(Default)]
pub struct Scoreboard {
    pub objectives: BTreeMap<String, Objective>,
    pub scores: BTreeMap<String, BTreeMap<String, Score>>,
    pub shown: [Option<String>; SLOTS],
    pub teams: BTreeMap<String, Team>,
}

impl Team {
    pub fn new(title: &str) -> Self {
        Team {
            title: title.to_string(),
            prefix: String::new(),
            suffix: String::new(),
            friendly_fire: true,
            see_invisible: true,
            name_tags: "always".into(),
            deaths: "always".into(),
            color: -1,
            members: BTreeSet::new(),
        }
    }

    fn read(saved: &Compound) -> Self {
        let word = |name: &str, fallback: &str| saved.string(name).unwrap_or(fallback).to_string();
        let color = saved.string("TeamColor").and_then(text::color_index);

        Team {
            title: word("DisplayName", ""),
            prefix: word("Prefix", ""),
            suffix: word("Suffix", ""),
            friendly_fire: saved.int_or("AllowFriendlyFire", 1) != 0,
            see_invisible: saved.int_or("SeeFriendlyInvisibles", 1) != 0,
            name_tags: word("NameTagVisibility", "always"),
            deaths: word("DeathMessageVisibility", "always"),
            color: color.map_or(-1, |color| color as i8),
            members: saved.list("Players").iter().filter_map(Tag::as_str).map(str::to_string).collect(),
        }
    }

    fn write(&self, name: &str) -> Tag {
        let members = self.members.iter().map(|member| Tag::String(member.clone()));
        let mut ret = Compound::new()
            .with("Name", name)
            .with("DisplayName", self.title.as_str())
            .with("Prefix", self.prefix.as_str())
            .with("Suffix", self.suffix.as_str())
            .with("AllowFriendlyFire", self.friendly_fire)
            .with("SeeFriendlyInvisibles", self.see_invisible)
            .with("NameTagVisibility", self.name_tags.as_str())
            .with("DeathMessageVisibility", self.deaths.as_str())
            .with("Players", members.collect::<Vec<_>>());
        if let Some(color) = text::COLORS.get(self.color as usize) {
            ret.set("TeamColor", *color);
        }

        Tag::Compound(ret)
    }
}

impl Scoreboard {
    pub fn read(root: &Compound) -> Self {
        let mut ret = Scoreboard::default();
        let empty = Compound::new();
        let data = root.compound("data").unwrap_or(&empty);
        let entries = |name: &str| data.list(name).iter().filter_map(Tag::as_compound);
        let word = |entry: &Compound, name: &str| entry.string(name).unwrap_or("").to_string();
        for entry in entries("Objectives") {
            let objective = Objective {
                criteria: stats::full_name(&word(entry, "CriteriaName")),
                title: word(entry, "DisplayName"),
                hearts: entry.string("RenderType") == Some("hearts"),
            };
            ret.objectives.insert(word(entry, "Name"), objective);
        }

        for entry in entries("PlayerScores") {
            let score = Score {
                value: entry.int_or("Score", 0) as i32,
                locked: entry.int_or("Locked", 1) != 0,
            };
            ret.scores.entry(word(entry, "Name")).or_default().insert(word(entry, "Objective"), score);
        }

        for entry in entries("Teams") {
            ret.teams.insert(word(entry, "Name"), Team::read(entry));
        }

        for (slot, shown) in ret.shown.iter_mut().enumerate() {
            let name = data.compound("DisplaySlots").and_then(|slots| slots.string(&format!("slot_{slot}")));
            *shown = name.filter(|name| !name.is_empty()).map(str::to_string);
        }

        ret
    }

    pub fn write(&self) -> Compound {
        let objectives = self.objectives.iter().map(|(name, objective)| {
            Tag::Compound(
                Compound::new()
                    .with("Name", name.as_str())
                    .with("CriteriaName", stats::saved_name(&objective.criteria))
                    .with("DisplayName", objective.title.as_str())
                    .with("RenderType", render_type(objective)),
            )
        });
        let scores = self.scores.iter().flat_map(|(holder, scores)| {
            scores.iter().map(move |(objective, score)| {
                Tag::Compound(
                    Compound::new()
                        .with("Name", holder.as_str())
                        .with("Objective", objective.as_str())
                        .with("Score", score.value)
                        .with("Locked", score.locked),
                )
            })
        });
        let mut slots = Compound::new();
        for (slot, shown) in self.shown.iter().enumerate() {
            if let Some(name) = shown {
                slots.set(&format!("slot_{slot}"), name.as_str());
            }
        }

        let teams = self.teams.iter().map(|(name, team)| team.write(name));
        let data = Compound::new()
            .with("Objectives", objectives.collect::<Vec<_>>())
            .with("PlayerScores", scores.collect::<Vec<_>>())
            .with("DisplaySlots", slots)
            .with("Teams", teams.collect::<Vec<_>>());

        Compound::new().with("data", data)
    }

    pub fn team_of(&self, member: &str) -> Option<(&String, &Team)> {
        self.teams.iter().find(|(_, team)| team.members.contains(member))
    }

    pub fn score(&self, holder: &str, objective: &str) -> Option<i32> {
        Some(self.scores.get(holder)?.get(objective)?.value)
    }
}

pub fn render_type(objective: &Objective) -> &'static str {
    ["integer", "hearts"][objective.hearts as usize]
}

pub fn slot_index(name: &str) -> Option<usize> {
    let base = ["list", "sidebar", "belowName"].iter().position(|slot| *slot == name);

    base.or_else(|| Some(text::color_index(name.strip_prefix("sidebar.team.")?)? + 3))
}

impl Game {
    fn scores_file(&self) -> PathBuf {
        self.folder.join("data").join("scoreboard.dat")
    }

    pub fn load_scores(&mut self) {
        let saved = fs::read(self.scores_file()).ok().and_then(|data| nbt::read_gzip(&data).ok());
        if let Some(root) = saved {
            self.boards.insert(MAIN, Scoreboard::read(&root));
        }
    }

    pub fn save_scores(&self) {
        let path = self.scores_file();
        let board = self.board(MAIN);
        let used = !board.objectives.is_empty() || !board.teams.is_empty() || path.exists();
        if !used {
            return;
        }

        let saved = nbt::write_gzip(&board.write()).and_then(|data| write_safely(&path, &data));
        if let Err(error) = saved {
            log::error(&format!("Could not save the scoreboard: {error}"));
        }
    }

    pub fn board(&self, id: i32) -> &Scoreboard {
        self.boards.get(&id).unwrap_or(&self.boards[&MAIN])
    }

    pub fn board_mut(&mut self, id: i32) -> &mut Scoreboard {
        let known = [MAIN, id][self.boards.contains_key(&id) as usize];

        self.boards.get_mut(&known).unwrap()
    }

    fn send_board(&self, board: i32, packet: Bytes) {
        let viewers = self.players.values().filter(|player| player.custom.board == board);

        viewers.for_each(|player| player.send(packet.clone()));
    }

    pub fn add_objective(&mut self, board: i32, name: &str, title: String, criteria: &str) -> bool {
        if self.board(board).objectives.contains_key(name) {
            return false;
        }

        let objective = Objective {
            criteria: criteria.to_string(),
            title,
            hearts: criteria == "health",
        };
        self.send_board(board, wire().objective(name, 0, &objective));
        self.board_mut(board).objectives.insert(name.to_string(), objective);

        true
    }

    pub fn rename_objective(&mut self, board: i32, name: &str, title: String) {
        if let Some(objective) = self.board_mut(board).objectives.get_mut(name) {
            objective.title = title;
            let packet = wire().objective(name, 2, objective);
            self.send_board(board, packet);
        }
    }

    pub fn remove_objective(&mut self, board: i32, name: &str) -> bool {
        let scores = self.board_mut(board);
        let Some(objective) = scores.objectives.remove(name) else {
            return false;
        };

        scores.scores.values_mut().for_each(|scores| {
            scores.remove(name);
        });
        scores.scores.retain(|_, scores| !scores.is_empty());
        scores.shown.iter_mut().for_each(|shown| {
            shown.take_if(|shown| shown == name);
        });
        self.send_board(board, wire().objective(name, 1, &objective));

        true
    }

    pub fn show_objective(&mut self, board: i32, slot: usize, name: Option<&str>) {
        self.board_mut(board).shown[slot] = name.map(str::to_string);
        self.send_board(board, wire().show_objective(slot as u8, name.unwrap_or("")));
    }

    pub fn remove_scores(&mut self, board: i32, holder: &str, objective: Option<&str>) {
        let Some(scores) = self.board_mut(board).scores.get_mut(holder) else {
            return;
        };

        let gone: Vec<String> = match objective {
            Some(name) => scores.remove(name).map(|_| name.to_string()).into_iter().collect(),
            None => std::mem::take(scores).into_keys().collect(),
        };
        gone.iter().for_each(|name| self.send_board(board, wire().score(holder, name, None)));
        self.board_mut(board).scores.retain(|_, scores| !scores.is_empty());
    }

    pub fn add_team(&mut self, board: i32, name: &str, title: &str) -> bool {
        if self.board(board).teams.contains_key(name) {
            return false;
        }

        let team = Team::new(title);
        self.send_board(board, wire().team(name, 0, &team, &team.members));
        self.board_mut(board).teams.insert(name.to_string(), team);

        true
    }

    pub fn remove_team(&mut self, board: i32, name: &str) -> bool {
        let Some(team) = self.board_mut(board).teams.remove(name) else {
            return false;
        };

        self.send_board(board, wire().team(name, 1, &team, &team.members));

        true
    }

    pub fn update_team(&self, board: i32, name: &str) {
        if let Some(team) = self.board(board).teams.get(name) {
            self.send_board(board, wire().team(name, 2, team, &team.members));
        }
    }

    pub fn leave_team(&mut self, board: i32, holder: &str) -> bool {
        let Some(name) = self.board(board).team_of(holder).map(|(name, _)| name.clone()) else {
            return false;
        };

        self.change_member(board, &name, holder, false);

        true
    }

    pub fn join_team(&mut self, board: i32, name: &str, holder: &str) {
        self.leave_team(board, holder);
        self.change_member(board, name, holder, true);
    }

    fn change_member(&mut self, board: i32, name: &str, holder: &str, joins: bool) {
        let Some(team) = self.board_mut(board).teams.get_mut(name) else {
            return;
        };

        let changed = match joins {
            true => team.members.insert(holder.to_string()),
            false => team.members.remove(holder),
        };
        if changed {
            let packet = wire().team(name, 4 - joins as u8, team, &BTreeSet::from([holder.to_string()]));
            self.send_board(board, packet);
        }
    }

    pub fn switch_board(&mut self, id: i32, board: i32) {
        let player = &self.players[&id];
        let old = self.board(player.custom.board);
        for (name, objective) in &old.objectives {
            player.send(wire().objective(name, 1, objective));
        }

        for (name, team) in &old.teams {
            player.send(wire().team(name, 1, team, &team.members));
        }

        self.players.get_mut(&id).unwrap().custom.board = board;
        self.send_scores(id);
    }

    pub fn send_scores(&self, id: i32) {
        let player = &self.players[&id];
        let board = self.board(player.custom.board);
        for (name, team) in &board.teams {
            player.send(wire().team(name, 0, team, &team.members));
        }

        for (name, objective) in &board.objectives {
            player.send(wire().objective(name, 0, objective));
        }

        for (holder, scores) in &board.scores {
            scores.iter().for_each(|(objective, score)| {
                player.send(wire().score(holder, objective, Some(score.value)));
            });
        }

        for (slot, shown) in board.shown.iter().enumerate() {
            if let Some(name) = shown {
                player.send(wire().show_objective(slot as u8, name));
            }
        }
    }

    pub fn holder_name(&self, id: i32) -> String {
        match self.players.get(&id) {
            Some(player) => player.name().to_string(),
            None => format_uuid(self.body(id).map_or(0, |body| body.uuid)),
        }
    }

    pub fn styled_name(&self, id: i32) -> String {
        let player = &self.players[&id];
        if let Some(display) = &player.custom.display {
            return display.clone();
        }

        let name = player.name();
        let Some((_, team)) = self.board(MAIN).team_of(name) else {
            return name.to_string();
        };

        let reset = ["§r", ""][team.prefix.is_empty() as usize];

        format!("{}{name}{}{reset}", team.prefix, team.suffix)
    }

    pub fn same_team(&self, first: i32, second: i32) -> bool {
        let team = |id: i32| self.board(MAIN).team_of(&self.holder_name(id)).map(|(name, _)| name);

        !self.board(MAIN).teams.is_empty() && team(first).is_some() && team(first) == team(second)
    }

    pub fn spares(&self, attacker: i32, target: i32) -> bool {
        let Some(player) = self.players.get(&target) else {
            return false;
        };

        let team = self.board(player.custom.board).team_of(player.name());

        team.is_some_and(|(_, team)| !team.friendly_fire && team.members.contains(&self.holder_name(attacker)))
    }

    pub fn change_score(&mut self, board: i32, holder: &str, objective: &str, change: impl Fn(i32) -> i32) -> i32 {
        let scores = self.board_mut(board).scores.entry(holder.to_string()).or_default();
        let known = scores.contains_key(objective);
        let score = scores.entry(objective.to_string()).or_insert(Score { value: 0, locked: true });
        let value = change(score.value);
        if value != score.value || !known {
            score.value = value;
            self.send_board(board, wire().score(holder, objective, Some(value)));
        }

        value
    }

    fn objectives_for(&self, criteria: &str) -> Vec<(i32, String)> {
        let wanted = self.boards.iter().flat_map(|(id, board)| {
            let fits = board.objectives.iter().filter(|(_, objective)| objective.criteria == criteria);
            fits.map(|(name, _)| (*id, name.clone()))
        });

        wanted.collect()
    }

    pub fn bump_criteria(&mut self, holder: &str, criteria: &str, amount: i32) {
        for (board, objective) in self.objectives_for(criteria) {
            self.change_score(board, holder, &objective, |value| value.saturating_add(amount));
        }
    }

    pub fn keeps_score(&self) -> bool {
        self.boards.values().any(|board| !board.objectives.is_empty())
    }

    pub fn score_health(&mut self, id: i32) {
        if !self.keeps_score() {
            return;
        }

        let player = &self.players[&id];
        let health = (player.living.health + player.living.absorption).ceil() as i32;
        let holder = player.name().to_string();
        for (board, objective) in self.objectives_for("health") {
            self.change_score(board, &holder, &objective, |_| health);
        }
    }

    pub fn score_kill(&mut self, killer: i32, victim: i32) {
        let (killer_name, victim_name) = (self.holder_name(killer), self.holder_name(victim));
        let color = |name: &str| {
            let color = self.board(MAIN).team_of(name).map(|(_, team)| team.color as usize);
            color.and_then(|color| text::COLORS.get(color)).copied()
        };
        let (killer_color, victim_color) = (color(&killer_name), color(&victim_name));
        self.bump_criteria(&killer_name, "totalKillCount", 1);
        if !self.players.contains_key(&victim) {
            return;
        }

        self.bump_criteria(&killer_name, "playerKillCount", 1);
        if let Some(color) = victim_color {
            self.bump_criteria(&killer_name, &format!("teamkill.{color}"), 1);
        }

        if let Some(color) = killer_color {
            self.bump_criteria(&victim_name, &format!("killedByTeam.{color}"), 1);
        }
    }
}
