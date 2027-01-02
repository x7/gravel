use super::tally::ITEMS;
use super::{Call, Outcome, Source, find_item, loaded, wrong_usage};
use crate::data::enchantments;
use crate::data::items;
use crate::game::Game;
use crate::game::block_entity::BlockEntity;
use crate::game::entity::EntityKind;
use crate::game::inventory::{ARMOR, HOTBAR};
use crate::game::player::Player;
use crate::game::saving::is_known;
use crate::item::{ItemStack, Slot};
use crate::nbt::Compound;
use crate::snbt;
use crate::world::level::double_list;
use crate::world::position::BlockPos;

pub fn summon(game: &mut Game, call: &Call) -> Outcome {
    let name = call.arg(0)?;
    let pos = match call.args.len() {
        1 => call.source.pos,
        _ => call.position(game, 1)?,
    };
    let dimension = call.dimension();
    loaded(game, dimension, BlockPos::containing(pos))?;
    if name.eq_ignore_ascii_case("LightningBolt") {
        game.lightning(dimension, BlockPos::containing(pos));
        return Ok("Struck lightning".into());
    }

    let tag = call.tag(4)?;
    if let (Some(kind), None) = (crate::game::mob::by_name(name), &tag) {
        let id = game.spawn_wild(dimension, pos, kind);
        game.announce(id, "DEFAULT");
        return Ok(format!("Summoned {name}"));
    }

    let mut whole = tag.unwrap_or_default().with("id", name);
    whole.set("Pos", double_list(&[pos.x, pos.y, pos.z]));
    if !is_known(&whole) {
        return Err(format!("There is no entity called {name}"));
    }

    let made = game.revive_entity(dimension, &whole);

    made.map(|_| format!("Summoned {name}"))
        .ok_or_else(|| format!("{name} needs more data to be summoned"))
}

pub fn entitydata(game: &mut Game, call: &Call) -> Outcome {
    let targets = call.targets(game, 0)?;
    let tag = call.tag(1)?.ok_or_else(wrong_usage)?;
    let mut changed = 0;
    for id in &targets {
        let before = game.entities.contains_key(id).then(|| game.save_entity(*id));
        changed += (game.entities.contains_key(id)
            && game.merge_entity(*id, &tag)
            && before != Some(game.save_entity(*id))) as i32;
    }

    game.affected = changed;
    if changed == 0 {
        return Err("The data tag did not change anything".into());
    }

    Ok(format!("Changed the data of {changed} entities"))
}

pub fn whole_tag(game: &Game, id: i32) -> Compound {
    match game.players.get(&id) {
        Some(player) => crate::game::join::save(player),
        None => game.save_entity(id).unwrap_or_default(),
    }
}

pub fn testfor(game: &mut Game, call: &Call) -> Outcome {
    let targets = call.required_targets(game, 0)?;
    let tag = call.tag(1)?;
    let fits = |id: &&i32| tag.as_ref().is_none_or(|tag| snbt::contains(&whole_tag(game, **id), tag));
    let found: Vec<i32> = targets.iter().filter(fits).copied().collect();
    game.affected = found.len() as i32;
    if found.is_empty() {
        return Err("Nothing matches the data tag".into());
    }

    Ok(format!("Found {}", game.names_of(&found)))
}

pub fn execute(game: &mut Game, call: &Call) -> Outcome {
    let targets = call.required_targets(game, 0)?;
    let detects = call.arg(4)? == "detect";
    let rest = [4, 10][detects as usize];
    let line = call.required_rest(rest)?.trim_start_matches('/').to_string();
    let mut worked = 0;
    let mut problem = "The command did not work for anyone".to_string();
    for id in targets {
        let Some(body) = game.body(id) else {
            continue;
        };

        let mut source = Source {
            entity: Some(id),
            name: String::new(),
            dimension: body.dimension,
            pos: body.pos,
            trusted: call.source.trusted,
            block: None,
        };
        source.name = game.entity_name(id).unwrap_or_default();
        source.pos = call.within(&source).position(game, 1)?;
        if detects && !detected(game, &call.within(&source))? {
            continue;
        }

        match game.run_as(&source, &line) {
            Ok(_) => worked += 1,
            Err(reason) => problem = reason,
        }
    }

    game.affected = worked;

    match worked {
        0 => Err(problem),
        _ => Ok(String::new()),
    }
}

fn detected(game: &Game, call: &Call) -> Result<bool, String> {
    let pos = BlockPos::containing(call.position(game, 5)?);
    let (wanted, data) = (call.block(8)?, call.data(9)?);
    let found = game.world(call.dimension()).block(pos);

    Ok(found.id() == wanted.id() && data.is_none_or(|data| data == found.meta()))
}

fn stack_from(call: &Call, index: usize) -> Result<ItemStack, String> {
    let item = find_item(call.arg(index)?)?;
    let count = call.number(index + 1, 1i32)?.clamp(1, 64) as u8;
    let mut ret = ItemStack::new(item, count, call.number(index + 2, 0i16)?);
    ret.tag = call.tag(index + 3)?.map(Into::into);

    Ok(ret)
}

pub fn give(game: &mut Game, call: &Call) -> Outcome {
    let item = find_item(call.arg(1)?)?;
    let targets = call.player_targets(game, 0)?;
    let amount = call.number(2, 1i32)?.clamp(1, 2304);
    let mut stack = ItemStack::new(item, 1, call.number(3, 0i16)?);
    stack.tag = call.tag(4)?.map(Into::into);
    for id in &targets {
        let mut left = amount;
        while left > 0 {
            let count = left.min(items::stack_size(item) as i32);
            game.give(*id, stack.with_count(count as u8));
            left -= count;
        }
    }

    game.affected = targets.len() as i32;
    game.record(ITEMS, amount * targets.len() as i32);

    Ok(format!("Gave {amount} {} to {}", items::name(item), game.names_of(&targets)))
}

pub fn clear(game: &mut Game, call: &Call) -> Outcome {
    let targets = call.player_targets(game, 0)?;
    let item = call.args.get(1).map(|name| find_item(name)).transpose()?;
    let damage = call.number(2, -1i16)?;
    let limit = call.number(3, -1i32)?;
    let tag = call.tag(4)?;
    let fits = |stack: &ItemStack| {
        let tagged = tag.as_ref().is_none_or(|tag| stack.tag.as_ref().is_some_and(|found| snbt::contains(found, tag)));
        tagged && item.is_none_or(|item| stack.id == item) && (damage < 0 || stack.damage == damage)
    };
    let mut removed = 0;
    for id in &targets {
        let player = game.players.get_mut(id).unwrap();
        let mut left = [limit, i32::MAX][(limit <= 0) as usize];
        for slot in player.inventory.slots.iter_mut().chain([&mut player.cursor]) {
            let Some(stack) = slot.as_ref().filter(|stack| fits(stack)) else {
                continue;
            };

            let taken = left.min(stack.count as i32);
            removed += taken;
            if limit != 0 {
                left -= taken;
                crate::item::take_from(slot, taken as u8);
            }
        }

        player.show_pockets();
    }

    game.affected = removed;
    game.record(ITEMS, removed);
    if removed == 0 {
        return Err("There were no items to remove".into());
    }

    if limit == 0 {
        return Ok(format!("{} has {removed} items like that", game.names_of(&targets)));
    }

    let word = ["Removed", "Found"][(limit == 0) as usize];

    Ok(format!("{word} {removed} items on {}", game.names_of(&targets)))
}

pub fn enchant(game: &mut Game, call: &Call) -> Outcome {
    let name = call.arg(1)?;
    let by_id = name.parse().ok().and_then(enchantments::get);
    let enchantment = by_id.or_else(|| enchantments::find(name));
    let enchantment = enchantment.ok_or_else(|| format!("There is no enchantment called {name}"))?;
    let level = call.number(2, 1i16)?.clamp(1, 255);
    let targets = call.player_targets(game, 0)?;
    let mut done = 0;
    for id in &targets {
        if let Some(stack) = game.players.get_mut(id).unwrap().inventory.held_mut() {
            stack.set_enchantment(enchantment.id, level);
            done += 1;
        }
    }

    game.affected = done;
    if done == 0 {
        return Err("Nobody there is holding an item".into());
    }

    Ok(format!("Added {} {level} to the item of {}", enchantment.name, game.names_of(&targets)))
}

fn place_of(name: &str) -> Option<(&str, usize)> {
    let name = name.strip_prefix("slot.")?;
    let last = name.rsplit_once('.');
    let armor = |part: &str| ["feet", "legs", "chest", "head"].iter().position(|slot| *slot == part);

    match (name, last) {
        ("weapon", _) => Some(("weapon", 0)),
        ("horse.saddle", _) => Some(("container", 0)),
        ("horse.armor", _) => Some(("container", 1)),
        (_, Some(("armor", part))) => Some(("armor", armor(part)?)),
        (_, Some(("horse", part))) => Some(("container", part.parse::<usize>().ok()? + 2)),
        (_, Some((group, part))) => Some((group, part.parse().ok()?)),
        _ => None,
    }
}

fn player_slot<'g>(player: &'g mut Player, (group, idx): (&str, usize)) -> Option<&'g mut Slot> {
    player.show_pockets();
    let index = match group {
        "weapon" => player.inventory.held,
        "armor" => ARMOR + 3 - idx,
        "hotbar" if idx < HOTBAR => idx,
        "inventory" if idx < 27 => HOTBAR + idx,
        "enderchest" => return player.ender_chest.get_mut(idx),
        _ => return None,
    };

    player.inventory.slots.get_mut(index)
}

fn entity_slot<'g>(game: &'g mut Game, id: i32, name: &str) -> Option<&'g mut Slot> {
    let (group, idx) = place_of(name)?;
    if let Some(player) = game.players.get_mut(&id) {
        return player_slot(player, (group, idx));
    }

    let entity = game.entities.get_mut(&id)?;
    let worn = match group {
        "weapon" => 0,
        "armor" => idx + 1,
        "container" => return entity.slots_mut()?.get_mut(idx),
        _ => return None,
    };

    match &mut entity.kind {
        EntityKind::Mob(mob) => mob.gear.get_mut(worn),
        EntityKind::Stand(stand) => stand.gear.get_mut(worn),
        _ => None,
    }
}

pub fn replaceitem(game: &mut Game, call: &Call) -> Outcome {
    let on_block = match call.arg(0)? {
        "block" => true,
        "entity" => false,
        _ => return Err(wrong_usage()),
    };
    let start = [2, 4][on_block as usize];
    let name = call.arg(start)?;
    let stack = match call.arg(start + 1)? {
        "air" | "minecraft:air" => None,
        _ => Some(stack_from(call, start + 1)?),
    };
    let missing = || format!("There is no slot called {name} there");
    if on_block {
        let pos = BlockPos::containing(call.position(game, 1)?);
        let idx = place_of(name).filter(|(group, _)| *group == "container").ok_or_else(missing)?.1;
        let dimension = call.dimension();
        let slots = game.world_mut(dimension).block_entity_mut(pos).and_then(BlockEntity::slots_mut);
        *slots.and_then(|slots| slots.get_mut(idx)).ok_or_else(missing)? = stack;
        game.containers_changed(dimension, pos);
        return Ok("Replaced the item".into());
    }

    let targets = call.required_targets(game, 1)?;
    let mut done = 0;
    for id in targets {
        if let Some(slot) = entity_slot(game, id, name) {
            *slot = stack.clone();
            done += 1;
        }
    }

    game.affected = done;

    match done {
        0 => Err(missing()),
        _ => Ok(format!("Replaced the item of {done} targets")),
    }
}
