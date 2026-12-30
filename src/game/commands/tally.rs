use super::{Call, Outcome, Source, wrong_usage};
use crate::game::Game;
use crate::game::block_entity::BlockEntity;
use crate::game::scores::MAIN;
use crate::nbt::Compound;
use crate::world::position::BlockPos;

pub const BLOCKS: &str = "AffectedBlocks";
pub const ENTITIES: &str = "AffectedEntities";
pub const ITEMS: &str = "AffectedItems";
pub const QUERY: &str = "QueryResult";
const SUCCESS: &str = "SuccessCount";
const STATS: [&str; 5] = [BLOCKS, ENTITIES, ITEMS, QUERY, SUCCESS];
const TAG: &str = "CommandStats";

impl Game {
    pub fn record(&mut self, stat: &'static str, value: i32) {
        self.results.push((stat, value));
    }

    fn wired_stats(&self, source: &Source) -> Option<Compound> {
        if let Some(id) = source.entity {
            return Some(self.body(id)?.stats.clone()).filter(|stats| !stats.is_empty());
        }

        match self.world(source.dimension).block_entity(source.block?)? {
            BlockEntity::Other { data, .. } => data.compound(TAG).cloned(),
            _ => None,
        }
    }

    pub fn publish_results(&mut self, source: &Source, worked: bool) {
        let mut results = std::mem::take(&mut self.results);
        let Some(stats) = self.wired_stats(source) else {
            return;
        };

        results.push((SUCCESS, [0, self.affected][worked as usize]));
        for (stat, value) in results {
            let part = |suffix: &str| stats.string(&format!("{stat}{suffix}")).map(str::to_string);
            let (Some(holder), Some(objective)) = (part("Name"), part("Objective")) else {
                continue;
            };

            self.write_result(source, &holder, &objective, value);
        }
    }

    fn write_result(&mut self, source: &Source, holder: &str, objective: &str, value: i32) {
        if !self.board(MAIN).objectives.contains_key(objective) {
            return;
        }

        let holders = match self.select(source, holder) {
            Ok(Some(found)) => found.into_iter().map(|id| self.holder_name(id)).collect(),
            Ok(None) => vec![holder.to_string()],
            Err(_) => Vec::new(),
        };
        for holder in holders {
            self.change_score(MAIN, &holder, objective, |_| value);
        }
    }
}

pub fn stats(game: &mut Game, call: &Call) -> Outcome {
    let on_block = match call.arg(0)? {
        "block" => true,
        "entity" => false,
        _ => return Err(wrong_usage()),
    };
    let start = [2, 4][on_block as usize];
    let clears = match call.arg(start)? {
        "clear" => true,
        "set" => false,
        _ => return Err(wrong_usage()),
    };
    let stat = call.arg(start + 1)?;
    let known = STATS.into_iter().find(|name| name.eq_ignore_ascii_case(stat));
    let stat = known.ok_or_else(|| format!("There is no stat called {stat}, use one of {}", STATS.join(", ")))?;
    let wiring = match clears {
        true => None,
        false => Some((call.arg(start + 2)?, call.arg(start + 3)?)),
    };
    if let Some((_, objective)) = wiring.filter(|(_, objective)| !game.board(MAIN).objectives.contains_key(*objective))
    {
        return Err(format!("There is no objective called {objective}"));
    }

    if !on_block {
        for id in call.required_targets(game, 1)? {
            wire(&mut game.body_mut(id).unwrap().stats, stat, wiring);
        }

        return Ok(format!("Changed what happens with {stat}"));
    }

    let pos = BlockPos::containing(call.position(game, 1)?);
    let Some(BlockEntity::Other { data, .. }) = game.world_mut(call.dimension()).block_entity_mut(pos) else {
        return Err("That block can not run commands".into());
    };

    let mut stats = data.compound(TAG).cloned().unwrap_or_default();
    wire(&mut stats, stat, wiring);
    data.set(TAG, stats);

    Ok(format!("Changed what happens with {stat}"))
}

fn wire(stats: &mut Compound, stat: &str, wiring: Option<(&str, &str)>) {
    let (name, objective) = (format!("{stat}Name"), format!("{stat}Objective"));
    let Some((holder, goal)) = wiring else {
        stats.remove(&name);
        stats.remove(&objective);
        return;
    };

    stats.set(&name, holder);
    stats.set(&objective, goal);
}
