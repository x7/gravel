use super::Calls;
use super::wire::{Args, Pack, Value, strings_tag};
use crate::data::effects::from_potion;
use crate::data::{enchantments, items};
use crate::game::Game;
use crate::game::access::{Access, Entry, List};
use crate::game::player::GameMode;
use crate::game::saving::write_effects;
use crate::nbt::{Compound, Tag};
use crate::net::{Profile, format_uuid, offline_uuid, parse_uuid};
use crate::world::generator::climate;
use crate::world::level::read_player;
use crate::{log, snbt, text};

pub const CALLS: Calls = &[
    ("log", |_, args| {
        let write = [log::info, log::warn, log::error][args.number(0).clamp(0, 2) as usize];
        args.text(1).lines().for_each(write);
        None
    }),
    ("console.message", |game, args| {
        game.answer(None, args.text(0));
        None
    }),
    ("command.own", |game, args| {
        let sender = args.id(0).filter(|id| *id >= 0);
        game.run_own_command(sender, args.text(1)).pack()
    }),
    ("server.get", |game, args| get(game, args.text(0))),
    ("server.set", set),
    ("server.limit", |game, args| limit(args.text(0)).map(|index| game.limits[index]).pack()),
    ("server.set_limit", |game, args| {
        game.limits[limit(args.text(0))?] = args.number(1).max(0);
        None
    }),
    ("server.stop", |game, _| {
        game.stop();
        None
    }),
    ("bans.all", |game, args| {
        let entries = game.access.entries(ban_list(args)).iter();
        entries.map(|entry| Tag::Compound(write_ban(entry))).collect::<Vec<Tag>>().pack()
    }),
    ("bans.add", ban),
    ("bans.remove", |game, args| game.access.remove(ban_list(args), args.text(1)).pack()),
    ("offline.find", find_player),
    ("offline.get", offline_part),
    ("offline.set", set_offline),
    ("kinds.enchantments", |_, _| enchantments::all().iter().map(write_enchantment).collect::<Vec<Tag>>().pack()),
    ("kinds.fits", |_, args| {
        enchantments::get(args.number(0) as i16).is_some_and(|kind| kind.fits(args.number(1) as i16)).pack()
    }),
    ("kinds.item_id", |_, args| (items::find(args.text(0)).unwrap_or(0) as i32).pack()),
    ("kinds.item_name", |_, args| items::name(args.number(0) as i16).pack()),
    ("kinds.potion", |_, args| write_effects(&from_potion(args.number(0) as i16)).pack()),
    ("kinds.biome", |_, args| {
        let (warmth, wetness) = climate(args.number(0) as u8);
        [warmth, wetness][(args.text(1) == "rainfall") as usize].pack()
    }),
    ("text.json", |_, args| text::json(args.text(0)).pack()),
    ("text.old", |_, args| text::legacy_from_json(args.text(0)).pack()),
    ("text.tag", |_, args| snbt::parse(args.text(0)).ok().pack()),
    ("skull.profile", skull),
    ("login.checked", |game, args| {
        let refusal = args.get(1).and_then(Tag::as_str).map(str::to_string);
        game.finish_check(args.number(0), refusal);
        None
    }),
];

fn limit(key: &str) -> Option<usize> {
    ["monsters", "animals", "water", "ambient"].iter().position(|known| *known == key)
}

fn uuids(entries: &[Entry]) -> Tag {
    strings_tag(entries.iter().map(|entry| format_uuid(entry.uuid)))
}

fn known_players(game: &Game) -> Tag {
    let files = std::fs::read_dir(game.folder.join("playerdata")).into_iter().flatten().flatten();
    let names = files.filter_map(|file| Some(file.file_name().to_str()?.strip_suffix(".dat")?.to_string()));

    strings_tag(names)
}

fn get(game: &Game, key: &str) -> Value {
    let config = &game.config;
    match key {
        "version" => env!("CARGO_PKG_VERSION").pack(),
        "minecraft" => crate::version::current().api.pack(),
        "max_players" => (config.max_players as i32).pack(),
        "port" => (config.port as i32).pack(),
        "view_distance" => config.view_distance.pack(),
        "address" => config.address.trim_start_matches("0.0.0.0").pack(),
        "whitelist" => config.whitelist.pack(),
        "listed" => uuids(&game.access.whitelist).pack(),
        "banned" => uuids(&game.access.banned).pack(),
        "operators" => uuids(&game.access.operators).pack(),
        "known" => known_players(game).pack(),
        "spawn_protection" => config.spawn_protection.pack(),
        "online_mode" => config.online_mode.pack(),
        "allow_flight" => config.allow_flight.pack(),
        "mode" => GameMode::parse(&config.gamemode).unwrap_or(GameMode::Survival).id().pack(),
        "motd" => text::colorize(&config.motd).pack(),
        "icon" => game.gate.status.lock().unwrap().favicon.clone().pack(),
        "idle_timeout" => (config.idle_minutes as i32).pack(),
        _ => None,
    }
}

fn set(game: &mut Game, args: &Args) -> Value {
    let number = args.number(1);
    match args.text(0) {
        "whitelist" => game.config.whitelist = args.flag(1),
        "spawn_protection" => game.config.spawn_protection = number,
        "mode" => game.config.gamemode = number.to_string(),
        "idle_timeout" => game.config.idle_minutes = number.max(0) as u64,
        _ => {}
    }

    None
}

fn ban_list(args: &Args) -> List {
    [List::Banned, List::Addresses][(args.text(0) == "IP") as usize]
}

fn write_ban(entry: &Entry) -> Compound {
    let ret = Compound::new()
        .with("target", entry.name.as_str())
        .with("reason", entry.reason.as_str())
        .with("source", entry.source.as_str())
        .with("created", entry.created);

    entry.expires.into_iter().fold(ret, |ret, expires| ret.with("expires", expires))
}

fn ban(game: &mut Game, args: &Args) -> Value {
    let list = ban_list(args);
    let saved = args.get(1)?.as_compound()?;
    let text = |key: &str, fallback: &str| saved.string(key).unwrap_or(fallback).to_string();
    let target = saved.string("target")?;
    let known = match list {
        List::Addresses => Entry {
            name: target.to_string(),
            ..Entry::default()
        },
        _ => game.entry(target, "").ok()?,
    };
    let entry = Entry {
        reason: text("reason", "Banned by an operator."),
        source: text("source", "(Unknown)"),
        created: saved.int_or("created", 0),
        expires: saved.int("expires"),
        ..known
    };
    game.access.add(list, entry);

    None
}

fn find_player(game: &mut Game, args: &Args) -> Value {
    let name = args.text(0);
    let known = game.names.iter().find(|(_, known)| known.eq_ignore_ascii_case(name));
    let known = known.map(|(uuid, name)| (*uuid, name.clone()));
    let looked_up = || game.entry(name, "").ok().map(|entry| (entry.uuid, entry.name));
    let (uuid, name) = known.or_else(looked_up).unwrap_or_else(|| (offline_uuid(name), name.to_string()));

    Compound::new().with("uuid", format_uuid(uuid)).with("name", name).pack()
}

fn on_list(access: &Access, key: &str, uuid: u128) -> Option<bool> {
    Some(access.contains(list_named(key)?, uuid))
}

fn list_named(key: &str) -> Option<List> {
    match key {
        "banned" => Some(List::Banned),
        "listed" => Some(List::Whitelist),
        "operator" => Some(List::Operators),
        _ => None,
    }
}

fn offline_part(game: &mut Game, args: &Args) -> Value {
    let (id, key) = (args.text(0), args.text(1));
    let uuid = parse_uuid(id)?;
    if let Some(listed) = on_list(&game.access, key, uuid) {
        return listed.pack();
    }

    if key == "name" {
        return game.names.get(&uuid).cloned().pack();
    }

    let saved = read_player(&game.folder, &format_uuid(uuid))?;
    let played = saved.compound("bukkit");
    match key {
        "first" => played.and_then(|played| played.int("firstPlayed")).pack(),
        "last" => played.and_then(|played| played.int("lastPlayed")).pack(),
        "bed" => {
            let axis = |name| saved.int(name).map(|value| value as f64);
            let spot = [axis("SpawnX")?, axis("SpawnY")?, axis("SpawnZ")?];
            crate::world::level::double_list(&[0.0, spot[0], spot[1], spot[2], 0.0, 0.0]).pack()
        }
        _ => None,
    }
}

fn set_offline(game: &mut Game, args: &Args) -> Value {
    let list = list_named(args.text(2))?;
    let uuid = parse_uuid(args.text(0))?;
    let name = args.get(1).and_then(Tag::as_str).unwrap_or(args.text(0)).to_string();
    if !args.flag(3) {
        let known = game.access.entries(list).iter().find(|entry| entry.uuid == uuid);
        let name = known.map_or(name, |entry| entry.name.clone());
        game.access.remove(list, &name);
        return None;
    }

    let entry = Entry {
        uuid,
        name,
        source: "Plugin".into(),
        created: crate::game::access::now(),
        ..Entry::default()
    };
    game.access.add(list, entry);

    None
}

fn write_enchantment(kind: &enchantments::Enchantment) -> Tag {
    let enemies = enchantments::all().iter().filter(|other| kind.id == other.id || kind.rejects(other));
    let enemies = enemies.map(|other| Tag::Int(other.id as i32)).collect::<Vec<Tag>>();

    Tag::Compound(
        Compound::new()
            .with("id", kind.id as i32)
            .with("max", kind.max_level as i32)
            .with("target", kind.category.as_str())
            .with("enemies", enemies),
    )
}

pub fn profile_tag(profile: &Profile) -> Compound {
    let properties = profile.properties.iter().fold(Compound::new(), |ret, property| {
        let entry = Compound::new().with("Value", property.value.as_str());
        let entry = property
            .signature
            .iter()
            .fold(entry, |entry, signature| entry.with("Signature", signature.as_str()));
        ret.with(&property.name, vec![Tag::Compound(entry)])
    });
    let ret = Compound::new().with("Id", format_uuid(profile.uuid)).with("Name", profile.name.as_str());

    match profile.properties.is_empty() {
        true => ret,
        false => ret.with("Properties", properties),
    }
}

fn skull(game: &mut Game, args: &Args) -> Value {
    let name = args.text(0);
    if let Some(id) = game.player_by_name(name) {
        return profile_tag(&game.players[&id].profile).pack();
    }

    game.skin_of(name)
        .map(|profile| profile_tag(&profile))
        .unwrap_or_else(|| Compound::new().with("Name", name))
        .pack()
}
