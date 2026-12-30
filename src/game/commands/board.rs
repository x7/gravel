use super::{Call, Outcome, wrong_usage};
use crate::game::Game;
use crate::game::scores::{MAIN, Objective, Team, slot_index};
use crate::game::stats::{full_name, is_stat};
use crate::text;

const CRITERIA: [&str; 6] = [
    "dummy",
    "trigger",
    "deathCount",
    "playerKillCount",
    "totalKillCount",
    "health",
];
const LONGEST_NAME: usize = 16;
const LONGEST_HOLDER: usize = 40;
const LONGEST_TITLE: usize = 32;

fn is_criteria(name: &str) -> bool {
    let team = name.strip_prefix("teamkill.").or(name.strip_prefix("killedByTeam."));

    CRITERIA.contains(&name) || is_stat(name) || team.is_some_and(|color| text::color_index(color).is_some())
}

fn short(name: &str, limit: usize) -> Result<&str, String> {
    match name.chars().count() > limit {
        true => Err(format!("'{name}' is too long, the limit is {limit} letters")),
        false => Ok(name),
    }
}

fn title_or(call: &Call, index: usize, name: &str) -> Result<String, String> {
    let title = text::colorize(call.rest(index));
    short(&title, LONGEST_TITLE)?;

    Ok([title.clone(), name.to_string()][title.is_empty() as usize].clone())
}

impl Game {
    fn objective(&self, name: &str) -> Result<&Objective, String> {
        self.board(MAIN).objectives.get(name).ok_or_else(|| format!("There is no objective called {name}"))
    }

    fn team(&mut self, name: &str) -> Result<&mut Team, String> {
        self.board_mut(MAIN).teams.get_mut(name).ok_or_else(|| format!("There is no team called {name}"))
    }
}

impl Call<'_> {
    pub fn holders(&self, game: &mut Game, index: usize) -> Result<Vec<String>, String> {
        let text = self.arg(index)?;
        if text == "*" {
            return Ok(game.board(MAIN).scores.keys().cloned().collect());
        }

        if text.starts_with('@') {
            let targets = self.required_targets(game, index)?;
            return Ok(targets.into_iter().map(|id| game.holder_name(id)).collect());
        }

        let online = game.player_by_name(text).map(|id| game.players[&id].name().to_string());

        Ok(vec![online.unwrap_or(short(text, LONGEST_HOLDER)?.to_string())])
    }
}

pub fn scoreboard(game: &mut Game, call: &Call) -> Outcome {
    match call.arg(0)? {
        "objectives" => objectives(game, call),
        "players" => players(game, call),
        "teams" => teams(game, call),
        _ => Err(wrong_usage()),
    }
}

fn objectives(game: &mut Game, call: &Call) -> Outcome {
    match call.arg(1)? {
        "list" => {
            let list = game.board(MAIN).objectives.iter();
            let list: Vec<String> = list
                .map(|(name, objective)| format!("{name} ({}, shown as '{}')", objective.criteria, objective.title))
                .collect();
            Ok(format!("{} objectives: {}", list.len(), list.join(", ")))
        }
        "add" => {
            let (name, criteria) = (short(call.arg(2)?, LONGEST_NAME)?, &*full_name(call.arg(3)?));
            if !is_criteria(criteria) {
                return Err(format!("There is no criteria called {criteria}"));
            }

            let title = title_or(call, 4, name)?;
            if !game.add_objective(MAIN, name, title, criteria) {
                return Err(format!("There already is an objective called {name}"));
            }

            Ok(format!("Added the objective {name}"))
        }
        "remove" => {
            let name = call.arg(2)?;
            game.objective(name)?;
            game.remove_objective(MAIN, name);
            Ok(format!("Removed the objective {name}"))
        }
        "setdisplay" => {
            let slot = slot_index(call.arg(2)?).ok_or_else(|| format!("There is no slot called {}", call.args[2]))?;
            let name = call.args.get(3).copied();
            name.map(|name| game.objective(name).map(|_| ())).transpose()?;
            game.show_objective(MAIN, slot, name);
            Ok("Changed what is shown".into())
        }
        _ => Err(wrong_usage()),
    }
}

fn players(game: &mut Game, call: &Call) -> Outcome {
    let action = call.arg(1)?;
    match action {
        "list" => return list_scores(game, call),
        "reset" => {
            let holders = call.holders(game, 2)?;
            holders.iter().for_each(|holder| game.remove_scores(MAIN, holder, call.args.get(3).copied()));
            return Ok(format!("Reset the scores of {} holders", holders.len()));
        }
        "operation" => return operation(game, call),
        _ => {}
    }

    let holders = call.holders(game, 2)?;
    let name = call.arg(3)?.to_string();
    let criteria = game.objective(&name)?.criteria.clone();
    if action == "enable" {
        if criteria != "trigger" {
            return Err(format!("{name} is not a trigger objective"));
        }

        for holder in &holders {
            game.change_score(MAIN, holder, &name, |value| value);
            game.board_mut(MAIN).scores.get_mut(holder).unwrap().get_mut(&name).unwrap().locked = false;
        }

        return Ok(format!("Enabled the trigger {name}"));
    }

    if action == "test" {
        return test_scores(game, call, &holders, &name);
    }

    call.arg(4)?;
    let amount = call.number(4, 0i32)?;
    let tag = call.tag(5)?;
    if matches!(criteria.as_str(), "health") {
        return Err(format!("{name} can only be read"));
    }

    let change = |value: i32| match action {
        "add" => value.saturating_add(amount),
        "remove" => value.saturating_sub(amount),
        _ => amount,
    };
    if !matches!(action, "set" | "add" | "remove") || action != "set" && amount < 0 {
        return Err(wrong_usage());
    }

    let mut done = 0;
    for holder in &holders {
        if tag.as_ref().is_some_and(|tag| !holder_matches(game, holder, tag)) {
            continue;
        }

        game.change_score(MAIN, holder, &name, change);
        done += 1;
    }

    game.affected = done;

    match (done, holders.as_slice()) {
        (0, _) => Err("Nobody matches the data tag".into()),
        (_, [holder]) => Ok(format!("{name} of {holder} is now {}", game.board(MAIN).score(holder, &name).unwrap())),
        _ => Ok(format!("Changed {name} of {done} holders")),
    }
}

fn holder_matches(game: &Game, holder: &str, tag: &crate::nbt::Compound) -> bool {
    let player = game.player_by_name(holder);
    let found = player.or_else(|| game.entities.keys().copied().find(|id| game.holder_name(*id) == holder));

    found.is_some_and(|id| crate::snbt::contains(&super::beings::whole_tag(game, id), tag))
}

fn list_scores(game: &mut Game, call: &Call) -> Outcome {
    let Some(holder) = call.args.get(2) else {
        let names: Vec<&str> = game.board(MAIN).scores.keys().map(String::as_str).collect();
        return Ok(format!("{} tracked holders: {}", names.len(), names.join(", ")));
    };

    let scores = game.board(MAIN).scores.get(*holder).ok_or_else(|| format!("{holder} has no scores"))?;
    let lines: Vec<String> = scores.iter().map(|(name, score)| format!("{name}: {}", score.value)).collect();

    Ok(format!("Scores of {holder}: {}", lines.join(", ")))
}

fn test_scores(game: &mut Game, call: &Call, holders: &[String], name: &str) -> Outcome {
    let bound = |index: usize, open: i32| match call.args.get(index) {
        None | Some(&"*") => Ok(open),
        Some(_) => call.number(index, open),
    };
    let (low, high) = (bound(4, i32::MIN)?, bound(5, i32::MAX)?);
    let inside =
        |holder: &&String| game.board(MAIN).score(holder, name).is_some_and(|score| (low..=high).contains(&score));
    let count = holders.iter().filter(inside).count();
    game.affected = count as i32;

    match count {
        0 => Err("The score is not in that range".into()),
        _ => Ok(format!("{count} scores are in range")),
    }
}

fn operation(game: &mut Game, call: &Call) -> Outcome {
    let (targets, name) = (call.holders(game, 2)?, call.arg(3)?.to_string());
    let (sign, sources) = (call.arg(4)?, call.holders(game, 5)?);
    let other = call.arg(6)?.to_string();
    game.objective(&name)?;
    game.objective(&other)?;
    for target in &targets {
        for source in &sources {
            let theirs = game.board(MAIN).score(source, &other).unwrap_or(0);
            let ours = game.board(MAIN).score(target, &name).unwrap_or(0);
            let value = match (sign, theirs) {
                ("+=", _) => ours.wrapping_add(theirs),
                ("-=", _) => ours.wrapping_sub(theirs),
                ("*=", _) => ours.wrapping_mul(theirs),
                ("/=" | "%=", 0) => ours,
                ("/=", _) => ours.wrapping_div(theirs),
                ("%=", _) => ours.wrapping_rem(theirs),
                ("=" | "><", _) => theirs,
                ("<", _) => ours.min(theirs),
                (">", _) => ours.max(theirs),
                _ => return Err(format!("There is no operation called {sign}")),
            };
            game.change_score(MAIN, target, &name, |_| value);
            if sign == "><" {
                game.change_score(MAIN, source, &other, |_| ours);
            }
        }
    }

    Ok(format!("Changed {} scores", targets.len()))
}

fn teams(game: &mut Game, call: &Call) -> Outcome {
    match call.arg(1)? {
        "list" => {
            if let Some(name) = call.args.get(2) {
                let members: Vec<String> = game.team(name)?.members.iter().cloned().collect();
                return Ok(format!("{} players in {name}: {}", members.len(), members.join(", ")));
            }

            let names: Vec<&str> = game.board(MAIN).teams.keys().map(String::as_str).collect();
            Ok(format!("{} teams: {}", names.len(), names.join(", ")))
        }
        "add" => {
            let name = short(call.arg(2)?, LONGEST_NAME)?;
            let title = title_or(call, 3, name)?;
            if !game.add_team(MAIN, name, &title) {
                return Err(format!("There already is a team called {name}"));
            }

            Ok(format!("Added the team {name}"))
        }
        "remove" => {
            let name = call.arg(2)?;
            game.team(name)?;
            game.remove_team(MAIN, name);
            Ok(format!("Removed the team {name}"))
        }
        "empty" => {
            let members = game.team(call.arg(2)?)?.members.clone();
            members.iter().for_each(|member| {
                game.leave_team(MAIN, member);
            });
            Ok(format!("Removed {} players from the team", members.len()))
        }
        "join" => {
            let name = call.arg(2)?;
            game.team(name)?;
            let joining = team_holders(game, call, 3)?;
            joining.iter().for_each(|holder| game.join_team(MAIN, name, holder));
            Ok(format!("Added {} to {name}", joining.join(", ")))
        }
        "leave" => {
            let leaving = team_holders(game, call, 2)?;
            let left = leaving.iter().filter(|holder| game.leave_team(MAIN, holder)).count();
            Ok(format!("{left} players left their team"))
        }
        "option" => team_option(game, call),
        _ => Err(wrong_usage()),
    }
}

fn team_holders(game: &mut Game, call: &Call, from: usize) -> Result<Vec<String>, String> {
    if call.args.len() <= from {
        return Ok(vec![call.player(game)?.name().to_string()]);
    }

    let mut ret = Vec::new();
    for index in from..call.args.len() {
        ret.extend(call.holders(game, index)?);
    }

    Ok(ret)
}

fn team_option(game: &mut Game, call: &Call) -> Outcome {
    let (name, option, value) = (call.arg(2)?, call.arg(3)?, call.arg(4)?);
    let team = game.team(name)?;
    let flag = || value.parse::<bool>().map_err(|_| wrong_usage());
    let shown = ["always", "never", "hideForOtherTeams", "hideForOwnTeam"].contains(&value);
    match option {
        "color" => {
            let color = text::color_index(value);
            if color.is_none() && value != "reset" {
                return Err(format!("There is no color called {value}"));
            }

            let code = color.map(|color| format!("§{color:x}"));
            team.color = color.map_or(-1, |color| color as i8);
            team.suffix = code.as_ref().map_or(String::new(), |_| "§r".into());
            team.prefix = code.unwrap_or_default();
        }
        "friendlyfire" => team.friendly_fire = flag()?,
        "seeFriendlyInvisibles" => team.see_invisible = flag()?,
        "nametagVisibility" if shown => team.name_tags = value.to_string(),
        "deathMessageVisibility" if shown => team.deaths = value.to_string(),
        _ => return Err(wrong_usage()),
    }

    game.update_team(MAIN, name);

    Ok(format!("Set {option} of {name} to {value}"))
}

pub fn trigger(game: &mut Game, call: &Call) -> Outcome {
    let holder = call.player(game)?.name().to_string();
    let (name, action) = (call.arg(0)?.to_string(), call.arg(1)?);
    call.arg(2)?;
    let amount = call.number(2, 0i32)?;
    let known = game.board(MAIN).scores.get(&holder).and_then(|scores| scores.get(&name));
    let is_trigger = game.objective(&name)?.criteria == "trigger";
    if !is_trigger || known.is_none_or(|score| score.locked) {
        return Err(format!("You can not use the trigger {name} right now"));
    }

    let value = game.change_score(MAIN, &holder, &name, |value| match action {
        "add" => value.saturating_add(amount),
        _ => amount,
    });
    game.board_mut(MAIN).scores.get_mut(&holder).unwrap().get_mut(&name).unwrap().locked = true;

    Ok(format!("{name} is now {value}"))
}
