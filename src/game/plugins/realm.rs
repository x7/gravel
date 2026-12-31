use super::Calls;
use super::being::spawn_projectile;
use super::wire::{Args, Pack, Place, Spot, Value, ids_tag, items_tag};
use crate::data::blocks::{self, BlockState};
use crate::game::Game;
use crate::game::drops::{Tool, drops};
use crate::game::entity::EntityKind;
use crate::game::explosion::Blast;
use crate::game::maps::{Icon, Map};
use crate::game::{mob, pistons, redstone};
use crate::item::ItemStack;
use crate::nbt::{Compound, Tag};
use crate::net::packets::PARTICLES;
use crate::version::wire;
use crate::world::chunk::Chunk;
use crate::world::generator::TreeKind;
use crate::world::level::{Border, double_list};
use crate::world::position::{BlockPos, ChunkPos, Face, SIDES, Vec3};
use crate::world::{Dimension, World};

pub const CALLS: Calls = &[
    ("world.get", |game, args| get(game, args.dimension(0), args.text(1))),
    ("world.set", set),
    ("world.rule", rule),
    ("world.height", |game, args| {
        near(game, args.dimension(0), args.number(1), args.number(2))
            .height(args.number(1), args.number(2))
            .pack()
    }),
    ("world.biome", |game, args| {
        near(game, args.dimension(0), args.number(1), args.number(2))
            .biome(args.number(1), args.number(2))
            .pack()
    }),
    ("world.set_biome", set_biome),
    ("world.near", near_entities),
    ("world.drop", drop_item),
    ("world.spawn", spawn),
    ("world.tree", tree),
    ("world.lightning", lightning),
    ("world.explode", explode),
    ("world.sound", sound),
    ("world.effect", effect),
    ("world.particle", particle),
    ("chunk.data", |game, args| chunk(game, args).map(snapshot).pack()),
    ("chunk.entities", chunk_entities),
    ("chunk.tagged", tagged),
    ("chunk.loaded", |game, args| game.world(args.dimension(0)).chunk(args.chunk(1)).is_some().pack()),
    ("chunk.used", used),
    ("chunk.load", load),
    ("chunk.unload", unload),
    ("chunk.regenerate", regenerate),
    ("chunk.refresh", refresh),
    ("block.get", |game, args| {
        let pos = args.block(1);
        near(game, args.dimension(0), pos.x, pos.z).block(pos).pack()
    }),
    ("block.set", set_block),
    ("block.state", state),
    ("block.merge", |game, args| {
        let Spot(dimension, pos) = args.spot(0);
        game.merge_block(dimension, pos, args.get(1)?.as_compound()?).pack()
    }),
    ("block.light", light),
    ("block.power", power),
    ("block.piston", piston),
    ("block.break", break_block),
    ("block.drops", |game, args| {
        let Spot(dimension, pos) = args.spot(0);
        let state = game.world(dimension).block(pos);
        items_tag(&loot(game, state, args)).pack()
    }),
    ("block.dispense", dispense),
    ("block.record", record),
    ("block.eject", |game, args| {
        let Spot(dimension, pos) = args.spot(0);
        game.eject_record(dimension, pos).pack()
    }),
    ("block.note", note),
    ("border.get", |game, args| border_part(&game.level.border, args.text(0))),
    ("border.set", set_border),
    ("border.center", |game, args| {
        (game.level.border.x, game.level.border.z) = (args.decimal(0), args.decimal(1));
        send_border(game)
    }),
    ("border.grow", grow_border),
    ("portal.find", |game, args| {
        let (place, goal) = portal_goal(game, args);
        game.find_portal(place.dimension, goal).map(|pos| Place { pos, ..place }).pack()
    }),
    ("portal.create", |game, args| {
        let (place, goal) = portal_goal(game, args);
        game.build_portal(place.dimension, goal);
        true.pack()
    }),
    ("map.create", |game, args| {
        let map = Map::around(args.dimension(0), Vec3::ZERO, 0);
        game.add_map(map).pack()
    }),
    ("map.get", map_part),
    ("map.set", set_map),
    ("map.holders", |game, _| ids_tag(game.map_holders().into_iter().flat_map(|(id, map)| [id, map as i32])).pack()),
    ("map.show", show_map),
];

fn near(game: &mut Game, dimension: Dimension, x: i32, z: i32) -> &World {
    let chunk = ChunkPos::new(x >> 4, z >> 4);
    if game.world(dimension).chunk(chunk).is_none() {
        game.load_now(dimension, chunk, 0);
    }

    game.world(dimension)
}

fn chunk<'g>(game: &'g mut Game, args: &Args) -> Option<&'g Chunk> {
    let pos = args.chunk(1);

    near(game, args.dimension(0), pos.x << 4, pos.z << 4).chunk(pos)
}

fn world_name(game: &Game, dimension: Dimension) -> String {
    let ending = match dimension {
        Dimension::Overworld => "",
        Dimension::Nether => "_nether",
        Dimension::End => "_the_end",
    };

    format!("{}{ending}", game.config.world.folder)
}

fn get(game: &Game, dimension: Dimension, key: &str) -> Value {
    let (level, world) = (&game.level, game.world(dimension));
    match key {
        "name" => world_name(game, dimension).pack(),
        "uuid" => {
            let seed = level.seed as u64 as u128;
            crate::net::format_uuid(seed << 64 | 0x8000_0000_0000_0000 | dimension as u128 | 0x4000 << 64).pack()
        }
        "spawn" => {
            let pos = level.spawn.unwrap_or_default().corner();
            double_list(&[dimension.id() as f64, pos.x, pos.y, pos.z, 0.0, 0.0]).pack()
        }
        "chunks" => world.chunk_positions().iter().flat_map(|pos| [pos.x, pos.z]).collect::<Vec<i32>>().pack(),
        "entities" => ids_tag(bodies(game, dimension, |_| true)).pack(),
        "time" => level.day_time.pack(),
        "age" => level.age.pack(),
        "rain" => level.raining.pack(),
        "thunder" => level.thundering.pack(),
        "weather_left" => (level.weather_left as i32).pack(),
        "seed" => level.seed.pack(),
        "pvp" => game.config.pvp.pack(),
        "folder" => game.folder.join(dimension.folder()).to_string_lossy().as_ref().pack(),
        "type" => game.level_type().pack(),
        "rules" => level.rules.iter().fold(Compound::new(), |ret, (name, value)| ret.with(name, value.as_str())).pack(),
        "animals" => game.config.world.animals.pack(),
        "monsters" => game.config.world.monsters.pack(),
        "saves" => game.saves.pack(),
        "difficulty" => game.difficulty.pack(),
        _ => None,
    }
}

fn set(game: &mut Game, args: &Args) -> Value {
    let (key, number) = (args.text(1), args.get(2).and_then(Tag::as_i64).unwrap_or(0));
    let flag = args.flag(2);
    let (raining, thundering, left) = (game.level.raining, game.level.thundering, game.level.weather_left);
    match key {
        "time" => {
            game.level.day_time = number;
            game.send_time();
        }
        "rain" if flag != raining => {
            let left = 12000 + game.random.below(12000) as i64;
            game.set_weather(flag, thundering && flag, left);
        }
        "thunder" if flag != thundering => game.set_weather(raining, flag, left),
        "weather_left" => game.level.weather_left = number,
        "pvp" => game.config.pvp = flag,
        "animals" => game.config.world.animals = flag,
        "monsters" => game.config.world.monsters = flag,
        "saves" => game.saves = flag,
        "save" => game.save_all(),
        "difficulty" => game.change_difficulty(number as u8),
        "spawn" => {
            let [x, y, z] = *args.get(2)?.as_ints() else {
                return None;
            };
            game.move_spawn(BlockPos::new(x, y, z));
        }
        _ => {}
    }

    None
}

fn rule(game: &mut Game, args: &Args) -> Value {
    if let Some(known) = game.level.rules.get_mut(args.text(0)) {
        *known = args.text(1).to_string();
    }

    None
}

fn set_biome(game: &mut Game, args: &Args) -> Value {
    let (x, z) = (args.number(1), args.number(2));
    near(game, args.dimension(0), x, z);
    let chunk = game.world_mut(args.dimension(0)).chunk_mut(ChunkPos::new(x >> 4, z >> 4))?;
    chunk.biomes[(z as usize & 15) << 4 | x as usize & 15] = args.number(3) as u8;
    chunk.dirty = true;

    None
}

fn bodies(game: &Game, dimension: Dimension, wanted: impl Fn(Vec3) -> bool) -> Vec<i32> {
    let people = game.players.values().map(|player| &player.body);
    let everyone = people.chain(game.entities.values().map(|entity| &entity.body));
    let here = everyone.filter(|body| body.dimension == dimension && !body.removed && wanted(body.pos));

    here.map(|body| body.id).collect()
}

fn near_entities(game: &mut Game, args: &Args) -> Value {
    let middle = Vec3::new(args.decimal(1), args.decimal(2), args.decimal(3));
    let reach = [args.decimal(4), args.decimal(5), args.decimal(6)];
    let dimension = args.dimension(0);
    let touches = |id: &i32| {
        let body = game.body(*id).unwrap();
        let gap = body.pos - middle;
        let half = body.width / 2.0;
        gap.x.abs() <= reach[0] + half
            && gap.z.abs() <= reach[2] + half
            && gap.y <= reach[1]
            && gap.y + body.height >= -reach[1]
    };

    ids_tag(bodies(game, dimension, |_| true).into_iter().filter(touches)).pack()
}

fn drop_item(game: &mut Game, args: &Args) -> Value {
    let place = args.place(0);
    let Some(stack) = args.item(1) else {
        return (-1).pack();
    };

    let motion = Vec3::new(game.random.double() * 0.2 - 0.1, 0.2, game.random.double() * 0.2 - 0.1);

    game.drop_item(place.dimension, place.pos, motion, stack).pack()
}

fn hook(game: &Game, place: Place) -> Option<Compound> {
    let world = game.world(place.dimension);
    let pos = BlockPos::containing(place.pos);
    let side = SIDES.into_iter().find(|side| world.block(pos.side(side.opposite())).is_cube())?;

    Some(
        Compound::new()
            .with("TileX", pos.x)
            .with("TileY", pos.y)
            .with("TileZ", pos.z)
            .with("Facing", side.horizontal_index() as i8),
    )
}

fn make(game: &mut Game, place: Place, name: &str, extra: Option<i32>) -> Option<i32> {
    let (dimension, pos) = (place.dimension, place.pos);
    if let Some(id) = spawn_projectile(game, place, name, Vec3::ZERO) {
        return Some(id);
    }

    if let Some(kind) = mob::by_name(name) {
        return Some(game.spawn_mob(dimension, pos, kind));
    }

    if let (Some(state), "FallingSand") = (extra, name) {
        let state = BlockState(state as u16);
        return Some(game.spawn(dimension, pos, Vec3::ZERO, EntityKind::Falling { state }));
    }

    let base = match name {
        "ItemFrame" | "Painting" => hook(game, place)?,
        "LeashKnot" => return Some(game.knot_at(dimension, BlockPos::containing(pos))),
        "Item" => Compound::new().with("Item", ItemStack::new(blocks::STONE as i16, 1, 0).to_nbt()),
        _ => Compound::new(),
    };

    game.revive_entity(dimension, &base.with("id", name).with("Pos", double_list(&[pos.x, pos.y, pos.z])))
}

fn spawn(game: &mut Game, args: &Args) -> Value {
    let place = args.place(0);
    let made = make(game, place, args.text(1), args.id(2));
    let body = made.and_then(|id| game.body_mut(id));
    if let Some(body) = body {
        (body.yaw, body.pitch) = (place.yaw, place.pitch);
        body.push_motion = true;
    }

    made.unwrap_or(-1).pack()
}

fn tree(game: &mut Game, args: &Args) -> Value {
    let Spot(dimension, root) = args.spot(0);
    let Some(kind) = TreeKind::from_name(args.text(1)) else {
        return false.pack();
    };

    game.load_now(dimension, root.chunk(), 1);
    game.sprout(dimension, root, kind, &[], None).pack()
}

fn lightning(game: &mut Game, args: &Args) -> Value {
    let (place, harmless) = (args.place(0), args.flag(1));
    let pos = BlockPos::containing(place.pos);
    match harmless {
        true => game.show_lightning(place.dimension, pos),
        false => game.lightning(place.dimension, pos),
    }

    None
}

fn explode(game: &mut Game, args: &Args) -> Value {
    let place = args.place(0);

    game.explode(Blast {
        dimension: place.dimension,
        spot: place.pos,
        power: args.decimal(1) as f32,
        fire: args.flag(2),
        breaks: args.flag(3),
        source: None,
        by: None,
    })
    .pack()
}

fn sound(game: &mut Game, args: &Args) -> Value {
    let place = args.place(0);
    game.sound(place.dimension, place.pos, args.text(1), args.decimal(2) as f32, args.decimal(3) as f32);

    None
}

fn show(game: &Game, target: i32, place: Place, radius: i32, packet: bytes::Bytes) {
    match game.players.get(&target) {
        Some(player) => player.send(packet),
        None => game.send_near(place.dimension, place.pos, radius as f64, None, packet),
    }
}

fn effect(game: &mut Game, args: &Args) -> Value {
    let place = args.place(1);
    let packet = wire().world_event(args.number(2), BlockPos::containing(place.pos), args.number(3));
    show(game, args.number(0), place, args.number(4), packet);

    None
}

fn particle(game: &mut Game, args: &Args) -> Value {
    let place = args.place(1);
    let kind = PARTICLES.iter().position(|known| *known == args.text(2))?;
    let spread = Vec3::new(args.decimal(3), args.decimal(4), args.decimal(5));
    let extra = args.get(8).map_or(&[][..], Tag::as_ints);
    let packet = wire().particles(kind as i32, place.pos, spread, args.decimal(6) as f32, args.number(7).max(0), extra);
    show(game, args.number(0), place, args.number(9), packet);

    None
}

fn snapshot(chunk: &Chunk) -> Compound {
    const BLOCKS: usize = 1 << 16;
    let cells = || (0..BLOCKS).map(|index| (index & 15, (index >> 8) as i32, index >> 4 & 15));
    let states: Vec<BlockState> = cells().map(|(x, y, z)| chunk.block(x, y, z)).collect();
    let light = cells().map(|(x, y, z)| chunk.sky_light(x, y, z) << 4 | chunk.block_light(x, y, z));
    let heights = (0..256).map(|column| chunk.height(column & 15, column >> 4).min(255) as u8);

    Compound::new()
        .with("ids", states.iter().map(|state| state.id() as u8).collect::<Vec<u8>>())
        .with("data", states.iter().map(|state| state.meta()).collect::<Vec<u8>>())
        .with("light", light.collect::<Vec<u8>>())
        .with("biomes", chunk.biomes.to_vec())
        .with("heights", heights.collect::<Vec<u8>>())
}

fn chunk_entities(game: &mut Game, args: &Args) -> Value {
    let wanted = args.chunk(1);

    ids_tag(bodies(game, args.dimension(0), |pos| ChunkPos::containing(pos) == wanted)).pack()
}

fn tagged(game: &mut Game, args: &Args) -> Value {
    let chunk = chunk(game, args)?;

    ids_tag(chunk.block_entities.keys().flat_map(|pos| [pos.x, pos.y, pos.z])).pack()
}

fn is_used(game: &Game, dimension: Dimension, pos: ChunkPos) -> bool {
    game.players
        .values()
        .any(|player| player.body.dimension == dimension && player.chunks.contains(&pos))
}

fn used(game: &mut Game, args: &Args) -> Value {
    is_used(game, args.dimension(0), args.chunk(1)).pack()
}

fn load(game: &mut Game, args: &Args) -> Value {
    let (dimension, pos) = (args.dimension(0), args.chunk(1));
    if game.world(dimension).chunk(pos).is_none() {
        game.load_now(dimension, pos, 0);
    }

    true.pack()
}

fn unload(game: &mut Game, args: &Args) -> Value {
    let (dimension, pos) = (args.dimension(0), args.chunk(1));
    if is_used(game, dimension, pos) || game.world(dimension).chunk(pos).is_none() {
        return false.pack();
    }

    game.unload_chunk(dimension as usize, pos);

    true.pack()
}

fn regenerate(game: &mut Game, args: &Args) -> Value {
    let (dimension, pos) = (args.dimension(0), args.chunk(1));
    let world = game.world_mut(dimension);
    let Some(old) = world.chunk(pos) else {
        return false.pack();
    };

    let mut fresh = world.loader.generate(pos);
    fresh.inhabited = old.inhabited;
    fresh.dirty = true;
    world.remove(pos);
    world.insert(fresh);

    refresh(game, args)
}

fn refresh(game: &mut Game, args: &Args) -> Value {
    let (dimension, pos) = (args.dimension(0), args.chunk(1));
    if game.world(dimension).chunk(pos).is_none() {
        return false.pack();
    }

    game.show_chunk(dimension, pos);

    true.pack()
}

fn set_block(game: &mut Game, args: &Args) -> Value {
    let (dimension, pos) = (args.dimension(0), args.block(1));
    let (state, physics) = (BlockState(args.number(4) as u16), args.flag(5));
    near(game, dimension, pos.x, pos.z);
    let old = game.world(dimension).block(pos);
    if old.id() != state.id() {
        game.world_mut(dimension).remove_block_entity(pos);
    }

    let changed = match physics {
        true => game.change_block(dimension, pos, state),
        false => game.set_quietly(dimension, pos, state),
    };
    game.add_plain_entity(dimension, pos, state);

    changed.pack()
}

fn state(game: &mut Game, args: &Args) -> Value {
    let Spot(dimension, pos) = args.spot(0);
    let state = near(game, dimension, pos.x, pos.z).block(pos);
    let mut ret = game.saved_block(dimension, pos).unwrap_or_default();
    ret.remove("Items");

    ret.with("state", state.0 as i32).pack()
}

fn light(game: &mut Game, args: &Args) -> Value {
    let Spot(dimension, pos) = args.spot(0);
    let darkness = game.sky_darkness();
    let world = near(game, dimension, pos.x, pos.z);
    match args.text(1) {
        "sky" => world.sky_light_at(pos).pack(),
        "block" => world.light_at(pos, 15).pack(),
        _ => world.light_at(pos, darkness).pack(),
    }
}

fn power(game: &mut Game, args: &Args) -> Value {
    let Spot(dimension, pos) = args.spot(0);
    let world = near(game, dimension, pos.x, pos.z);
    let direct = args.flag(2);

    world.power_from(pos, Face::from_index(args.number(1)), direct).pack()
}

fn piston(game: &mut Game, args: &Args) -> Value {
    const MOVES: i32 = 0;
    const BREAKS: i32 = 1;
    const STAYS: i32 = 2;

    let Spot(dimension, pos) = args.spot(0);
    let state = game.world(dimension).block(pos);
    let reaction = match (pistons::can_be_pushed(state), pistons::breaks_when_pushed(state)) {
        (_, true) => BREAKS,
        (true, _) => MOVES,
        _ => STAYS,
    };

    reaction.pack()
}

fn loot(game: &mut Game, state: BlockState, args: &Args) -> Vec<ItemStack> {
    let stack = args.item(1);
    let tool = Tool { stack: stack.as_ref() };

    match args.get(1).is_none() || tool.can_harvest(state) {
        true => drops(state, &tool, &mut game.random),
        false => Vec::new(),
    }
}

fn break_block(game: &mut Game, args: &Args) -> Value {
    let Spot(dimension, pos) = args.spot(0);
    let state = game.world(dimension).block(pos);
    if state.is_air() {
        return false.pack();
    }

    if args.get(1).is_none() {
        game.break_block(dimension, pos);
        return true.pack();
    }

    let stacks = loot(game, state, args);
    if let Some(entity) = game.world_mut(dimension).remove_block_entity(pos) {
        game.spill(dimension, pos, entity);
    }

    game.change_block(dimension, pos, BlockState::AIR);
    stacks.into_iter().for_each(|stack| game.scatter_item(dimension, pos, stack));

    true.pack()
}

fn dispense(game: &mut Game, args: &Args) -> Value {
    let Spot(dimension, pos) = args.spot(0);
    let state = game.world(dimension).block(pos);
    let works = matches!(state.id(), blocks::DISPENSER | blocks::DROPPER);
    if works {
        game.dispense(dimension, pos, state);
    }

    works.pack()
}

fn record(game: &mut Game, args: &Args) -> Value {
    let Spot(dimension, pos) = args.spot(0);
    game.eject_record(dimension, pos);
    if let Some(disc) = args.item(1) {
        game.insert_record(dimension, pos, disc);
    }

    None
}

fn note(game: &mut Game, args: &Args) -> Value {
    let Spot(dimension, pos) = args.spot(0);
    let world = game.world(dimension);
    if world.block(pos).id() != blocks::NOTEBLOCK {
        return false.pack();
    }

    let instrument = u8::try_from(args.number(1)).unwrap_or_else(|_| redstone::instrument(world.block(pos.down())));
    game.sound_note(dimension, pos, instrument, args.number(2) as u8);

    true.pack()
}

fn border_part(border: &Border, key: &str) -> Value {
    match key {
        "center" => double_list(&[border.x, border.z]).pack(),
        "size" => border.size.pack(),
        "buffer" => border.buffer.pack(),
        "damage" => border.damage.pack(),
        "warning_time" => (border.warning_time as f64).pack(),
        "warning_distance" => (border.warning_blocks as f64).pack(),
        _ => None,
    }
}

fn send_border(game: &Game) -> Value {
    game.send_all(wire().border(&game.level.border));

    None
}

fn set_border(game: &mut Game, args: &Args) -> Value {
    let (border, value) = (&mut game.level.border, args.decimal(1));
    match args.text(0) {
        "buffer" => border.buffer = value,
        "damage" => border.damage = value,
        "warning_time" => border.warning_time = value as i32,
        "warning_distance" => border.warning_blocks = value as i32,
        _ => {}
    }

    send_border(game)
}

fn grow_border(game: &mut Game, args: &Args) -> Value {
    let seconds = args.get(1).and_then(Tag::as_i64).unwrap_or(0);
    game.level.border.resize(args.decimal(0), seconds);

    send_border(game)
}

fn portal_goal(game: &mut Game, args: &Args) -> (Place, BlockPos) {
    let place = args.place(0);
    let goal = BlockPos::containing(place.pos);
    game.load_now(place.dimension, goal.chunk(), 3);

    (place, goal)
}

fn known_map<'g>(game: &'g mut Game, args: &Args) -> Option<&'g mut Map> {
    game.saved_map(args.number(0) as i16)
}

fn map_part(game: &mut Game, args: &Args) -> Value {
    let map = known_map(game, args)?;
    match args.text(1) {
        "scale" => map.scale.pack(),
        "x" => map.x.pack(),
        "z" => map.z.pack(),
        "dimension" => map.dimension.id().pack(),
        _ => None,
    }
}

fn set_map(game: &mut Game, args: &Args) -> Value {
    let map = known_map(game, args)?;
    match args.text(1) {
        "scale" => map.scale = args.number(2).clamp(0, 4),
        "x" => map.x = args.number(2),
        "z" => map.z = args.number(2),
        "dimension" => map.dimension = args.dimension(2),
        _ => {}
    }

    map.dirty = true;

    None
}

fn show_map(game: &mut Game, args: &Args) -> Value {
    let (id, number) = (args.number(0), args.number(1) as i16);
    let pixels = args.get(2)?.as_bytes().to_vec();
    let icons = args.get(3).map_or(&[][..], Tag::as_ints).as_chunks().0.iter().map(|[x, y, turn, kind]| Icon {
        kind: *kind as u8,
        turn: *turn as u8 & 15,
        x: *x as i8,
        z: *y as i8,
    });
    let scale = game.saved_map(number)?.scale as u8;
    let player = game.players.get_mut(&id)?;
    let packets = wire().map(number, scale, &icons.collect::<Vec<_>>(), Some((0, 128, pixels)));
    packets.into_iter().for_each(|packet| player.send(packet));
    player.custom.drawn_maps.insert(number);

    None
}
