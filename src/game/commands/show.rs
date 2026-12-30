use serde_json::{Value, json};

use super::{Call, Outcome, Source, wrong_usage};
use crate::game::Game;
use crate::game::scores::MAIN;
use crate::game::stats::{ACHIEVEMENTS, is_stat, parent_of};
use crate::net::packets;
use crate::text;
use crate::world::position::Vec3;

pub const PARTICLES: [&str; 42] = [
    "explode",
    "largeexplode",
    "hugeexplosion",
    "fireworksSpark",
    "bubble",
    "splash",
    "wake",
    "suspended",
    "depthsuspend",
    "crit",
    "magicCrit",
    "smoke",
    "largesmoke",
    "spell",
    "instantSpell",
    "mobSpell",
    "mobSpellAmbient",
    "witchMagic",
    "dripWater",
    "dripLava",
    "angryVillager",
    "happyVillager",
    "townaura",
    "note",
    "portal",
    "enchantmenttable",
    "flame",
    "lava",
    "footstep",
    "cloud",
    "reddust",
    "snowballpoof",
    "snowshovel",
    "slime",
    "heart",
    "barrier",
    "iconcrack",
    "blockcrack",
    "blockdust",
    "droplet",
    "take",
    "mobappearance",
];

impl Game {
    pub fn resolve(&mut self, source: &Source, value: &mut Value) {
        if let Some(list) = value.as_array_mut() {
            return list.iter_mut().for_each(|part| self.resolve(source, part));
        }

        let Some(object) = value.as_object_mut() else {
            return;
        };

        if let Some(selector) = object.remove("selector") {
            let found = self.select(source, selector.as_str().unwrap_or("")).ok().flatten().unwrap_or_default();
            let names: Vec<String> = found.iter().filter_map(|id| self.entity_name(*id)).collect();
            object.insert("text".into(), names.join(", ").into());
        }

        if let Some(score) = object.remove("score") {
            let holder = score["name"].as_str().unwrap_or("");
            let first = self.select(source, holder).ok().flatten().and_then(|found| found.first().copied());
            let own = source.entity.filter(|_| holder == "*");
            let holder = first.or(own).map_or(holder.to_string(), |id| self.holder_name(id));
            let value = self.board(MAIN).score(&holder, score["objective"].as_str().unwrap_or(""));
            object.insert("text".into(), value.map_or(String::new(), |value| value.to_string()).into());
        }

        for name in ["extra", "with"] {
            if let Some(inner) = object.get_mut(name) {
                self.resolve(source, inner);
            }
        }
    }

    fn resolved(&mut self, call: &Call, viewer: i32, value: &Value) -> String {
        let source = Source {
            entity: Some(viewer),
            ..call.source.clone()
        };
        let mut value = value.clone();
        self.resolve(&source, &mut value);
        if value.is_string() {
            value = json!({ "text": value });
        }

        value.to_string()
    }
}

pub fn tellraw(game: &mut Game, call: &Call) -> Outcome {
    let message = text::parse_json(&call.required_rest(1)?)?;
    for id in call.player_targets(game, 0)? {
        let line = game.resolved(call, id, &message);
        game.players[&id].send(packets::raw_chat(&line, 0));
    }

    Ok(String::new())
}

pub fn title(game: &mut Game, call: &Call) -> Outcome {
    let targets = call.player_targets(game, 0)?;
    let action = match call.arg(1)? {
        "title" => 0,
        "subtitle" => 1,
        word @ ("clear" | "reset") => {
            let packet = packets::title_action(3 + (word == "reset") as i32);
            targets.iter().for_each(|id| game.players[id].send(packet.clone()));
            return Ok(String::new());
        }
        "times" => {
            call.arg(4)?;
            let packet = packets::title_times(call.number(2, 20)?, call.number(3, 60)?, call.number(4, 20)?);
            targets.iter().for_each(|id| game.players[id].send(packet.clone()));
            return Ok(String::new());
        }
        _ => return Err(wrong_usage()),
    };
    let typed = call.required_rest(2)?;
    let is_json = typed.starts_with(['{', '[', '"']);
    let message = match is_json {
        true => text::parse_json(&typed)?,
        false => text::component(&text::colorize(&typed)),
    };
    for id in targets {
        let line = game.resolved(call, id, &message);
        game.players[&id].send(packets::title_json(action, &line));
    }

    Ok(String::new())
}

pub fn playsound(game: &mut Game, call: &Call) -> Outcome {
    let (sound, targets) = (call.arg(0)?, call.player_targets(game, 1)?);
    let placed = call.args.len() > 2;
    let spot = match placed {
        true => Some(call.position(game, 2)?),
        false => None,
    };
    let (volume, pitch) = (call.number(5, 1.0f32)?.max(0.0), call.number(6, 1.0f32)?.clamp(0.0, 2.0));
    let quietest = call.number(7, 0.0f32)?.clamp(0.0, 1.0);
    let mut heard = 0;
    for id in targets {
        let player = &game.players[&id];
        let ears = player.body.pos;
        let source = spot.unwrap_or(ears);
        let range = 16.0 * volume.max(1.0) as f64;
        let far = source.distance_squared(ears) > range * range;
        if far && quietest <= 0.0 {
            continue;
        }

        let near = ears + (source - ears).normalized() * 2.0;
        let (from, level) = [(source, volume), (near, quietest)][far as usize];
        player.send(packets::sound(sound, from, level, pitch));
        heard += 1;
    }

    game.affected = heard;

    match heard {
        0 => Err("Everyone is too far away to hear it".into()),
        _ => Ok(format!("Played {sound} to {heard} players")),
    }
}

pub fn particle(game: &mut Game, call: &Call) -> Outcome {
    let typed = call.arg(0)?;
    let mut parts = typed.split('_');
    let name = parts.next().unwrap_or("");
    let kind = PARTICLES.iter().position(|known| *known == name);
    let kind = kind.ok_or_else(|| format!("There is no particle called {name}"))? as i32;
    let numbers: Vec<i32> = parts.filter_map(|part| part.parse().ok()).collect();
    let extra = match (kind, numbers.as_slice()) {
        (36, [id, damage, ..]) => vec![*id, *damage],
        (36, [id]) => vec![*id, 0],
        (37 | 38, [id, data, ..]) => vec![id | data << 12],
        (37 | 38, [id]) => vec![*id],
        (36..=38, []) => return Err(format!("{name} needs a number, like {name}_1")),
        _ => Vec::new(),
    };
    let spot = call.position(game, 1)?;
    call.arg(7)?;
    let spread = Vec3::new(call.number(4, 0.0)?, call.number(5, 0.0)?, call.number(6, 0.0)?);
    let (speed, count) = (call.number(7, 0.0f32)?, call.number(8, 0i32)?.clamp(0, 16384));
    let range = [32.0, 256.0][(call.args.get(9) == Some(&"force")) as usize];
    let packet = packets::particles(kind, spot, spread, speed, count, &extra);
    match call.args.len() > 10 {
        true => {
            let targets = call.player_targets(game, 10)?;
            targets.iter().for_each(|id| game.players[id].send(packet.clone()));
        }
        false => game.send_near(call.dimension(), spot, range, None, packet),
    }

    Ok(format!("Showed {name}"))
}

pub fn achievement(game: &mut Game, call: &Call) -> Outcome {
    let gives = match call.arg(0)? {
        "give" => true,
        "take" => false,
        _ => return Err(wrong_usage()),
    };
    let name = call.arg(1)?;
    let targets = call.player_targets(game, 2)?;
    if name != "*" && !is_stat(name) {
        return Err(format!("There is no achievement or statistic called {name}"));
    }

    for id in &targets {
        if name.starts_with("stat.") {
            game.count_stat(*id, name, [-1, 1][gives as usize]);
            continue;
        }

        let single = name.strip_prefix("achievement.");
        let names: Vec<&str> = single.map_or(ACHIEVEMENTS.iter().map(|entry| entry.0).collect(), |name| vec![name]);
        names.into_iter().for_each(|name| change_achievement(game, *id, name, gives));
    }

    let word = ["Took", "Gave"][gives as usize];

    Ok(format!("{word} {name} for {}", game.names_of(&targets)))
}

fn change_achievement(game: &mut Game, id: i32, name: &str, gives: bool) {
    if !gives {
        return game.take_achievement(id, name);
    }

    let mut chain = vec![name];
    while let Some(parent) = parent_of(chain[chain.len() - 1]).filter(|parent| !parent.is_empty()) {
        chain.push(parent);
    }

    chain.into_iter().rev().for_each(|name| game.award(id, name));
}
