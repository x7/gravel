use super::Calls;
use super::wire::{Args, Pack, Value, item_tag, read_item};
use crate::data::effects::Effect;
use crate::game::Game;
use crate::game::combat::{Cause, Damage};
use crate::game::commands::whole_tag;
use crate::game::entity::{Arrow, Entity, EntityKind, Living, Thrown};
use crate::game::saving::{read_effect, write_effects};
use crate::item::{ItemStack, Slot};
use crate::nbt::Tag;
use crate::net::{format_uuid, parse_uuid};
use crate::version::wire;
use crate::world::position::Vec3;

const DROP_CHANCE: f32 = 0.085;

pub const CALLS: Calls = &[
    ("entity.get", |game, args| get(game, args.number(0), args.text(1))),
    ("entity.set", set),
    ("entity.tag", |game, args| Some(whole_tag(game, args.number(0)).into())),
    ("entity.merge", merge),
    ("entity.teleport", teleport),
    ("entity.remove", remove),
    ("entity.mount", mount),
    ("entity.dismount", dismount),
    ("entity.status", status),
    ("entity.hurt", hurt),
    ("entity.launch", launch),
    ("entity.effect", add_effect),
    ("entity.uneffect", |game, args| game.remove_effect(args.number(0), args.number(1) as u8).pack()),
    ("entity.sees", sees),
    ("entity.worn", |game, args| worn(game, args.number(0), args.number(1) as usize).pack()),
    ("entity.wear", wear),
    ("entity.chance", |_, _| DROP_CHANCE.pack()),
    ("entity.set_chance", |_, _| None),
];

fn get(game: &Game, id: i32, key: &str) -> Value {
    let body = game.body(id)?;
    let living = game.living(id);
    match key {
        "uuid" => format_uuid(body.uuid).pack(),
        "kind" => game.entities.get(&id).map_or("Player", |entity| entity.kind.name()).pack(),
        "place" => body.place().pack(),
        "motion" => body.motion.pack(),
        "on_ground" => body.on_ground.pack(),
        "dimension" => body.dimension.id().pack(),
        "fire" => body.fire.pack(),
        "alive" => (!body.removed && living.is_none_or(|living| !living.is_dead())).pack(),
        "rider" => body.rider.pack(),
        "vehicle" => body.vehicle.pack(),
        "fall" => body.fall_distance.pack(),
        "age" => (body.age as i32).pack(),
        "name" => body.name.clone().pack(),
        "name_shown" => body.name_shown.pack(),
        "invulnerable" => body.invulnerable.pack(),
        "eyes" => game.players.get(&id).map_or(body.height * 0.85, |player| player.eye_height()).pack(),
        _ => match living.and_then(|living| get_living(game, living, key)) {
            None => get_kind(game.entities.get(&id)?, key),
            found => found,
        },
    }
}

fn get_living(game: &Game, living: &Living, key: &str) -> Value {
    match key {
        "health" => living.health.pack(),
        "max_health" => living.max_health.pack(),
        "air" => living.air.pack(),
        "last_damage" => living.last_damage.pack(),
        "resistant" => living.resistant.pack(),
        "resistant_max" => living.immunity.pack(),
        "attacker" => living.attacker.filter(|attacker| game.players.contains_key(attacker)).pack(),
        "effects" => write_effects(&living.effects).pack(),
        _ => None,
    }
}

fn get_kind(entity: &Entity, key: &str) -> Value {
    let mob = entity.mob();
    match (key, &entity.kind) {
        ("shooter", _) => entity.owner.pack(),
        ("power", _) => entity.blast.or(entity.default_blast()).pack(),
        ("item", EntityKind::Frame { item, .. }) => item.pack(),
        ("item", _) => entity.stack().map(item_tag),
        ("turn", EntityKind::Frame { turn, .. }) => (*turn).pack(),
        ("punch", EntityKind::Arrow(arrow)) => arrow.punch.pack(),
        ("persistent", _) => mob.is_none_or(|mob| mob.persistent).pack(),
        ("leash", _) => mob?.leash.pack(),
        ("target", _) => mob?.target.pack(),
        ("owner", _) => mob?.owner.map(format_uuid).pack(),
        ("tame", _) => {
            let horse = mob?.horse.as_ref().is_some_and(|horse| horse.tame);
            (horse || mob?.owner.is_some()).pack()
        }
        _ => None,
    }
}

fn set(game: &mut Game, args: &Args) -> Value {
    let (id, key) = (args.number(0), args.text(1));
    let number = args.number(2);
    match key {
        "health" => return game.set_health(id, args.decimal(2) as f32),
        "max_health" => return game.set_max_health(id, args.get(2).map(|_| args.decimal(2) as f32)),
        "leash" => return leash(game, id, args.id(2)),
        "detonate" => return detonate(game, id),
        _ => {}
    }

    if let Some(player) = game.players.get_mut(&id) {
        player.custom.pushed |= key == "motion";
    }

    let body = game.body_mut(id)?;
    match key {
        "motion" => {
            body.motion = args.get(2)?.as_vec()?;
            body.push_motion = true;
        }
        "fire" => body.fire = number.max(0),
        "fall" => body.fall_distance = args.decimal(2) as f32,
        "age" => body.age = number as i64,
        "name" => body.name = args.get(2).and_then(Tag::as_str).map(str::to_string),
        "name_shown" => body.name_shown = args.flag(2),
        _ => {}
    }

    if let Some(living) = game.living_mut(id) {
        set_living(living, key, args);
    }

    if let Some(entity) = game.entities.get_mut(&id) {
        set_kind(entity, key, args);
    }

    None
}

fn set_living(living: &mut Living, key: &str, args: &Args) {
    let number = args.number(2);
    match key {
        "air" => living.air = number,
        "last_damage" => living.last_damage = args.decimal(2) as f32,
        "resistant" => living.resistant = number,
        "resistant_max" => living.immunity = number,
        _ => {}
    }
}

fn set_kind(entity: &mut Entity, key: &str, args: &Args) {
    let number = args.number(2);
    match (key, &mut entity.kind) {
        ("shooter", _) => entity.owner = args.id(2),
        ("power", _) => entity.blast = Some(args.decimal(2) as f32),
        ("item", EntityKind::Frame { item, .. }) => *item = args.item(2),
        ("item", _) => {
            if let (Some(stack), Some(new)) = (entity.stack_mut(), args.item(2)) {
                *stack = new;
            }
        }
        ("turn", EntityKind::Frame { turn, .. }) => *turn = number as u8 & 7,
        ("punch", EntityKind::Arrow(arrow)) => arrow.punch = number,
        ("persistent", EntityKind::Mob(mob)) => mob.persistent = args.flag(2),
        ("target", EntityKind::Mob(mob)) => mob.target = args.id(2),
        ("owner", EntityKind::Mob(mob)) => {
            mob.owner = parse_uuid(args.text(2));
            if let Some(horse) = &mut mob.horse {
                horse.tame |= mob.owner.is_some();
            }
        }
        ("tame", EntityKind::Mob(mob)) => {
            mob.owner = mob.owner.filter(|_| args.flag(2));
            if let Some(horse) = &mut mob.horse {
                horse.tame = args.flag(2);
            }
        }
        _ => {}
    }
}

fn leash(game: &mut Game, id: i32, holder: Option<i32>) -> Value {
    if game.entities.get(&id)?.mob()?.leash.is_some() {
        game.unleash(id, false);
    }

    if let Some(holder) = holder {
        game.tie(id, holder);
    }

    None
}

fn detonate(game: &mut Game, id: i32) -> Value {
    let entity = game.entities.get_mut(&id)?;
    if let EntityKind::Rocket { life, .. } = &mut entity.kind {
        *life = 0;
    }

    None
}

fn merge(game: &mut Game, args: &Args) -> Value {
    let id = args.number(0);
    let extra = args.get(1)?.as_compound()?;
    if !game.entities.contains_key(&id) {
        return None;
    }

    game.merge_entity(id, extra).pack()
}

fn teleport(game: &mut Game, args: &Args) -> Value {
    let id = args.number(0);
    if game.body(id).is_none_or(|body| body.removed || body.rider.is_some()) {
        return false.pack();
    }

    game.travel(id, args.place(1), args.text(2)).pack()
}

fn remove(game: &mut Game, args: &Args) -> Value {
    let entity = game.entities.get_mut(&args.number(0))?;
    entity.body.removed = true;

    None
}

fn mount(game: &mut Game, args: &Args) -> Value {
    let (rider, vehicle) = (args.number(0), args.number(1));
    game.mount(rider, vehicle);

    game.body(rider).is_some_and(|body| body.vehicle == Some(vehicle)).pack()
}

fn dismount(game: &mut Game, args: &Args) -> Value {
    game.dismount(args.number(0));

    None
}

fn status(game: &mut Game, args: &Args) -> Value {
    let id = args.number(0);
    game.send_viewers(id, true, wire().status(id, args.number(1) as i8));

    None
}

fn hurt(game: &mut Game, args: &Args) -> Value {
    let (id, attacker) = (args.number(0), args.id(2));
    let from = attacker.and_then(|attacker| game.body(attacker)).map(|body| body.pos);
    game.body(id)?;
    let damage = Damage {
        cause: [Cause::Generic, Cause::Attack][attacker.is_some() as usize],
        amount: args.decimal(1) as f32,
        attacker,
        by: None,
        from,
    };
    game.hurt(id, damage).pack()
}

fn projectile(name: &str) -> Option<EntityKind> {
    let kind = match name {
        "Arrow" => {
            return Some(EntityKind::Arrow(Arrow {
                damage: 2.0,
                punch: 0,
                critical: false,
                can_pick_up: false,
                stuck_in: None,
                stuck_ticks: 0,
            }));
        }
        "Snowball" => Thrown::Snowball,
        "EGG" => Thrown::Egg,
        "ThrownEnderpearl" => Thrown::Pearl,
        "SPLASH_POTION" | "ThrownPotion" => Thrown::Potion,
        "ThrownExpBottle" => Thrown::ExperienceBottle,
        "SmallFireball" => Thrown::SmallFireball,
        "Fireball" | "LargeFireball" => Thrown::Fireball,
        "WitherSkull" => Thrown::WitherSkull,
        _ => return None,
    };

    Some(EntityKind::Thrown {
        kind,
        stack: kind.stack(),
    })
}

pub fn spawn_projectile(game: &mut Game, place: super::wire::Place, name: &str, motion: Vec3) -> Option<i32> {
    let kind = projectile(name)?;

    Some(game.shoot(place.dimension, place.pos, motion, kind, None))
}

fn launch(game: &mut Game, args: &Args) -> Value {
    let id = args.number(0);
    let Some(kind) = projectile(args.text(1)) else {
        return (-1).pack();
    };

    let body = game.body(id)?;
    let dimension = body.dimension;
    let eyes = game.players.get(&id).map_or_else(|| body.eyes(), |player| player.eyes());

    game.shoot(dimension, eyes.raised(-0.1), args.get(2)?.as_vec()?, kind, Some(id)).pack()
}

fn add_effect(game: &mut Game, args: &Args) -> Value {
    let effect: Effect = read_effect(args.get(1)?.as_compound()?);
    game.add_effect(args.number(0), effect);

    None
}

fn sees(game: &mut Game, args: &Args) -> Value {
    let (first, second) = (game.body(args.number(0))?, game.body(args.number(1))?);
    let sees = first.dimension == second.dimension && game.world(first.dimension).can_see(first.eyes(), second.eyes());

    sees.pack()
}

fn worn(game: &Game, id: i32, slot: usize) -> Slot {
    if let Some(player) = game.players.get(&id) {
        return player.equipment()[slot].clone();
    }

    game.entities.get(&id)?.gear()?[slot].clone()
}

fn wear(game: &mut Game, args: &Args) -> Value {
    let (id, slot) = (args.number(0), args.number(1) as usize);
    let stack: Option<ItemStack> = args.get(2).and_then(read_item);
    if let Some(player) = game.players.get_mut(&id) {
        let index = [player.inventory.held, 39, 38, 37, 36][slot];
        player.inventory.slots[index] = stack;
        player.show_pockets();
        return None;
    }

    game.entities.get_mut(&id)?.gear_mut()?[slot] = stack;

    None
}
