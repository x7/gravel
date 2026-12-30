use super::tally::BLOCKS;
use super::{Call, Outcome, loaded, wrong_usage};
use crate::data::blocks::{self, BlockState};
use crate::game::Game;
use crate::game::block_entity::BlockEntity;
use crate::game::scores::MAIN;
use crate::nbt::Compound;
use crate::snbt;
use crate::world::Dimension;
use crate::world::position::{BlockPos, Vec3};

const LIMIT: i64 = 32768;

pub struct Area {
    pub low: BlockPos,
    pub size: [i32; 3],
}

impl Area {
    fn between(first: BlockPos, second: BlockPos) -> Result<Self, String> {
        let low = BlockPos::new(first.x.min(second.x), first.y.min(second.y), first.z.min(second.z));
        let size = [first.x - second.x, first.y - second.y, first.z - second.z].map(|gap| gap.abs() + 1);
        let total: i64 = size.iter().map(|side| *side as i64).product();

        match total > LIMIT {
            true => Err(format!("That is {total} blocks, the limit is {LIMIT}")),
            false => Ok(Area { low, size }),
        }
    }

    fn spots(&self) -> impl Iterator<Item = (i32, i32, i32)> + use<> {
        let [width, height, depth] = self.size;

        (0..height).flat_map(move |y| (0..depth).flat_map(move |z| (0..width).map(move |x| (x, y, z))))
    }

    fn is_edge(&self, (x, y, z): (i32, i32, i32)) -> bool {
        let [width, height, depth] = self.size;

        x == 0 || y == 0 || z == 0 || x == width - 1 || y == height - 1 || z == depth - 1
    }

    fn overlaps(&self, other: BlockPos) -> bool {
        let gap = [other.x - self.low.x, other.y - self.low.y, other.z - self.low.z];

        gap.iter().zip(self.size).all(|(gap, side)| gap.abs() < side)
    }
}

impl Call<'_> {
    fn corner(&self, game: &Game, index: usize) -> Result<BlockPos, String> {
        let pos = BlockPos::containing(self.position(game, index)?);
        loaded(game, self.dimension(), pos)?;

        Ok(pos)
    }

    fn area(&self, game: &Game, index: usize) -> Result<Area, String> {
        Area::between(self.corner(game, index)?, self.corner(game, index + 3)?)
    }

    pub fn tag(&self, index: usize) -> Result<Option<Compound>, String> {
        let text = self.rest(index);

        match text.is_empty() {
            true => Ok(None),
            false => snbt::parse(text).map(Some),
        }
    }
}

impl Game {
    pub fn saved_block(&self, dimension: Dimension, pos: BlockPos) -> Option<Compound> {
        self.world(dimension).block_entity(pos).map(|entity| entity.to_nbt(pos))
    }

    pub fn merge_block(&mut self, dimension: Dimension, pos: BlockPos, extra: &Compound) -> bool {
        let Some(mut whole) = self.saved_block(dimension, pos) else {
            return false;
        };

        snbt::merge(&mut whole, extra);
        whole = whole.with("x", pos.x).with("y", pos.y).with("z", pos.z);
        let Some((_, entity)) = BlockEntity::from_nbt(&whole) else {
            return false;
        };

        self.world_mut(dimension).set_block_entity(pos, entity);
        self.show_device(dimension, pos);

        true
    }

    fn put_tagged(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState, tag: Option<&Compound>) -> bool {
        let mut changed = self.change_block(dimension, pos, state);
        self.add_plain_entity(dimension, pos, state);
        if let Some(tag) = tag {
            changed |= self.merge_block(dimension, pos, tag);
        }

        changed
    }

    fn empty_block(&mut self, dimension: Dimension, pos: BlockPos) {
        let slots = self.world_mut(dimension).block_entity_mut(pos).and_then(BlockEntity::slots_mut);
        slots.into_iter().flatten().for_each(|slot| *slot = None);
    }

    fn block_matches(&self, dimension: Dimension, pos: BlockPos, tag: Option<&Compound>) -> bool {
        let Some(tag) = tag else {
            return true;
        };

        self.saved_block(dimension, pos).is_some_and(|whole| snbt::contains(&whole, tag))
    }
}

pub fn setblock(game: &mut Game, call: &Call) -> Outcome {
    let pos = call.corner(game, 0)?;
    let (state, dimension) = (call.block(3)?, call.dimension());
    let tag = call.tag(6)?;
    let old = game.world(dimension).block(pos);
    match call.args.get(5).copied().unwrap_or("replace") {
        "keep" if !old.is_air() => return Err("The block could not be placed".into()),
        "destroy" => game.break_block(dimension, pos),
        "keep" | "replace" => game.empty_block(dimension, pos),
        _ => return Err(wrong_usage()),
    }

    let placed = game.put_tagged(dimension, pos, state, tag.as_ref());
    game.record(BLOCKS, placed as i32);

    placed.then(|| "Placed the block".into()).ok_or_else(|| "The block could not be placed".to_string())
}

pub fn fill(game: &mut Game, call: &Call) -> Outcome {
    let area = call.area(game, 0)?;
    let (state, dimension) = (call.block(6)?, call.dimension());
    let mode = call.args.get(8).copied().unwrap_or("replace");
    let only = match (mode, call.args.get(9)) {
        ("replace", Some(name)) if !name.starts_with('{') => Some((call.block(9)?.id(), call.data(10)?)),
        _ => None,
    };
    let tag = match only {
        None => call.tag(9)?,
        Some(_) => None,
    };
    if !matches!(mode, "replace" | "keep" | "destroy" | "hollow" | "outline") {
        return Err(wrong_usage());
    }

    let mut changed = 0;
    for spot in area.spots() {
        let pos = area.low.offset(spot.0, spot.1, spot.2);
        let old = game.world(dimension).block(pos);
        let edge = area.is_edge(spot);
        let wrong = only.is_some_and(|(id, data)| old.id() != id || data.is_some_and(|data| data != old.meta()));
        let skipped = wrong || mode == "keep" && !old.is_air() || mode == "outline" && !edge;
        if skipped {
            continue;
        }

        if mode == "destroy" {
            game.break_block(dimension, pos);
        }

        let hollow = mode == "hollow" && !edge;
        game.empty_block(dimension, pos);
        let wanted = [state, BlockState::AIR][hollow as usize];
        changed += game.put_tagged(dimension, pos, wanted, tag.as_ref().filter(|_| !hollow)) as i32;
    }

    game.affected = changed;
    game.record(BLOCKS, changed);
    if changed == 0 {
        return Err("No blocks were changed".into());
    }

    Ok(format!("Filled {changed} blocks"))
}

pub fn clone(game: &mut Game, call: &Call) -> Outcome {
    let area = call.area(game, 0)?;
    let (goal, dimension) = (call.corner(game, 6)?, call.dimension());
    let mask = call.args.get(9).copied().unwrap_or("replace");
    let mode = call.args.get(10).copied().unwrap_or("normal");
    let only = match mask {
        "filtered" => Some((call.block(11)?.id(), call.data(12)?)),
        "replace" | "masked" => None,
        _ => return Err(wrong_usage()),
    };
    if !matches!(mode, "normal" | "force" | "move") {
        return Err(wrong_usage());
    }

    if mode == "normal" && area.overlaps(goal) {
        return Err("The source and the target overlap, add force to do it anyway".into());
    }

    let mut copied = Vec::new();
    for (x, y, z) in area.spots() {
        let from = area.low.offset(x, y, z);
        let state = game.world(dimension).block(from);
        let wrong = only.is_some_and(|(id, data)| state.id() != id || data.is_some_and(|data| data != state.meta()));
        if !wrong && !(mask == "masked" && state.is_air()) {
            copied.push((from, goal.offset(x, y, z), state, game.saved_block(dimension, from)));
        }
    }

    if mode == "move" {
        for (from, ..) in &copied {
            game.empty_block(dimension, *from);
            game.change_block(dimension, *from, BlockState::AIR);
        }
    }

    let mut changed = 0;
    for (_, to, state, saved) in &copied {
        game.empty_block(dimension, *to);
        changed += game.put_tagged(dimension, *to, *state, saved.as_ref()) as i32;
    }

    game.affected = changed;
    game.record(BLOCKS, changed);
    if changed == 0 {
        return Err("No blocks were copied".into());
    }

    Ok(format!("Copied {changed} blocks"))
}

pub fn testforblock(game: &mut Game, call: &Call) -> Outcome {
    let pos = call.corner(game, 0)?;
    let (wanted, data) = (call.block(3)?, call.data(4)?);
    let found = game.world(call.dimension()).block(pos);
    let tag = call.tag(5)?;
    let same = found.id() == wanted.id() && data.is_none_or(|data| data == found.meta());
    let same = same && game.block_matches(call.dimension(), pos, tag.as_ref());

    same.then(|| "Found the block".into()).ok_or_else(|| "The block there does not match".to_string())
}

pub fn testforblocks(game: &mut Game, call: &Call) -> Outcome {
    let area = call.area(game, 0)?;
    let (goal, dimension) = (call.corner(game, 6)?, call.dimension());
    let masked = call.args.get(9) == Some(&"masked");
    let world = game.world(dimension);
    let mut count = 0;
    for (x, y, z) in area.spots() {
        let (from, to) = (area.low.offset(x, y, z), goal.offset(x, y, z));
        let state = world.block(from);
        if masked && state.is_air() {
            continue;
        }

        let (first, second) = (game.saved_block(dimension, from), game.saved_block(dimension, to));
        let plain = |saved: Option<Compound>| saved.map(|saved| saved.with("x", 0).with("y", 0).with("z", 0));
        if state != world.block(to) || plain(first) != plain(second) {
            return Err("The two areas are different".into());
        }

        count += 1;
    }

    game.affected = count;
    game.record(BLOCKS, count);

    Ok(format!("All {count} blocks match"))
}

pub fn blockdata(game: &mut Game, call: &Call) -> Outcome {
    let pos = call.corner(game, 0)?;
    let tag = call.tag(3)?.ok_or_else(wrong_usage)?;
    let dimension = call.dimension();
    let before = game.saved_block(dimension, pos).ok_or("That block has no data")?;
    game.merge_block(dimension, pos, &tag);
    if game.saved_block(dimension, pos) == Some(before) {
        return Err("The data tag did not change anything".into());
    }

    Ok("Changed the data of the block".into())
}

pub fn spreadplayers(game: &mut Game, call: &Call) -> Outcome {
    let (x, z) = (call.axis(0, call.source.pos.x, 0.5)?, call.axis(1, call.source.pos.z, 0.5)?);
    let (gap, range) = (call.number(2, 0.0f64)?.max(0.0), call.number(3, 1.0f64)?);
    let together = call.arg(4)? == "true";
    if range < gap + 1.0 {
        return Err("The range has to be larger than the distance".into());
    }

    let mut movers = Vec::new();
    for index in 5..call.args.len().max(6) {
        movers.extend(call.targets(game, index)?);
    }

    let dimension = call.dimension();
    let mut groups: Vec<Vec<i32>> = Vec::new();
    for id in movers {
        let team = game.board(MAIN).team_of(&game.holder_name(id)).map(|(name, _)| name.clone());
        let mates = groups.iter_mut().find(|group| {
            let other = game.board(MAIN).team_of(&game.holder_name(group[0])).map(|(name, _)| name.clone());
            together && team.is_some() && other == team
        });
        match mates {
            Some(group) => group.push(id),
            None => groups.push(vec![id]),
        }
    }

    let mut spots: Vec<Vec3> = Vec::new();
    for _ in &groups {
        let spot = game.free_spot(dimension, Vec3::new(x, 0.0, z), range, gap, &spots);
        spots.push(spot.ok_or("There is not enough room to spread them out")?);
    }

    for (id, spot) in groups.iter().zip(&spots).flat_map(|(group, spot)| group.iter().map(move |id| (id, spot))) {
        game.go_to(*id, dimension, *spot, super::COMMAND);
    }

    Ok(format!("Spread out {} groups", groups.len()))
}

impl Game {
    fn free_spot(&mut self, dimension: Dimension, middle: Vec3, range: f64, gap: f64, used: &[Vec3]) -> Option<Vec3> {
        for _ in 0..200 {
            let mut shift = || (self.random.double() * 2.0 - 1.0) * range;
            let spot = Vec3::new((middle.x + shift()).floor() + 0.5, 0.0, (middle.z + shift()).floor() + 0.5);
            let crowded = used.iter().any(|other| {
                let (x, z) = (other.x - spot.x, other.z - spot.z);
                x * x + z * z < gap * gap
            });
            if crowded {
                continue;
            }

            let column = BlockPos::containing(spot);
            self.load_now(dimension, column.chunk(), 0);
            let world = self.world(dimension);
            let ground = (1..255).rev().find(|y| !world.block(BlockPos::new(column.x, *y, column.z)).is_air());
            let ground = ground.map(|y| (y, world.block(BlockPos::new(column.x, y, column.z))));
            if let Some((y, _)) = ground.filter(|(_, state)| !state.is_liquid() && state.id() != blocks::FIRE) {
                return Some(Vec3::new(spot.x, y as f64 + 1.0, spot.z));
            }
        }

        None
    }
}
