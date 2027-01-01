mod beings;
mod board;
mod build;
mod selectors;
mod show;
mod tally;

use std::net::IpAddr;

use super::Game;
use super::access::{self, Entry, List};
use super::block_entity::BlockEntity;
use super::combat::{Cause, Damage};
use super::mobs::mob_names;
use super::player::{GameMode, Player};
use super::plugins::wire::Place;
use crate::data::blocks::{self, BlockState};
use crate::data::effects::{self, Effect};
use crate::data::enchantments;
use crate::data::items;
use crate::net::{offline_uuid, parse_uuid};
use crate::text;
use crate::values;
use crate::version::{self, rules, wire};
use crate::world::level::Border;
use crate::world::position::{BlockPos, Vec3};
use crate::world::{Dimension, World};
pub use beings::whole_tag;

const COMMAND: &str = "COMMAND";
const CONSOLE: i32 = -1;

type Outcome = Result<String, String>;
type Run = fn(&mut Game, &Call) -> Outcome;

#[derive(Clone)]
pub struct Source {
    pub entity: Option<i32>,
    pub name: String,
    pub dimension: Dimension,
    pub pos: Vec3,
    pub trusted: bool,
    pub block: Option<BlockPos>,
}

impl Source {
    fn is_console(&self) -> bool {
        self.entity.is_none() && self.block.is_none()
    }
}

struct Call<'a> {
    source: &'a Source,
    line: &'a str,
    args: Vec<&'a str>,
}

struct Command {
    names: &'static [&'static str],
    usage: &'static str,
    operator: bool,
    run: Run,
}

const fn command(names: &'static [&'static str], usage: &'static str, operator: bool, run: Run) -> Command {
    Command {
        names,
        usage,
        operator,
        run,
    }
}

const ALL: &[Command] = &[
    command(&["help", "?"], "[page]", false, help),
    command(&["list", "online"], "", false, list),
    command(&["me"], "<action>", false, me),
    command(&["msg", "tell", "w"], "<player> <message>", false, message),
    command(&["r", "reply"], "<message>", false, reply),
    command(&["version", "about"], "", false, version),
    command(&["tps"], "", true, tps),
    command(&["gamemode", "gm"], "<mode> [player]", true, gamemode),
    command(&["defaultgamemode"], "<mode>", true, default_gamemode),
    command(&["tp", "teleport"], "[player] <player | x y z [yaw pitch]>", true, teleport),
    command(&["give"], "<player> <item> [amount] [damage] [data tag]", true, beings::give),
    command(&["clear"], "[player] [item] [damage] [limit] [data tag]", true, beings::clear),
    command(&["enchant"], "<player> <enchantment> [level]", true, beings::enchant),
    command(&["effect"], "<player> <effect | clear> [seconds] [amplifier] [hide particles]", true, effect),
    command(&["xp"], "<amount>[L] [player]", true, experience),
    command(&["kill"], "[targets]", true, kill),
    command(&["heal"], "[player]", true, heal),
    command(&["summon"], "<entity> [x y z] [data tag]", true, beings::summon),
    command(&["entitydata"], "<entity> <data tag>", true, beings::entitydata),
    command(&["testfor"], "<entity> [data tag]", true, beings::testfor),
    command(&["execute"], "<entity> <x y z> [detect <x y z> <block> <data>] <command>", true, beings::execute),
    command(
        &["replaceitem"],
        "<block x y z | entity target> <slot> <item> [amount] [damage] [data tag]",
        true,
        beings::replaceitem,
    ),
    command(&["time"], "<set | add | query> <value>", true, time),
    command(&["weather"], "<clear | rain | thunder> [seconds]", true, weather),
    command(&["difficulty"], "<peaceful | easy | normal | hard>", true, difficulty),
    command(&["gamerule"], "[rule] [value]", true, gamerule),
    command(&["seed"], "", true, seed),
    command(&["setblock"], "<x y z> <block> [data] [replace | keep | destroy] [data tag]", true, build::setblock),
    command(&["fill"], "<x y z> <x y z> <block> [data] [mode] [data tag]", true, build::fill),
    command(&["clone"], "<x y z> <x y z> <x y z> [mask] [mode]", true, build::clone),
    command(&["testforblock"], "<x y z> <block> [data] [data tag]", true, build::testforblock),
    command(&["testforblocks"], "<x y z> <x y z> <x y z> [mode]", true, build::testforblocks),
    command(&["blockdata"], "<x y z> <data tag>", true, build::blockdata),
    command(&["spreadplayers"], "<x> <z> <distance> <range> <keep teams> <targets>", true, build::spreadplayers),
    command(&["setworldspawn"], "[x y z]", true, set_spawn),
    command(&["spawnpoint"], "[player] [x y z]", true, spawnpoint),
    command(&["spawn"], "", true, spawn),
    command(&["world"], "<overworld | nether | end>", true, world),
    command(&["worldborder"], "<set | add | center | damage | warning | get> ...", true, worldborder),
    command(&["title"], "<player> <title | subtitle | times | clear | reset> [text]", true, show::title),
    command(&["tellraw"], "<player> <json>", true, show::tellraw),
    command(&["particle"], "<name> <x y z> <xd yd zd> <speed> [count] [force] [player]", true, show::particle),
    command(&["achievement"], "<give | take> <name | *> [player]", true, show::achievement),
    command(&["scoreboard"], "<objectives | players | teams> ...", true, board::scoreboard),
    command(&["trigger"], "<objective> <add | set> <value>", false, board::trigger),
    command(&["playsound"], "<sound> <player> [x y z] [volume] [pitch] [quietest]", true, show::playsound),
    command(&["say"], "<message>", true, say),
    command(&["kick"], "<player> [reason]", true, kick),
    command(&["ban"], "<player> [reason]", true, ban),
    command(&["ban-ip"], "<address | player> [reason]", true, ban_ip),
    command(&["pardon", "unban"], "<player>", true, pardon),
    command(&["pardon-ip", "unban-ip"], "<address>", true, pardon_ip),
    command(&["banlist"], "", true, banlist),
    command(&["op"], "<player>", true, op),
    command(&["deop"], "<player>", true, deop),
    command(&["whitelist"], "<on | off | add | remove | list> [player]", true, whitelist),
    command(&["stats"], "<entity target | block x y z> <set | clear> <stat> [holder] [objective]", true, tally::stats),
    command(&["debug"], "<start | stop>", true, debug),
    command(&["save-all", "save"], "", true, save),
    command(&["save-off"], "", true, save_off),
    command(&["save-on"], "", true, save_on),
    command(&["setidletimeout"], "<minutes>", true, idle_timeout),
    command(&["toggledownfall"], "", true, toggle_downfall),
    command(&["stop"], "", true, stop),
];

fn commands(console: bool) -> impl Iterator<Item = &'static Command> {
    ALL.iter().filter(move |command| console || !rules().missing_commands.has(command.names[0]))
}

fn find(name: &str, console: bool) -> Option<&'static Command> {
    commands(console).find(|command| command.names.iter().any(|known| known.eq_ignore_ascii_case(name)))
}

fn own_name(typed: &str) -> &str {
    let typed = typed.trim_start_matches('/');

    typed.strip_prefix("minecraft:").unwrap_or(typed)
}

fn wrong_usage() -> String {
    String::new()
}

impl<'a> Call<'a> {
    fn arg(&self, index: usize) -> Result<&'a str, String> {
        self.args.get(index).copied().ok_or_else(wrong_usage)
    }

    fn number<T: std::str::FromStr>(&self, index: usize, fallback: T) -> Result<T, String> {
        let Some(text) = self.args.get(index) else {
            return Ok(fallback);
        };

        text.parse().map_err(|_| format!("'{text}' is not a valid number"))
    }

    fn rest(&self, from: usize) -> &'a str {
        let start = self.args.get(from).map(|arg| arg.as_ptr() as usize - self.line.as_ptr() as usize);

        start.map_or("", |start| self.line[start..].trim_end())
    }

    fn required_rest(&self, from: usize) -> Result<String, String> {
        Some(self.rest(from).to_string()).filter(|rest| !rest.is_empty()).ok_or_else(wrong_usage)
    }

    fn within<'b>(&'b self, source: &'b Source) -> Call<'b> {
        Call {
            source,
            line: self.line,
            args: self.args.clone(),
        }
    }

    fn data(&self, index: usize) -> Result<Option<u8>, String> {
        Ok(Some(self.number(index, -1i32)?).filter(|data| *data >= 0).map(|data| data.min(15) as u8))
    }

    fn player<'g>(&self, game: &'g Game) -> Result<&'g Player, String> {
        let player = self.source.entity.and_then(|id| game.players.get(&id));

        player.ok_or_else(|| "Only a player can leave the name out".to_string())
    }

    fn value_and_name(&self, is_value: impl Fn(&str) -> bool) -> (usize, usize) {
        match self.args.as_slice() {
            [first, second] if !is_value(first) && is_value(second) => (1, 0),
            _ => (0, 1),
        }
    }

    fn targets(&self, game: &mut Game, index: usize) -> Result<Vec<i32>, String> {
        let Some(text) = self.args.get(index).copied() else {
            return Ok(vec![self.player(game)?.id()]);
        };

        let found = match game.select(self.source, text)? {
            Some(found) => found,
            None => vec![game.find_target(text).ok_or_else(|| format!("{text} is not online"))?],
        };
        game.record(tally::ENTITIES, found.len() as i32);
        if found.is_empty() {
            return Err("Nobody matches that".into());
        }

        Ok(found)
    }

    fn required_targets(&self, game: &mut Game, index: usize) -> Result<Vec<i32>, String> {
        self.arg(index)?;

        self.targets(game, index)
    }

    fn player_targets(&self, game: &mut Game, index: usize) -> Result<Vec<i32>, String> {
        let mut targets = self.targets(game, index)?;
        targets.retain(|id| game.players.contains_key(id));

        match targets.is_empty() {
            true => Err("Nobody matches that".into()),
            false => Ok(targets),
        }
    }

    fn axis(&self, index: usize, base: f64, middle: f64) -> Result<f64, String> {
        let text = self.arg(index)?;
        let invalid = || format!("'{text}' is not a valid position");
        if let Some(relative) = text.strip_prefix('~') {
            let shift = [relative, "0"][relative.is_empty() as usize];
            return Ok(base + shift.parse::<f64>().map_err(|_| invalid())?);
        }

        let value: f64 = text.parse().map_err(|_| invalid())?;
        let whole = !text.contains('.');

        Ok(value + [0.0, middle][whole as usize])
    }

    fn position(&self, _: &Game, index: usize) -> Result<Vec3, String> {
        let base = self.source.pos;
        let [sideways, up] = rules().whole_spot_shift;
        let pos = Vec3::new(
            self.axis(index, base.x, sideways)?,
            self.axis(index + 1, base.y, up)?,
            self.axis(index + 2, base.z, sideways)?,
        );
        let inside = pos.x.abs() < 3.0e7 && pos.z.abs() < 3.0e7 && pos.y.abs() < 4096.0;

        inside.then_some(pos).ok_or_else(|| "That is outside the world".to_string())
    }

    fn dimension(&self) -> Dimension {
        self.source.dimension
    }

    fn block(&self, index: usize) -> Result<BlockState, String> {
        let name = self.arg(index)?;
        let id = name.parse().ok().filter(|id| blocks::exists(*id)).or_else(|| blocks::find(name));
        let id = id.ok_or_else(|| format!("There is no block called {name}"))?;

        Ok(BlockState::new(id, self.data(index + 1)?.unwrap_or(0)))
    }
}

impl Game {
    pub fn is_operator(&self, id: i32) -> bool {
        self.players
            .get(&id)
            .is_some_and(|player| self.access.contains(List::Operators, player.profile.uuid))
    }

    fn has_permission(&mut self, sender: Option<i32>, command: &str) -> bool {
        let allowed = self.ask("person.may", values![sender, format!("minecraft.command.{command}")]);

        sender.is_some() && allowed.is_some_and(|allowed| allowed.truth())
    }

    fn find_target(&self, text: &str) -> Option<i32> {
        let uuid = || parse_uuid(text).filter(|_| text.contains('-'));
        let by_uuid = || {
            let uuid = uuid()?;
            let bodies = self.players.values().map(|player| &player.body);
            let bodies = bodies.chain(self.entities.values().map(|entity| &entity.body));
            bodies.into_iter().find(|body| body.uuid == uuid).map(|body| body.id)
        };

        self.player_by_name(text).or_else(by_uuid)
    }

    fn source_of(&self, sender: Option<i32>) -> Source {
        let player = sender.and_then(|id| self.players.get(&id));
        let spawn = self.level.spawn.unwrap_or_default().center();

        Source {
            entity: sender,
            name: player.map_or("Server".into(), |player| player.name().to_string()),
            dimension: player.map_or(Dimension::Overworld, |player| player.body.dimension),
            pos: player.map_or(spawn, |player| player.body.pos),
            trusted: sender.is_none_or(|id| self.is_operator(id)),
            block: None,
        }
    }

    pub fn run_command(&mut self, sender: Option<i32>, line: &str) {
        if line.trim().is_empty() {
            return;
        }

        let handled = self.ask("command.run", values![sender.unwrap_or(CONSOLE), line]);
        if !handled.is_some_and(|handled| handled.truth()) {
            self.run_built_in(sender, line);
        }
    }

    fn run_built_in(&mut self, sender: Option<i32>, line: &str) {
        let source = self.source_of(sender);
        match self.run_as(&source, line) {
            Ok(message) if message.is_empty() => {}
            Ok(message) => self.report(sender, &source, line, &message),
            Err(problem) => self.answer(sender, &format!("§c{problem}")),
        }
    }

    fn report(&mut self, sender: Option<i32>, source: &Source, line: &str, message: &str) {
        if sender.is_none() || self.level.rule("sendCommandFeedback") {
            self.answer(sender, message);
        }

        let name = line.split_whitespace().next().unwrap_or("").trim_start_matches('/');
        let shared =
            find(name, sender.is_none()).is_some_and(|command| command.operator) && self.level.rule("logAdminCommands");
        let others =
            self.players.values().filter(|player| Some(player.id()) != sender && self.is_operator(player.id()));
        let note = format!("§7§o[{}: {}]", source.name, message.lines().next().unwrap_or(""));
        others.filter(|_| shared).for_each(|player| player.tell(&note));
    }

    pub fn run_own_command(&mut self, sender: Option<i32>, line: &str) -> bool {
        let name = line.split_whitespace().next();
        let known = name.is_some_and(|name| find(own_name(name), sender.is_none()).is_some());
        if known {
            self.run_built_in(sender, line);
        }

        known
    }

    pub fn run_as(&mut self, source: &Source, line: &str) -> Outcome {
        let mut words = line.split_whitespace();
        let name = words.next().unwrap_or("");
        let command = find(own_name(name), source.is_console());
        let command = command.ok_or("Unknown command. Type /help for a list.")?;
        let trusted = source.trusted || self.has_permission(source.entity, command.names[0]);
        if command.operator && !trusted {
            return Err("You do not have permission to use this command.".into());
        }

        self.affected = 1;
        let call = Call {
            source,
            line,
            args: words.collect(),
        };

        let outer = std::mem::take(&mut self.results);
        let ret = (command.run)(self, &call);
        self.publish_results(source, ret.is_ok());
        self.results = outer;

        ret.map_err(|problem| match problem.is_empty() {
            true => format!("Usage: /{} {}", command.names[0], command.usage),
            false => problem,
        })
    }

    pub fn tell_operators(&self, message: &str) {
        let operators = self.players.values().filter(|player| self.is_operator(player.id()));
        operators.for_each(|player| player.tell(message));
    }

    pub fn add_plain_entity(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        if let Some(entity) = BlockEntity::for_block(state.id(), None) {
            self.world_mut(dimension).set_block_entity(pos, entity);
        }
    }

    fn names_of(&self, ids: &[i32]) -> String {
        match ids {
            [id] => self.entity_name(*id).unwrap_or_else(|| "1 entity".into()),
            _ => format!("{} targets", ids.len()),
        }
    }

    pub fn entry(&self, name: &str, reason: &str) -> Result<Entry, String> {
        let known = self.player_by_name(name).map(|id| &self.players[&id].profile);
        let profile = known.map(|profile| (profile.uuid, profile.name.clone()));
        let looked_up = || match self.gate.online_mode {
            true => crate::net::look_up(name),
            false => Some((offline_uuid(name), name.to_string())),
        };
        let (uuid, name) = profile.or_else(looked_up).ok_or_else(|| format!("There is no account called {name}"))?;

        Ok(Entry {
            uuid,
            name,
            reason: reason.to_string(),
            source: "Server".into(),
            created: access::now(),
            expires: None,
        })
    }
}

pub fn completions(game: &Game, id: i32, typed: &str) -> Vec<String> {
    let words: Vec<&str> = typed.split(' ').collect();
    let operator = game.is_operator(id);
    let owned = |list: &[&str]| list.iter().map(|word| word.to_string()).collect::<Vec<String>>();
    if words.len() == 1 {
        let allowed = commands(false).filter(|command| operator || !command.operator);
        return allowed.map(|command| format!("/{}", command.names[0])).collect();
    }

    let name = find(words[0], false).map_or("", |command| command.names[0]);
    match (name, words.len()) {
        ("give" | "clear", 3) => items::all_names().map(str::to_string).collect(),
        ("gamemode" | "defaultgamemode", 2) => {
            let modes = ["survival", "creative", "adventure", "spectator"];
            owned(&modes[..3 + rules().spectators as usize])
        }
        ("effect", 3) => effects::all_names().map(str::to_string).chain(["clear".to_string()]).collect(),
        ("enchant", 3) => enchantments::all().iter().map(|enchantment| enchantment.name.clone()).collect(),
        ("summon", 2) => mob_names().map(str::to_string).collect(),
        ("time", 2) => owned(&["set", "add", "query"]),
        ("time", 3) => owned(&["day", "night"]),
        ("weather", 2) => owned(&["clear", "rain", "thunder"]),
        ("difficulty", 2) => owned(&["peaceful", "easy", "normal", "hard"]),
        ("gamerule", 2) => game.level.rules.keys().cloned().collect(),
        ("scoreboard", 2) => owned(&["objectives", "players", "teams"]),
        ("achievement", 2) => owned(&["give", "take"]),
        ("gamerule", 3) => owned(&["true", "false"]),
        ("world", 2) => owned(&["overworld", "nether", "end"]),
        ("whitelist", 2) => owned(&["on", "off", "add", "remove", "list"]),
        ("title", 3) => owned(&["title", "subtitle", "clear"]),
        ("debug", 2) => owned(&["start", "stop"]),
        ("stats", 2) => owned(&["entity", "block"]),
        ("worldborder", 2) => owned(&["set", "add", "center", "damage", "warning", "get"]),
        _ => game.players.values().map(|player| player.name().to_string()).collect(),
    }
}

fn help(game: &mut Game, call: &Call) -> Outcome {
    const PER_PAGE: usize = 8;

    let operator = call.source.trusted;
    let allowed = commands(call.source.is_console()).filter(|command| operator || !command.operator);
    let mut lines: Vec<String> =
        allowed.map(|command| format!("§e/{} §7{}", command.names[0], command.usage)).collect();
    let added = game.plugin_commands(call.source.entity.unwrap_or(CONSOLE));
    lines.extend(added.iter().filter(|name| !name.contains(':')).map(|name| format!("§e/{name}")));

    let pages = lines.len().div_ceil(PER_PAGE);
    let page = call.number(0, 1usize)?.clamp(1, pages);
    let shown = &lines[(page - 1) * PER_PAGE..lines.len().min(page * PER_PAGE)];

    Ok(format!("§6Commands, page {page} of {pages}\n{}", shown.join("\n")))
}

fn list(game: &mut Game, _: &Call) -> Outcome {
    let names: Vec<&str> = game.players.values().map(Player::name).collect();

    Ok(format!("{} of {} players online: {}", names.len(), game.config.max_players, names.join(", ")))
}

fn me(game: &mut Game, call: &Call) -> Outcome {
    let message = call.required_rest(0)?;
    game.broadcast(&format!("* {} {message}", call.source.name));

    Ok(String::new())
}

fn message(game: &mut Game, call: &Call) -> Outcome {
    let target = call.arg(0)?;
    let text = call.required_rest(1)?;
    let id = game.player_by_name(target).ok_or_else(|| format!("{target} is not online"))?;
    game.whisper(call.source.entity, id, &text);

    Ok(String::new())
}

fn reply(game: &mut Game, call: &Call) -> Outcome {
    let text = call.required_rest(0)?;
    let last = call.player(game)?.last_message.clone().ok_or("You have nobody to reply to")?;
    let id = game.player_by_name(&last).ok_or_else(|| format!("{last} is not online"))?;
    game.whisper(call.source.entity, id, &text);

    Ok(String::new())
}

fn version(_: &mut Game, _: &Call) -> Outcome {
    Ok(format!("This server runs Gravel {} for Minecraft {}", env!("CARGO_PKG_VERSION"), version::current().name))
}

fn tps(game: &mut Game, _: &Call) -> Outcome {
    let chunks: usize = game.worlds.iter().map(World::loaded_chunks).sum();

    Ok(format!(
        "TPS {:.1}, {:.2} ms per tick, {chunks} chunks, {} entities",
        game.tps(),
        game.average_tick(),
        game.entities.len()
    ))
}

fn parse_mode(text: &str) -> Result<GameMode, String> {
    GameMode::parse(text).ok_or_else(|| format!("There is no game mode called {text}"))
}

fn gamemode(game: &mut Game, call: &Call) -> Outcome {
    let (value, name) = call.value_and_name(|text| GameMode::parse(text).is_some());
    let mode = parse_mode(call.arg(value)?)?;
    let targets = call.player_targets(game, name)?;
    targets.iter().for_each(|id| game.set_mode(*id, mode));

    Ok(format!("Set the game mode of {} to {}", game.names_of(&targets), mode.name()))
}

fn default_gamemode(game: &mut Game, call: &Call) -> Outcome {
    let mode = parse_mode(call.arg(0)?)?;
    game.config.gamemode = mode.name().to_lowercase();

    Ok(format!("New players now start in {}", mode.name()))
}

fn teleport(game: &mut Game, call: &Call) -> Outcome {
    let (movers, rest) = match call.args.len() {
        1 | 3 => (vec![call.player(game)?.id()], 0),
        2 | 4 | 6 => (call.targets(game, 0)?, 1),
        5 => (vec![call.player(game)?.id()], 0),
        _ => return Err(wrong_usage()),
    };
    let goal = match call.args.len() - rest {
        1 => {
            let target = call.targets(game, rest)?[0];
            let body = game.body(target).unwrap();
            Some((body.dimension, body.pos))
        }
        _ => None,
    };
    let mut last = Vec3::ZERO;
    for id in &movers {
        let body = game.body(*id).unwrap();
        let near = Call {
            source: &Source {
                dimension: body.dimension,
                pos: body.pos,
                ..call.source.clone()
            },
            line: call.line,
            args: call.args.clone(),
        };
        let (yaw, pitch) = (call.number(rest + 3, body.yaw)?, call.number(rest + 4, body.pitch)?);
        let (dimension, pos) = match goal {
            Some(goal) => goal,
            None => (body.dimension, near.position(game, rest)?),
        };
        let pitch = pitch.clamp(-90.0, 90.0);
        last = pos;
        game.travel(
            *id,
            Place {
                dimension,
                pos,
                yaw,
                pitch,
            },
            COMMAND,
        );
    }

    Ok(format!("Teleported {} to {:.1}, {:.1}, {:.1}", game.names_of(&movers), last.x, last.y, last.z))
}

fn find_item(name: &str) -> Result<i16, String> {
    items::find(name).ok_or_else(|| format!("There is no item called {name}"))
}

fn effect(game: &mut Game, call: &Call) -> Outcome {
    let name = call.arg(1)?;
    let targets = call.targets(game, 0)?;
    if name == "clear" {
        for id in &targets {
            let active = game.living(*id).map_or(Vec::new(), |living| living.effects.clone());
            active.iter().for_each(|effect| {
                game.remove_effect(*id, effect.id);
            });
        }

        return Ok(format!("Cleared the effects of {}", game.names_of(&targets)));
    }

    let known = name.parse().ok().filter(|id| effects::exists(*id)).or_else(|| effects::find(name));
    let kind = known.ok_or_else(|| format!("There is no effect called {name}"))?;
    let seconds = call.number(2, 30i32)?.clamp(1, 1_000_000);
    let amplifier = call.number(3, 0u8)?;
    let mut given = Effect::new(kind, amplifier, [seconds * 20, seconds][effects::is_instant(kind) as usize]);
    given.particles = call.args.get(4) != Some(&"true");
    if call.args.get(2) == Some(&"0") {
        targets.iter().for_each(|id| {
            game.remove_effect(*id, kind);
        });
        return Ok(format!("Took {} from {}", effects::name(kind), game.names_of(&targets)));
    }

    targets.iter().for_each(|id| game.add_effect(*id, given));

    Ok(format!("Gave {} {amplifier} to {} for {seconds} seconds", effects::name(kind), game.names_of(&targets)))
}

fn experience(game: &mut Game, call: &Call) -> Outcome {
    let (value, name) = call.value_and_name(|text| text.trim_end_matches(['l', 'L']).parse::<i32>().is_ok());
    let text = call.arg(value)?;
    let levels = text.strip_suffix(['l', 'L']);
    let amount: i32 = levels.unwrap_or(text).parse().map_err(|_| wrong_usage())?;
    if levels.is_none() && !(0..=1_000_000).contains(&amount) {
        return Err("The amount has to be between 0 and 1000000".into());
    }

    let targets = call.player_targets(game, name)?;
    for id in &targets {
        let player = game.players.get_mut(id).unwrap();
        match levels {
            Some(_) => player.add_levels(amount.clamp(-100_000, 100_000)),
            None => {
                player.add_experience(amount);
            }
        }
    }

    let unit = ["points", "levels"][levels.is_some() as usize];

    Ok(format!("Gave {amount} experience {unit} to {}", game.names_of(&targets)))
}

fn kill(game: &mut Game, call: &Call) -> Outcome {
    let targets = call.targets(game, 0)?;
    let names = game.names_of(&targets);
    for id in targets {
        if game.living(id).is_some() {
            game.hurt(id, Damage::plain(Cause::Kill, f32::MAX));
            continue;
        }

        game.entities.get_mut(&id).unwrap().body.removed = true;
    }

    Ok(format!("Killed {names}"))
}

fn heal(game: &mut Game, call: &Call) -> Outcome {
    let targets = call.player_targets(game, 0)?;
    for id in &targets {
        let player = game.players.get_mut(id).unwrap();
        player.living.health = player.living.max_health;
        player.food = 20;
        player.saturation = 20.0;
        player.body.fire = 0;
    }

    Ok(format!("Healed {}", game.names_of(&targets)))
}

fn debug(game: &mut Game, call: &Call) -> Outcome {
    match call.arg(0)? {
        "start" => game.start_profile(),
        "stop" => game.stop_profile(),
        _ => Err(wrong_usage()),
    }
}

fn query_time(game: &mut Game, call: &Call) -> Outcome {
    let value = match call.arg(1)? {
        "daytime" => game.level.day_time % 24000,
        "gametime" => game.level.age,
        "day" => game.level.day_time / 24000,
        _ => return Err(wrong_usage()),
    };
    let value = value.rem_euclid(i32::MAX as i64);
    game.record(tally::QUERY, value as i32);

    Ok(format!("The time is {value}"))
}

fn time(game: &mut Game, call: &Call) -> Outcome {
    if call.arg(0)? == "query" {
        return query_time(game, call);
    }

    let value = match call.arg(1)? {
        "day" => 1000,
        "night" => 13000,
        _ => call.number(1, 0i64)?,
    };
    let base = match call.arg(0)? {
        "set" => 0,
        "add" => game.level.day_time,
        _ => return Err(wrong_usage()),
    };
    game.level.day_time = (base + value).max(0);
    game.send_time();

    Ok(format!("Set the time to {}", game.level.day_time))
}

fn weather(game: &mut Game, call: &Call) -> Outcome {
    let (raining, thunder) = match call.arg(0)? {
        "clear" => (false, false),
        "rain" => (true, false),
        "thunder" => (true, true),
        _ => return Err(wrong_usage()),
    };
    let seconds = call.number(1, 600i64)?.clamp(1, 1_000_000);
    game.set_weather(raining, thunder, seconds * 20);

    Ok("Changed the weather".into())
}

fn difficulty(game: &mut Game, call: &Call) -> Outcome {
    let name = call.arg(0)?.to_lowercase();
    let names = ["peaceful", "easy", "normal", "hard"];
    let found = names.iter().position(|known| *known == name).or(name.parse().ok().filter(|id| *id < 4));
    let id = found.ok_or_else(wrong_usage)?;
    game.change_difficulty(id as u8);

    Ok(format!("Set the difficulty to {}", names[id]))
}

fn gamerule(game: &mut Game, call: &Call) -> Outcome {
    let Ok(rule) = call.arg(0) else {
        let rules: Vec<&str> = game.level.rules.keys().map(String::as_str).collect();
        return Ok(rules.join(", "));
    };

    let known = game.level.rules.get_mut(rule).ok_or_else(|| format!("There is no game rule called {rule}"))?;
    if let Ok(value) = call.arg(1) {
        let numeric = known.parse::<i32>().is_ok();
        let fits = numeric && value.parse::<i32>().is_ok_and(|value| (0..=1000).contains(&value))
            || !numeric && matches!(value, "true" | "false");
        if !fits {
            return Err(format!("{rule} can not be set to {value}"));
        }

        *known = value.to_string();
    }

    let ret = format!("{rule} = {known}");
    let value = known.parse().unwrap_or((known == "true") as i32);
    game.record(tally::QUERY, value);

    Ok(ret)
}

fn seed(game: &mut Game, _: &Call) -> Outcome {
    Ok(format!("Seed: {}", game.level.seed))
}

fn loaded(game: &Game, dimension: Dimension, pos: BlockPos) -> Result<(), String> {
    let inside = (0..rules().build_height).contains(&pos.y) && game.world(dimension).is_loaded(pos);

    inside.then_some(()).ok_or_else(|| "That place is not loaded".to_string())
}

fn set_spawn(game: &mut Game, call: &Call) -> Outcome {
    let pos = match call.args.is_empty() {
        true => call.player(game)?.body.pos,
        false => call.position(game, 0)?,
    };
    let pos = BlockPos::containing(pos);
    game.move_spawn(pos);

    Ok(format!("Set the world spawn to {}, {}, {}", pos.x, pos.y, pos.z))
}

fn spawnpoint(game: &mut Game, call: &Call) -> Outcome {
    let targets = call.player_targets(game, 0)?;
    let spot = match call.args.len() > 1 {
        true => Some(BlockPos::containing(call.position(game, 1)?)),
        false => None,
    };
    for id in &targets {
        let player = game.players.get_mut(id).unwrap();
        player.home = Some(spot.unwrap_or(player.body.block()));
    }

    Ok(format!("Set the spawn point of {}", game.names_of(&targets)))
}

fn spawn(game: &mut Game, call: &Call) -> Outcome {
    let id = call.player(game)?.id();
    let spot = game.spawn_spot();
    game.go_to(id, Dimension::Overworld, spot, COMMAND);

    Ok(String::new())
}

fn world(game: &mut Game, call: &Call) -> Outcome {
    let dimension = match call.arg(0)? {
        "overworld" => Dimension::Overworld,
        "nether" => Dimension::Nether,
        "end" => Dimension::End,
        _ => return Err(wrong_usage()),
    };
    if rules().early.one_world && dimension != Dimension::Overworld {
        return Err("This version has only one world".into());
    }

    let id = call.player(game)?.id();
    let pos = match dimension {
        Dimension::Overworld => game.spawn_spot(),
        Dimension::Nether => Vec3::new(0.5, 70.0, 0.5),
        Dimension::End => Vec3::new(100.5, 60.0, 0.5),
    };
    game.go_to(id, dimension, pos, COMMAND);

    Ok(String::new())
}

fn worldborder(game: &mut Game, call: &Call) -> Outcome {
    match call.arg(0)? {
        "get" => {
            game.record(tally::QUERY, game.level.border.size as i32);
            return Ok(format!("The world border is {:.0} blocks wide", game.level.border.size));
        }
        action @ ("set" | "add") => {
            let base = [0.0, game.level.border.size][(action == "add") as usize];
            let target = base + call.number(1, 0.0f64)?;
            let seconds = call.number(2, 0i64)?.max(0);
            if !(1.0..=6.0e7).contains(&target) {
                return Err("The size has to be between 1 and 60000000".into());
            }

            game.level.border.resize(target, seconds);
        }
        "center" => {
            let (x, z) = (call.number(1, 0.0f64)?, call.number(2, 0.0f64)?);
            game.level.border = Border {
                x,
                z,
                ..game.level.border
            };
        }
        "damage" | "warning" => {
            let value = call.number(2, -1.0f64)?;
            if value < 0.0 {
                return Err(wrong_usage());
            }

            let border = &mut game.level.border;
            match (call.arg(0)?, call.arg(1)?) {
                ("damage", "amount") => border.damage = value,
                ("damage", "buffer") => border.buffer = value,
                ("warning", "time") => border.warning_time = value as i32,
                ("warning", "distance") => border.warning_blocks = value as i32,
                _ => return Err(wrong_usage()),
            }
        }
        _ => return Err(wrong_usage()),
    }

    game.send_all(wire().border(&game.level.border));

    Ok("Changed the world border".into())
}

fn say(game: &mut Game, call: &Call) -> Outcome {
    let message = call.required_rest(0)?;
    game.broadcast(&format!("§d[{}] {message}", call.source.name));

    Ok(String::new())
}

fn reason_or(call: &Call, index: usize, fallback: &str) -> String {
    let reason = text::colorize(call.rest(index));

    match reason.is_empty() {
        true => fallback.to_string(),
        false => reason,
    }
}

fn kick(game: &mut Game, call: &Call) -> Outcome {
    call.arg(0)?;
    let targets = call.player_targets(game, 0)?;
    let reason = reason_or(call, 1, "Kicked by an operator");
    targets.iter().for_each(|id| game.kick(*id, &reason));

    Ok(format!("Kicked {}", game.names_of(&targets)))
}

fn ban(game: &mut Game, call: &Call) -> Outcome {
    let reason = reason_or(call, 1, "Banned by an operator");
    let mut entry = game.entry(call.arg(0)?, &reason)?;
    entry.source = call.source.name.clone();
    let name = entry.name.clone();
    game.access.add(List::Banned, entry);
    if let Some(id) = game.player_by_name(&name) {
        game.kick(id, &format!("§cYou are banned from this server.\n§7{reason}"));
    }

    Ok(format!("Banned {name}"))
}

fn ban_ip(game: &mut Game, call: &Call) -> Outcome {
    let target = call.arg(0)?;
    let online = game.player_by_name(target).map(|id| game.players[&id].address.ip().to_string());
    let typed = target.parse::<IpAddr>().ok().map(|ip| ip.to_string());
    let ip = online.or(typed).ok_or_else(|| format!("{target} is not an address or online player"))?;
    let reason = reason_or(call, 1, "Banned by an operator");
    let entry = Entry {
        name: ip.clone(),
        reason: reason.clone(),
        source: call.source.name.clone(),
        created: access::now(),
        ..Entry::default()
    };
    game.access.add(List::Addresses, entry);
    let hit = game.players.values().filter(|player| player.address.ip().to_string() == ip);
    let hit: Vec<i32> = hit.map(Player::id).collect();
    hit.into_iter()
        .for_each(|id| game.kick(id, &format!("§cYou are banned from this server.\n§7{reason}")));

    Ok(format!("Banned the address {ip}"))
}

fn pardon(game: &mut Game, call: &Call) -> Outcome {
    let name = call.arg(0)?;
    let removed = game.access.remove(List::Banned, name);

    removed.then(|| format!("Unbanned {name}")).ok_or_else(|| format!("{name} is not banned"))
}

fn pardon_ip(game: &mut Game, call: &Call) -> Outcome {
    let ip = call.arg(0)?;
    let removed = game.access.remove(List::Addresses, ip);

    removed.then(|| format!("Unbanned {ip}")).ok_or_else(|| format!("{ip} is not banned"))
}

fn entry_names(entries: &[Entry]) -> String {
    let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();

    names.join(", ")
}

fn banlist(game: &mut Game, _: &Call) -> Outcome {
    let players = entry_names(game.access.entries(List::Banned));
    let addresses = entry_names(game.access.entries(List::Addresses));

    Ok(format!("Banned players: {players}\nBanned addresses: {addresses}"))
}

fn op(game: &mut Game, call: &Call) -> Outcome {
    let entry = game.entry(call.arg(0)?, "")?;
    let name = entry.name.clone();
    game.access.add(List::Operators, entry);
    if let Some(id) = game.player_by_name(&name) {
        game.players[&id].tell("§eYou are now an operator");
    }

    Ok(format!("{name} is now an operator"))
}

fn deop(game: &mut Game, call: &Call) -> Outcome {
    let name = call.arg(0)?;
    let removed = game.access.remove(List::Operators, name);

    removed
        .then(|| format!("{name} is no longer an operator"))
        .ok_or_else(|| format!("{name} is not an operator"))
}

fn whitelist(game: &mut Game, call: &Call) -> Outcome {
    match call.arg(0)? {
        word @ ("on" | "off") => {
            game.config.whitelist = word == "on";
            Ok(format!("The whitelist is {word} until the next restart. Change gravel.toml to keep it."))
        }
        "add" => {
            let entry = game.entry(call.arg(1)?, "")?;
            let name = entry.name.clone();
            game.access.add(List::Whitelist, entry);
            Ok(format!("Added {name} to the whitelist"))
        }
        "remove" => {
            let name = call.arg(1)?;
            let removed = game.access.remove(List::Whitelist, name);
            removed.then(|| format!("Removed {name}")).ok_or_else(|| format!("{name} is not whitelisted"))
        }
        "list" => Ok(format!("Whitelisted: {}", entry_names(game.access.entries(List::Whitelist)))),
        _ => Err(wrong_usage()),
    }
}

fn save(game: &mut Game, _: &Call) -> Outcome {
    game.save_all();

    Ok("Saved the world".into())
}

fn stop(game: &mut Game, _: &Call) -> Outcome {
    game.stop();

    Ok("Stopping the server".into())
}

fn save_off(game: &mut Game, _: &Call) -> Outcome {
    game.saves = false;

    Ok("The world is no longer saved by itself".into())
}

fn save_on(game: &mut Game, _: &Call) -> Outcome {
    game.saves = true;

    Ok("The world is saved by itself again".into())
}

fn idle_timeout(game: &mut Game, call: &Call) -> Outcome {
    call.arg(0)?;
    game.config.idle_minutes = call.number(0, 0u64)?;

    Ok(format!("Players are kicked after {} idle minutes", game.config.idle_minutes))
}

fn toggle_downfall(game: &mut Game, _: &Call) -> Outcome {
    let raining = !game.level.raining;
    game.set_weather(raining, false, 12000);

    Ok("Changed the weather".into())
}
