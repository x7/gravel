use std::collections::BTreeSet;

use super::Calls;
use super::hooks::Answer;
use super::wire::{Args, Pack, Place, Spot, Value, strings_tag};
use crate::game::Game;
use crate::game::player::{GameMode, Player};
use crate::nbt::Tag;
use crate::text;
use crate::version::{rules, wire};
use crate::world::Dimension;
use crate::world::position::BlockPos;

pub const FLY_SPEED: f32 = 0.05;
pub const WALK_SPEED: f32 = 0.1;

pub struct Custom {
    pub display: Option<String>,
    pub listed_as: Option<String>,
    pub compass: Option<BlockPos>,
    pub sleepless: bool,
    pub time_offset: i64,
    pub time_relative: bool,
    pub weather: Option<i32>,
    pub may_fly: Option<bool>,
    pub fly_speed: f32,
    pub walk_speed: f32,
    pub board: i32,
    pub health_scale: Option<f32>,
    pub watching: Option<i32>,
    pub channels: BTreeSet<String>,
    pub first: i64,
    pub last: i64,
    pub known: bool,
    pub collides: bool,
    pub locale: String,
    pub hidden: BTreeSet<i32>,
    pub pushed: bool,
    pub drawn_maps: BTreeSet<i16>,
    pub clicked: BlockPos,
    pub answered: Option<(i64, Answer)>,
    pub stepped: Option<Place>,
    pub closing: bool,
}

impl Default for Custom {
    fn default() -> Self {
        Custom {
            display: None,
            listed_as: None,
            compass: None,
            sleepless: false,
            time_offset: 0,
            time_relative: true,
            weather: None,
            may_fly: None,
            fly_speed: FLY_SPEED,
            walk_speed: WALK_SPEED,
            board: 0,
            health_scale: None,
            watching: None,
            channels: BTreeSet::new(),
            first: 0,
            last: 0,
            known: false,
            collides: true,
            locale: "en_US".into(),
            hidden: BTreeSet::new(),
            pushed: false,
            drawn_maps: BTreeSet::new(),
            clicked: BlockPos::default(),
            answered: None,
            stepped: None,
            closing: false,
        }
    }
}

pub const CALLS: Calls = &[
    ("player.get", get),
    ("player.set", set),
    ("player.message", |game, args| player(game, args)?.answer(args.text(1))),
    ("player.json", |game, args| send(game, args, wire().raw_chat(args.text(1), 0))),
    ("player.kick", kick),
    ("player.chat", chat),
    ("player.save", |game, args| player(game, args).map(|player| game.save_player(player)).and(None)),
    ("player.note", note),
    ("player.sound", sound),
    ("player.block", |game, args| {
        send(game, args, wire().block_change(args.spot(1).1, crate::data::blocks::BlockState(args.number(2) as u16)))
    }),
    ("player.sign", sign),
    ("player.map", show_map),
    ("player.refresh", refresh),
    ("player.stat", |game, args| player(game, args)?.stats.get(args.text(1)).copied().unwrap_or(0).pack()),
    ("player.set_stat", set_stat),
    ("player.experience", experience),
    ("player.hide", hide),
    ("player.pack", |game, args| send(game, args, wire().resource_pack(args.text(1), "null"))),
    ("player.title", title),
    ("player.title_reset", |game, args| send(game, args, wire().title_action(4))),
    ("player.plugin", |game, args| {
        send(game, args, wire().plugin_message(args.text(1), args.get(2).map_or(&[], Tag::as_bytes)))
    }),
    ("player.respawn", respawn),
];

fn player<'g>(game: &'g Game, args: &Args) -> Option<&'g Player> {
    game.players.get(&args.number(0))
}

fn send(game: &Game, args: &Args, packet: bytes::Bytes) -> Value {
    player(game, args)?.send(packet);

    None
}

impl Player {
    fn answer(&self, message: &str) -> Value {
        self.tell(message);

        None
    }
}

fn get(game: &mut Game, args: &Args) -> Value {
    let player = player(game, args)?;
    let custom = &player.custom;
    match args.text(1) {
        "display" => custom.display.clone().pack(),
        "listed_as" => custom.listed_as.clone().pack(),
        "sneaking" => player.sneaking.pack(),
        "sprinting" => player.sprinting.pack(),
        "sleepless" => custom.sleepless.pack(),
        "time_offset" => custom.time_offset.pack(),
        "time_relative" => custom.time_relative.pack(),
        "weather" => custom.weather.pack(),
        "progress" => player.progress.pack(),
        "level" => player.level.pack(),
        "next_level" => (rules().level_cost)(player.level).pack(),
        "experience" => player.total_experience.pack(),
        "exhaustion" => player.exhaustion.pack(),
        "saturation" => player.saturation.pack(),
        "food" => player.food.pack(),
        "can_fly" => player.can_fly().pack(),
        "flying" => player.flying.pack(),
        "fly_speed" => custom.fly_speed.pack(),
        "walk_speed" => custom.walk_speed.pack(),
        "board" => custom.board.pack(),
        "watching" => custom.watching.pack(),
        "cursor" => player.cursor.pack(),
        "sleeping" => player.sleeping.is_some().pack(),
        "sleep_ticks" => player.sleep_ticks.pack(),
        "mode" => player.mode.id().pack(),
        "blocking" => player.is_blocking().pack(),
        "channels" => strings_tag(&custom.channels).pack(),
        "first" => custom.first.pack(),
        "last" => custom.last.pack(),
        "known" => custom.known.pack(),
        "collides" => custom.collides.pack(),
        "locale" => custom.locale.clone().pack(),
        "held" => (player.inventory.held as i32).pack(),
        "bed" => game.bed_place(player).pack(),
        _ => None,
    }
}

fn set(game: &mut Game, args: &Args) -> Value {
    let (id, key) = (args.number(0), args.text(1));
    let word = args.get(2).and_then(Tag::as_str).map(str::to_string);
    let (number, decimal) = (args.number(2), args.decimal(2) as f32);
    let player = game.players.get_mut(&id)?;
    match key {
        "display" => player.custom.display = word,
        "sneaking" => player.sneaking = args.flag(2),
        "sprinting" => player.sprinting = args.flag(2),
        "sleepless" => player.custom.sleepless = args.flag(2),
        "progress" => player.progress = decimal,
        "level" => player.level = number,
        "experience" => player.total_experience = number,
        "exhaustion" => player.exhaustion = decimal,
        "saturation" => player.saturation = decimal,
        "food" => player.food = number,
        "collides" => player.custom.collides = args.flag(2),
        "cursor" => player.cursor = args.item(2),
        "bed" | "forced_bed" => set_bed(player, args.get(2).and_then(Tag::as_spot), key == "forced_bed"),
        "held" => {
            player.inventory.held = number.clamp(0, 8) as usize;
            player.send(wire().held_slot(player.inventory.held));
        }
        "health_scale" => {
            player.custom.health_scale = args.get(2).map(|_| decimal);
            player.shown_health = (-1.0, -1, -1.0);
            player.shown_speed = (false, -1, -1);
        }
        "compass" => {
            let Spot(_, spot) = args.get(2)?.as_spot()?;
            player.custom.compass = Some(spot);
            player.send(wire().spawn_point(spot));
        }
        "can_fly" | "flying" | "fly_speed" | "walk_speed" => set_flight(player, key, args),
        "mode" => {
            game.set_mode(id, GameMode::from_id(number as i64));
        }
        "board" => game.switch_board(id, number),
        "listed_as" => {
            let packets = wire().list_name(&player.listed(), word.as_deref());
            player.custom.listed_as = word;
            packets.into_iter().for_each(|packet| game.send_all(packet));
        }
        "time_offset" | "time_relative" => {
            set_time(player, key, args);
            game.send_time_to(&game.players[&id]);
        }
        "weather" => {
            player.custom.weather = args.id(2);
            game.send_weather_to(&game.players[&id]);
        }
        "watching" => {
            player.custom.watching = args.id(2);
            player.send(wire().camera(args.id(2).unwrap_or(id)));
        }
        _ => {}
    }

    None
}

fn set_time(player: &mut Player, key: &str, args: &Args) {
    match key {
        "time_offset" => player.custom.time_offset = args.get(2).and_then(Tag::as_i64).unwrap_or(0),
        _ => player.custom.time_relative = args.flag(2),
    }
}

fn set_bed(player: &mut Player, spot: Option<Spot>, forced: bool) {
    let spot = spot.map(|spot| spot.1);
    player.bed = spot.filter(|_| !forced);
    player.home = spot.filter(|_| forced);
}

fn set_flight(player: &mut Player, key: &str, args: &Args) {
    let speed = args.decimal(2) as f32;
    match key {
        "fly_speed" => player.custom.fly_speed = speed,
        "walk_speed" => {
            player.custom.walk_speed = speed;
            player.shown_speed = (false, -1, -1);
        }
        "can_fly" => {
            player.custom.may_fly = Some(args.flag(2));
            player.flying &= args.flag(2);
        }
        _ => player.flying = args.flag(2),
    }

    player.floating = 0;
    player.send_abilities();
}

impl Game {
    fn bed_place(&self, player: &Player) -> Value {
        let pos = player.bed.or(player.home)?;

        let place = Place {
            dimension: Dimension::Overworld,
            pos: pos.middle(),
            yaw: 0.0,
            pitch: 0.0,
        };

        place.pack()
    }
}

fn kick(game: &mut Game, args: &Args) -> Value {
    game.kick(args.number(0), args.text(1));

    None
}

fn chat(game: &mut Game, args: &Args) -> Value {
    game.say_as(args.number(0), args.text(1));

    None
}

fn note(game: &mut Game, args: &Args) -> Value {
    let Spot(_, pos) = args.spot(1);
    let (instrument, note) = (args.number(2) as u8, args.number(3) as u8);
    let player = player(game, args)?;
    let (name, pitch) = crate::game::redstone::note_sound(instrument, note);
    player.send(wire().sound(name, pos.center(), 3.0, pitch));
    player.send(wire().block_action(pos, instrument, note, crate::data::blocks::NOTEBLOCK));

    None
}

fn sound(game: &mut Game, args: &Args) -> Value {
    let (volume, pitch) = (args.decimal(3) as f32, args.decimal(4) as f32);

    send(game, args, wire().sound(args.text(2), args.place(1).pos, volume, pitch))
}

fn sign(game: &mut Game, args: &Args) -> Value {
    let lines = args.get(2)?.as_list();
    let line = |idx: usize| lines.get(idx).and_then(Tag::as_str).unwrap_or("");
    let lines: [String; 4] = std::array::from_fn(|idx| text::json(line(idx)));

    send(game, args, wire().sign(args.spot(1).1, &lines))
}

fn show_map(game: &mut Game, args: &Args) -> Value {
    game.show_map(args.number(0), args.number(1) as i16);

    None
}

fn refresh(game: &mut Game, args: &Args) -> Value {
    game.players.get_mut(&args.number(0))?.shown.clear();

    None
}

fn set_stat(game: &mut Game, args: &Args) -> Value {
    let (id, name) = (args.number(0), args.text(1));
    let had = player(game, args)?.stats.get(name).copied().unwrap_or(0);
    match (name.strip_prefix("achievement."), args.number(2)) {
        (Some(name), 0) => game.take_achievement(id, name),
        (Some(name), _) => game.award(id, name),
        (None, value) => game.count_stat(id, name, value - had),
    }

    None
}

fn experience(game: &mut Game, args: &Args) -> Value {
    game.players.get_mut(&args.number(0))?.add_experience(args.number(1).max(0));

    None
}

fn hide(game: &mut Game, args: &Args) -> Value {
    let (id, other, hides) = (args.number(0), args.number(1), args.flag(2));
    let shown = game.players.get(&other).map(|other| other.listing());
    let removal = game.players.get(&other).map(|other| wire().list_remove(&other.listed()));
    let player = game.players.get_mut(&id)?;
    let changed = match hides {
        true => player.custom.hidden.insert(other),
        false => player.custom.hidden.remove(&other),
    };
    if !changed {
        return None;
    }

    if hides {
        player.send(wire().destroy(&[other]));
        player.send(removal?);
        game.players.get_mut(&other)?.body.tracker.viewers.remove(&id);
        return None;
    }

    player.send(shown?);

    None
}

fn title(game: &mut Game, args: &Args) -> Value {
    let player = player(game, args)?;
    for (index, action) in [(2, 1), (1, 0)] {
        if let Some(line) = args.get(index).and_then(Tag::as_str) {
            player.send(wire().title_json(action, &text::json(line)));
        }
    }

    None
}

fn respawn(game: &mut Game, args: &Args) -> Value {
    if game.players.contains_key(&args.number(0)) {
        game.respawn(args.number(0));
    }

    None
}
