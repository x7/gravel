use super::Calls;
use super::wire::{Args, Value, strings_tag};
use crate::game::Game;
use crate::game::scores::{Scoreboard, Team};
use crate::nbt::Tag;

pub const CALLS: Calls = &[
    ("board.create", create),
    ("board.drop", forget),
    ("board.add_goal", add_goal),
    ("board.add_team", add_team),
    ("board.goals", |game, args| names(board(game, args).objectives.keys())),
    ("board.teams", |game, args| names(board(game, args).teams.keys())),
    ("board.entries", entries),
    ("board.reset", reset),
    ("board.show", show),
    ("board.shown", |game, args| text(board(game, args).shown.get(args.number(1) as usize)?.as_ref())),
    ("board.team_of", |game, args| text(board(game, args).team_of(args.text(1)).map(|(name, _)| name))),
    ("goal.get", get_goal),
    ("goal.set", set_goal),
    ("goal.remove", remove_goal),
    ("team.get", get_team),
    ("team.set", set_team),
    ("team.remove", remove_team),
    ("team.join", join),
    ("team.leave", leave),
    ("score.get", |game, args| board(game, args).score(args.text(1), args.text(2)).map(Tag::Int)),
    ("score.set", set_score),
];

fn board<'g>(game: &'g Game, args: &Args) -> &'g Scoreboard {
    game.board(args.number(0))
}

fn names<'a>(names: impl Iterator<Item = &'a String>) -> Value {
    Some(strings_tag(names))
}

fn text(found: Option<&String>) -> Value {
    found.map(|text| text.as_str().into())
}

fn create(game: &mut Game, _: &Args) -> Value {
    let id = game.boards.last_key_value().map_or(1, |(id, _)| id + 1);
    game.boards.insert(id, Scoreboard::default());

    Some(id.into())
}

fn forget(game: &mut Game, args: &Args) -> Value {
    let id = args.number(0);
    let viewed = game.players.values().any(|player| player.custom.board == id);
    if !viewed {
        game.boards.remove(&id);
    }

    None
}

fn add_goal(game: &mut Game, args: &Args) -> Value {
    let name = args.text(1);

    Some(game.add_objective(args.number(0), name, name.to_string(), args.text(2)).into())
}

fn add_team(game: &mut Game, args: &Args) -> Value {
    Some(game.add_team(args.number(0), args.text(1), args.text(1)).into())
}

fn entries(game: &mut Game, args: &Args) -> Value {
    let board = board(game, args);
    let members = board.teams.values().flat_map(|team| &team.members);
    let mut ret: Vec<&String> = board.scores.keys().chain(members).collect();
    ret.sort();
    ret.dedup();

    names(ret.into_iter())
}

fn reset(game: &mut Game, args: &Args) -> Value {
    game.remove_scores(args.number(0), args.text(1), None);

    None
}

fn show(game: &mut Game, args: &Args) -> Value {
    let name = args.get(2).and_then(Tag::as_str);
    game.show_objective(args.number(0), args.number(1) as usize, name);

    None
}

fn get_goal(game: &mut Game, args: &Args) -> Value {
    let goal = board(game, args).objectives.get(args.text(1))?;
    let ret = match args.text(2) {
        "criteria" => &goal.criteria,
        _ => &goal.title,
    };

    text(Some(ret))
}

fn set_goal(game: &mut Game, args: &Args) -> Value {
    game.rename_objective(args.number(0), args.text(1), args.text(3).to_string());

    None
}

fn remove_goal(game: &mut Game, args: &Args) -> Value {
    Some(game.remove_objective(args.number(0), args.text(1)).into())
}

fn get_team(game: &mut Game, args: &Args) -> Value {
    let team = board(game, args).teams.get(args.text(1))?;
    match args.text(2) {
        "title" => text(Some(&team.title)),
        "prefix" => text(Some(&team.prefix)),
        "suffix" => text(Some(&team.suffix)),
        "name_tags" => text(Some(&team.name_tags)),
        "friendly_fire" => Some(team.friendly_fire.into()),
        "see_invisible" => Some(team.see_invisible.into()),
        "members" => names(team.members.iter()),
        _ => None,
    }
}

fn change_team(team: &mut Team, args: &Args) {
    let word = args.text(3).to_string();
    match args.text(2) {
        "title" => team.title = word,
        "prefix" => team.prefix = word,
        "suffix" => team.suffix = word,
        "name_tags" => team.name_tags = word,
        "friendly_fire" => team.friendly_fire = args.flag(3),
        "see_invisible" => team.see_invisible = args.flag(3),
        _ => {}
    }
}

fn set_team(game: &mut Game, args: &Args) -> Value {
    let (board, name) = (args.number(0), args.text(1));
    change_team(game.board_mut(board).teams.get_mut(name)?, args);
    game.update_team(board, name);

    None
}

fn remove_team(game: &mut Game, args: &Args) -> Value {
    Some(game.remove_team(args.number(0), args.text(1)).into())
}

fn join(game: &mut Game, args: &Args) -> Value {
    game.join_team(args.number(0), args.text(1), args.text(2));

    None
}

fn leave(game: &mut Game, args: &Args) -> Value {
    let team = board(game, args).teams.get(args.text(1))?;
    let member = team.members.contains(args.text(2));

    Some((member && game.leave_team(args.number(0), args.text(2))).into())
}

fn set_score(game: &mut Game, args: &Args) -> Value {
    let value = args.number(3);
    game.change_score(args.number(0), args.text(1), args.text(2), |_| value);

    None
}
