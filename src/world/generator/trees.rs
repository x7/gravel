use std::f64::consts::PI;

use super::caves::{cos, sin};
use crate::data::blocks::{self, BlockState};
use crate::random::JavaRandom;
use crate::version::rules;
use crate::world::position::{BlockPos, Face};

pub const COMPASS: [Face; 4] = [Face::North, Face::East, Face::South, Face::West];
const CORNERS: [(i32, i32); 4] = [(0, 0), (1, 0), (1, 1), (0, 1)];
const DIRT: BlockState = BlockState::new(blocks::DIRT, 0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TreeKind {
    Oak,
    BigOak,
    SizedOak(i32),
    Birch,
    TallBirch,
    Spruce,
    Pine,
    Jungle,
    VinedJungle,
    Shrub,
    GiantJungle,
    Acacia,
    DarkOak,
    Swamp,
    GiantSpruce,
    GiantPine,
    BrownMushroom,
    RedMushroom,
}

const NAMES: [(&str, TreeKind); 17] = [
    ("TREE", TreeKind::Oak),
    ("BIG_TREE", TreeKind::BigOak),
    ("BIRCH", TreeKind::Birch),
    ("TALL_BIRCH", TreeKind::TallBirch),
    ("REDWOOD", TreeKind::Spruce),
    ("TALL_REDWOOD", TreeKind::Pine),
    ("SMALL_JUNGLE", TreeKind::Jungle),
    ("COCOA_TREE", TreeKind::VinedJungle),
    ("JUNGLE", TreeKind::GiantJungle),
    ("JUNGLE_BUSH", TreeKind::Shrub),
    ("ACACIA", TreeKind::Acacia),
    ("DARK_OAK", TreeKind::DarkOak),
    ("SWAMP", TreeKind::Swamp),
    ("MEGA_REDWOOD", TreeKind::GiantSpruce),
    ("MEGA_REDWOOD", TreeKind::GiantPine),
    ("BROWN_MUSHROOM", TreeKind::BrownMushroom),
    ("RED_MUSHROOM", TreeKind::RedMushroom),
];

impl TreeKind {
    pub fn from_name(name: &str) -> Option<TreeKind> {
        NAMES.iter().find(|(known, _)| *known == name).map(|(_, kind)| *kind)
    }

    pub fn name(self) -> &'static str {
        let known = match self {
            TreeKind::SizedOak(_) => TreeKind::BigOak,
            _ => self,
        };

        NAMES.iter().find(|(_, kind)| *kind == known).map_or("TREE", |(name, _)| name)
    }
}

pub trait Ground {
    fn block(&self, pos: BlockPos) -> BlockState;
    fn set(&mut self, pos: BlockPos, state: BlockState);
}

struct Branch {
    tip: BlockPos,
    joint: i32,
}

impl TreeKind {
    fn log(self) -> BlockState {
        match self {
            TreeKind::Spruce | TreeKind::Pine | TreeKind::GiantSpruce | TreeKind::GiantPine => {
                BlockState::new(blocks::LOG, 1)
            }
            TreeKind::Birch | TreeKind::TallBirch => BlockState::new(blocks::LOG, 2),
            TreeKind::Jungle | TreeKind::VinedJungle | TreeKind::Shrub | TreeKind::GiantJungle => {
                BlockState::new(blocks::LOG, 3)
            }
            TreeKind::Acacia => BlockState::new(blocks::LOG2, 0),
            TreeKind::DarkOak => BlockState::new(blocks::LOG2, 1),
            _ => BlockState::new(blocks::LOG, 0),
        }
    }

    fn leaves(self) -> BlockState {
        let log = self.log();
        match log.id() {
            _ if self == TreeKind::Shrub => BlockState::new(blocks::LEAVES, 0),
            blocks::LOG => BlockState::new(blocks::LEAVES, log.meta()),
            _ => BlockState::new(blocks::LEAVES2, log.meta()),
        }
    }

    pub fn from_sapling(meta: u8, random: &mut JavaRandom) -> TreeKind {
        match meta & 7 {
            1 => TreeKind::Spruce,
            2 => TreeKind::Birch,
            3 => TreeKind::Jungle,
            4 => TreeKind::Acacia,
            5 => TreeKind::DarkOak,
            _ if random.below(10) == 0 => TreeKind::BigOak,
            _ => TreeKind::Oak,
        }
    }
}

pub fn grow(ground: &mut impl Ground, pos: BlockPos, kind: TreeKind, random: &mut JavaRandom) -> bool {
    match kind {
        TreeKind::Oak | TreeKind::Jungle | TreeKind::VinedJungle => plain(ground, pos, kind, random),
        TreeKind::Birch | TreeKind::TallBirch => birch(ground, pos, kind, random),
        TreeKind::BigOak => {
            let mut random = JavaRandom::new(random.long());
            let size = big_oak_size(&mut random);
            big_oak(ground, pos, size, &mut random)
        }
        TreeKind::SizedOak(size) => big_oak(ground, pos, size, &mut JavaRandom::new(random.long())),
        TreeKind::Pine => pine(ground, pos, random),
        TreeKind::Spruce => spruce(ground, pos, random),
        TreeKind::Shrub => shrub(ground, pos, random),
        TreeKind::Swamp => swamp(ground, pos, random),
        TreeKind::Acacia => acacia(ground, pos, random),
        TreeKind::DarkOak => dark_oak(ground, pos, random),
        TreeKind::GiantJungle => giant_jungle(ground, pos, random),
        TreeKind::GiantSpruce | TreeKind::GiantPine => giant_spruce(ground, pos, kind, random),
        TreeKind::BrownMushroom | TreeKind::RedMushroom => mushroom(ground, pos, kind, random),
    }
}

fn turn(idx: i32) -> Face {
    rules().ground.compass[idx as usize]
}

fn is_open(state: BlockState) -> bool {
    state.is_air() || state.is_leaves()
}

fn is_brush(state: BlockState) -> bool {
    matches!(state.id(), blocks::VINE | blocks::TALL_GRASS | blocks::DEAD_BUSH | blocks::DOUBLE_PLANT)
}

fn is_growable(state: BlockState) -> bool {
    if rules().ground.climatic {
        return is_open(state);
    }

    let plant = matches!(state.id(), blocks::SAPLING | blocks::VINE) && !rules().ground.classic;

    is_open(state) || plant || matches!(state.id(), blocks::GRASS | blocks::DIRT) || state.is_log()
}

fn lets_trees_in(state: BlockState) -> bool {
    [is_growable, is_open][rules().ground.classic as usize](state)
}

fn is_solid(state: BlockState) -> bool {
    state.is_cube() || state.is_leaves()
}

fn square(radius: i32) -> impl Iterator<Item = (i32, i32)> {
    ring(-radius, radius)
}

fn ring(low: i32, high: i32) -> impl Iterator<Item = (i32, i32)> {
    (low..=high).flat_map(move |dx| (low..=high).map(move |dz| (dx, dz)))
}

fn is_corner(dx: i32, dz: i32, radius: i32) -> bool {
    dx.abs() == radius && dz.abs() == radius
}

fn has_room(
    ground: &impl Ground,
    pos: BlockPos,
    height: i32,
    radius: impl Fn(i32) -> i32,
    passes: impl Fn(BlockState) -> bool,
) -> bool {
    let fits = |up: i32| square(radius(up)).all(|(dx, dz)| passes(ground.block(pos.offset(dx, up, dz))));

    pos.y >= 1 && pos.y + height < 256 && (0..=height + 1).all(fits)
}

fn is_soil(ground: &impl Ground, pos: BlockPos) -> bool {
    matches!(ground.block(pos).id(), blocks::GRASS | blocks::DIRT | blocks::FARMLAND)
}

fn put_if(ground: &mut impl Ground, pos: BlockPos, state: BlockState, passes: impl Fn(BlockState) -> bool) -> bool {
    let fits = passes(ground.block(pos));
    if fits {
        ground.set(pos, state);
    }

    fits
}

fn put_leaf(ground: &mut impl Ground, pos: BlockPos, leaf: BlockState) {
    put_if(ground, pos, leaf, is_open);
}

fn widening(height: i32, top: i32) -> impl Fn(i32) -> i32 {
    move |up| match up {
        0 => 0,
        _ if up > height - 2 => top,
        _ => 1,
    }
}

fn trunk(ground: &mut impl Ground, pos: BlockPos, log: BlockState, height: i32, passes: fn(BlockState) -> bool) {
    (0..height).for_each(|up| {
        put_if(ground, pos.offset(0, up, 0), log, passes);
    });
}

fn plain(ground: &mut impl Ground, pos: BlockPos, kind: TreeKind, random: &mut JavaRandom) -> bool {
    let least = match kind {
        TreeKind::Oak => 4,
        _ => 4 + random.below(7),
    };
    let height = random.below(3) + least;
    if !has_room(ground, pos, height, widening(height, 2), is_growable) || !is_soil(ground, pos.down()) {
        return false;
    }

    let passes = |state: BlockState| is_open(state) || rules().ground.trees_push_through && is_brush(state);
    ground.set(pos.down(), DIRT);
    canopy(ground, pos, height, 1, kind.leaves(), random, passes);
    for up in 0..height {
        let spot = pos.offset(0, up, 0);
        if put_if(ground, spot, kind.log(), passes) && kind == TreeKind::VinedJungle && up > 0 {
            wrap_vines(ground, spot, &VINED_SIDES, random);
        }
    }

    if kind == TreeKind::VinedJungle {
        hang_vines(ground, pos, height, 2, random);
        add_cocoa(ground, pos, height, random);
    }

    true
}

fn canopy(
    ground: &mut impl Ground,
    pos: BlockPos,
    height: i32,
    widest: i32,
    leaf: BlockState,
    random: &mut JavaRandom,
    passes: impl Fn(BlockState) -> bool,
) {
    for up in height - 3..=height {
        let radius = widest - (up - height) / 2;
        for (dx, dz) in square(radius) {
            if !is_corner(dx, dz, radius) || random.below(2) != 0 && up != height {
                put_if(ground, pos.offset(dx, up, dz), leaf, &passes);
            }
        }
    }
}

const VINED_SIDES: [(i32, i32, u8); 4] = [(-1, 0, 8), (1, 0, 2), (0, -1, 1), (0, 1, 4)];

fn wrap_vines(ground: &mut impl Ground, pos: BlockPos, sides: &[(i32, i32, u8)], random: &mut JavaRandom) {
    for (dx, dz, meta) in sides {
        if random.below(3) > 0 {
            put_if(ground, pos.offset(*dx, 0, *dz), BlockState::new(blocks::VINE, *meta), BlockState::is_air);
        }
    }
}

fn hang_vines(ground: &mut impl Ground, pos: BlockPos, height: i32, widest: i32, random: &mut JavaRandom) {
    for up in height - 3..=height {
        for (dx, dz) in square(widest - (up - height) / 2) {
            let spot = pos.offset(dx, up, dz);
            if ground.block(spot).is_leaves() {
                hang_around(ground, spot, random);
            }
        }
    }
}

fn hang_around(ground: &mut impl Ground, leaf: BlockPos, random: &mut JavaRandom) {
    for (dx, dz, meta) in VINED_SIDES {
        let top = leaf.offset(dx, 0, dz);
        if random.below(4) != 0 || !ground.block(top).is_air() {
            continue;
        }

        let vine = BlockState::new(blocks::VINE, meta);
        ground.set(top, vine);
        let free = (1..=4).take_while(|down| ground.block(top.offset(0, -down, 0)).is_air()).count() as i32;
        (1..=free).for_each(|down| ground.set(top.offset(0, -down, 0), vine));
    }
}

fn add_cocoa(ground: &mut impl Ground, pos: BlockPos, height: i32, random: &mut JavaRandom) {
    if !rules().ground.cocoa || random.below(5) != 0 || height <= 5 {
        return;
    }

    for (idx, side) in (0..8).map(|idx| (idx, turn(idx % 4))) {
        let row = idx / 4;
        if random.below(4 - row) == 0 {
            let (dx, _, dz) = side.opposite().offset();
            let age = random.below(3) as u8;
            let facing = side.horizontal_index();
            ground.set(pos.offset(dx, height - 5 + row, dz), BlockState::new(blocks::COCOA, age << 2 | facing));
        }
    }
}

fn birch(ground: &mut impl Ground, pos: BlockPos, kind: TreeKind, random: &mut JavaRandom) -> bool {
    let mut height = random.below(3) + 5;
    if kind == TreeKind::TallBirch {
        height += random.below(7);
    }

    if !has_room(ground, pos, height, widening(height, 2), lets_trees_in) || !is_soil(ground, pos.down()) {
        return false;
    }

    ground.set(pos.down(), DIRT);
    canopy(ground, pos, height, 1, kind.leaves(), random, is_open);
    trunk(ground, pos, kind.log(), height, is_open);

    true
}

fn pine(ground: &mut impl Ground, pos: BlockPos, random: &mut JavaRandom) -> bool {
    let height = random.below(5) + 7;
    let bare = height - random.below(2) - 3;
    let widest = 1 + random.below(height - bare + 1);
    let room = |up: i32| [widest, 0][(up < bare) as usize];
    if !has_room(ground, pos, height, room, lets_trees_in) || !is_soil(ground, pos.down()) {
        return false;
    }

    ground.set(pos.down(), DIRT);
    let mut radius = 0;
    for up in (bare..=height).rev() {
        needles(ground, pos.offset(0, up, 0), radius);
        let shrinks = radius >= 1 && up == bare + 1;
        radius += (!shrinks && radius < widest) as i32 - shrinks as i32;
    }

    trunk(ground, pos, TreeKind::Pine.log(), height - 1, is_open);

    true
}

fn needles(ground: &mut impl Ground, middle: BlockPos, radius: i32) {
    for (dx, dz) in square(radius).filter(|(dx, dz)| radius <= 0 || !is_corner(*dx, *dz, radius)) {
        put_if(ground, middle.offset(dx, 0, dz), TreeKind::Spruce.leaves(), |old| !is_solid(old));
    }
}

fn spruce(ground: &mut impl Ground, pos: BlockPos, random: &mut JavaRandom) -> bool {
    let height = random.below(4) + 6;
    let bare = 1 + random.below(2);
    let widest = 2 + random.below(2);
    let room = |up: i32| [widest, 0][(up < bare) as usize];
    if !has_room(ground, pos, height, room, is_open) || !is_soil(ground, pos.down()) {
        return false;
    }

    ground.set(pos.down(), DIRT);
    let (mut radius, mut limit, mut start) = (random.below(2), 1, 0);
    for down in 0..=height - bare {
        needles(ground, pos.offset(0, height - down, 0), radius);
        if radius >= limit {
            radius = start;
            start = 1;
            limit = (limit + 1).min(widest);
            continue;
        }

        radius += 1;
    }

    let short = random.below(3);
    trunk(ground, pos, TreeKind::Spruce.log(), height - short, is_open);

    true
}

fn shrub(ground: &mut impl Ground, pos: BlockPos, random: &mut JavaRandom) -> bool {
    let mut pos = pos;
    while is_open(ground.block(pos)) && pos.y > 0 {
        pos = pos.down();
    }

    if !matches!(ground.block(pos).id(), blocks::GRASS | blocks::DIRT) {
        return false;
    }

    let root = pos.up();
    ground.set(root, TreeKind::Shrub.log());
    for (up, radius) in [(0, 2), (1, 1), (2, 0)] {
        for (dx, dz) in square(radius) {
            if !is_corner(dx, dz, radius) || random.below(2) != 0 {
                put_if(ground, root.offset(dx, up, dz), TreeKind::Shrub.leaves(), |old| !is_solid(old));
            }
        }
    }

    true
}

fn swamp(ground: &mut impl Ground, pos: BlockPos, random: &mut JavaRandom) -> bool {
    let height = random.below(4) + 5;
    let mut pos = pos;
    while ground.block(pos.down()).is_water() {
        pos = pos.down();
    }

    let clear = |up: i32| {
        let mut spots = square(widening(height, 3)(up)).map(|(dx, dz)| ground.block(pos.offset(dx, up, dz)));
        spots.all(|state| is_open(state) || state.is_water() && up == 0)
    };
    let fits = pos.y >= 1 && pos.y + height < 256 && (0..=height + 1).all(clear);
    if !fits || !matches!(ground.block(pos.down()).id(), blocks::GRASS | blocks::DIRT) {
        return false;
    }

    let kind = TreeKind::Swamp;
    ground.set(pos.down(), DIRT);
    canopy(ground, pos, height, 2, kind.leaves(), random, |old| !is_solid(old));
    trunk(ground, pos, kind.log(), height, |old| is_open(old) || old.is_water());
    hang_vines(ground, pos, height, 2, random);

    true
}

fn acacia(ground: &mut impl Ground, pos: BlockPos, random: &mut JavaRandom) -> bool {
    let height = random.below(3) + random.below(3) + 5;
    let soil = matches!(ground.block(pos.down()).id(), blocks::GRASS | blocks::DIRT);
    if !has_room(ground, pos, height, widening(height, 2), is_growable) || !soil {
        return false;
    }

    ground.set(pos.down(), DIRT);
    let face = turn(random.below(4));
    let bend = height - random.below(4) - 1;
    let lean = 3 - random.below(3);
    let top = lean_trunk(ground, pos, face, 0..height, bend, lean);
    flat_crown(ground, top, 3);
    for (dx, dz) in [(2, 0), (-2, 0), (0, 2), (0, -2)] {
        put_leaf(ground, top.offset(dx, 1, dz), TreeKind::Acacia.leaves());
    }

    let other = turn(random.below(4));
    if other == face {
        return true;
    }

    let start = bend - random.below(2) - 1;
    let reach = 1 + random.below(3);
    let end = height.min(start + reach);
    let tip = lean_trunk(ground, pos, other, start..end, start, reach);
    if tip.y > pos.y {
        flat_crown(ground, tip, 2);
    }

    true
}

fn lean_trunk(
    ground: &mut impl Ground,
    pos: BlockPos,
    face: Face,
    levels: std::ops::Range<i32>,
    bend: i32,
    lean: i32,
) -> BlockPos {
    let (dx, _, dz) = face.offset();
    let branch = levels.start == bend;
    let mut spot = BlockPos::new(pos.x, 0, pos.z);
    for up in levels {
        let shift = (up - bend.max(1) + 1).clamp(0, lean);
        if branch && up < 1 {
            continue;
        }

        (spot.x, spot.z) = (pos.x + dx * shift, pos.z + dz * shift);
        let place = BlockPos::new(spot.x, pos.y + up, spot.z);
        if put_if(ground, place, TreeKind::Acacia.log(), is_open) {
            spot.y = place.y;
        }
    }

    spot
}

fn flat_crown(ground: &mut impl Ground, top: BlockPos, radius: i32) {
    let leaf = TreeKind::Acacia.leaves();
    for (dx, dz) in square(radius).filter(|(dx, dz)| !is_corner(*dx, *dz, radius)) {
        put_leaf(ground, top.offset(dx, 0, dz), leaf);
    }

    square(1).for_each(|(dx, dz)| put_leaf(ground, top.offset(dx, 1, dz), leaf));
}

fn dark_oak(ground: &mut impl Ground, pos: BlockPos, random: &mut JavaRandom) -> bool {
    let kind = TreeKind::DarkOak;
    let height = random.below(3) + random.below(2) + 6;
    let soil = matches!(ground.block(pos.down()).id(), blocks::GRASS | blocks::DIRT);
    if !soil || !has_room(ground, pos, height, widening(height, 2), is_growable) {
        return false;
    }

    CORNERS.iter().for_each(|(dx, dz)| ground.set(pos.offset(*dx, -1, *dz), DIRT));
    let (dx, _, dz) = turn(random.below(4)).offset();
    let bend = height - random.below(4);
    let lean = 2 - random.below(3);
    let mut top = pos;
    for up in 0..height {
        let shift = (up - bend + 1).clamp(0, lean);
        top = pos.offset(dx * shift, up, dz * shift);
        if is_open(ground.block(top)) {
            CORNERS.iter().for_each(|(dx, dz)| {
                put_if(ground, top.offset(*dx, 0, *dz), kind.log(), is_growable);
            });
        }
    }

    dark_crown(ground, top, random);
    for (dx, dz) in ring(-1, 2).filter(|(dx, dz)| !(0..=1).contains(dx) || !(0..=1).contains(dz)) {
        if random.below(3) > 0 {
            continue;
        }

        for down in 0..random.below(3) + 2 {
            put_if(ground, BlockPos::new(pos.x + dx, top.y - down - 1, pos.z + dz), kind.log(), is_growable);
        }

        let tip = top.offset(dx, 0, dz);
        square(1).for_each(|(dx, dz)| put_dark_leaf(ground, tip.offset(dx, 0, dz)));
        let wide = square(2).filter(|(dx, dz)| !is_corner(*dx, *dz, 2));
        wide.for_each(|(dx, dz)| put_dark_leaf(ground, tip.offset(dx, -1, dz)));
    }

    true
}

fn put_dark_leaf(ground: &mut impl Ground, pos: BlockPos) {
    put_if(ground, pos, TreeKind::DarkOak.leaves(), BlockState::is_air);
}

fn dark_crown(ground: &mut impl Ground, top: BlockPos, random: &mut JavaRandom) {
    for (dx, dz) in ring(-2, 0) {
        let mirrored = [(dx, dz), (1 - dx, dz), (dx, 1 - dz), (1 - dx, 1 - dz)];
        mirrored.iter().for_each(|(dx, dz)| put_dark_leaf(ground, top.offset(*dx, -1, *dz)));
        if (dx > -2 || dz > -1) && (dx != -1 || dz != -2) {
            mirrored.iter().for_each(|(dx, dz)| put_dark_leaf(ground, top.offset(*dx, 1, *dz)));
        }
    }

    if random.bool() {
        CORNERS.iter().for_each(|(dx, dz)| put_dark_leaf(ground, top.offset(*dx, 2, *dz)));
    }

    let edge = |side: i32| side == -3 || side == 4;
    for (dx, dz) in ring(-3, 4).filter(|(dx, dz)| !edge(*dx) || !edge(*dz)) {
        if dx.abs() < 3 || dz.abs() < 3 {
            put_dark_leaf(ground, top.offset(dx, 0, dz));
        }
    }
}

fn is_giant_spot(ground: &impl Ground, pos: BlockPos, height: i32) -> bool {
    let radius = |up: i32| 2 - (up == 0) as i32;
    let soil = matches!(ground.block(pos.down()).id(), blocks::GRASS | blocks::DIRT);

    pos.y >= 2 && soil && has_room(ground, pos, height, radius, is_growable)
}

fn wide_disc(ground: &mut impl Ground, middle: BlockPos, radius: i32, leaf: BlockState) {
    let near = |dx: i32, dz: i32| dx * dx + dz * dz <= radius * radius;
    for (dx, dz) in ring(-radius, radius + 1) {
        if near(dx, dz) || near(dx - 1, dz - 1) || near(dx, dz - 1) || near(dx - 1, dz) {
            put_leaf(ground, middle.offset(dx, 0, dz), leaf);
        }
    }
}

fn round_disc(ground: &mut impl Ground, middle: BlockPos, radius: i32, leaf: BlockState) {
    for (dx, dz) in square(radius).filter(|(dx, dz)| dx * dx + dz * dz <= radius * radius) {
        put_leaf(ground, middle.offset(dx, 0, dz), leaf);
    }
}

fn giant_jungle(ground: &mut impl Ground, pos: BlockPos, random: &mut JavaRandom) -> bool {
    let kind = TreeKind::GiantJungle;
    let classic = rules().ground.classic;
    let height = match classic {
        true => random.below(20) + 10 + random.below(3),
        false => random.below(3) + 10 + random.below(20),
    };
    if !is_giant_spot(ground, pos, height) {
        return false;
    }

    CORNERS.iter().for_each(|(dx, dz)| ground.set(pos.offset(*dx, -1, *dz), DIRT));
    match classic {
        true => ragged_canopy(ground, pos.offset(0, height, 0), 2, random),
        false => (-2..=0).for_each(|down| {
            wide_disc(ground, pos.offset(0, height + down, 0), 3 - down, kind.leaves());
        }),
    }

    let mut up = height - 2 - random.below(4);
    while up > height / 2 {
        giant_branch(ground, pos.offset(0, up, 0), random);
        up -= 2 + random.below(4);
    }

    for up in 0..height {
        for (idx, (dx, dz)) in CORNERS.into_iter().enumerate().filter(|(idx, _)| *idx == 0 || up < height - 1) {
            let sides = [
                [VINED_SIDES[0], VINED_SIDES[2]],
                [VINED_SIDES[1], VINED_SIDES[2]],
                [VINED_SIDES[1], VINED_SIDES[3]],
                [VINED_SIDES[0], VINED_SIDES[3]],
            ];
            let spot = pos.offset(dx, up, dz);
            let passes = [is_open, is_growable][rules().ground.trees_push_through as usize];
            if put_if(ground, spot, kind.log(), passes) && up > 0 {
                wrap_vines(ground, spot, &sides[idx], random);
            }
        }
    }

    true
}

fn ragged_canopy(ground: &mut impl Ground, top: BlockPos, size: i32, random: &mut JavaRandom) {
    for down in (0..=2).rev() {
        let radius = size + 1 + down;
        for (dx, dz) in ring(-radius, radius + 1) {
            let gap = dx * dx + dz * dz;
            let near = (dx >= 0 || dz >= 0 || gap <= radius * radius)
                && (dx <= 0 && dz <= 0 || gap <= (radius + 1) * (radius + 1));
            if near && (random.below(4) != 0 || gap <= (radius - 1) * (radius - 1)) {
                put_leaf(ground, top.offset(dx, -down, dz), TreeKind::GiantJungle.leaves());
            }
        }
    }
}

fn giant_branch(ground: &mut impl Ground, joint: BlockPos, random: &mut JavaRandom) {
    let angle = random.float() * std::f32::consts::PI * 2.0;
    if rules().ground.classic {
        let tip = joint.offset((0.5 + cos(angle) * 4.0) as i32, 0, (0.5 + sin(angle) * 4.0) as i32);
        ragged_canopy(ground, tip, 0, random);
    }

    let mut tip = joint;
    for step in 0..5 {
        let (dx, dz) = ((1.5 + cos(angle) * step as f32) as i32, (1.5 + sin(angle) * step as f32) as i32);
        tip = joint.offset(dx, 0, dz);
        ground.set(tip.offset(0, step / 2 - 3, 0), TreeKind::GiantJungle.log());
    }

    if rules().ground.classic {
        return;
    }

    for down in (0..=1 + random.below(2)).rev() {
        round_disc(ground, tip.offset(0, -down, 0), 1 + down, TreeKind::GiantJungle.leaves());
    }
}

fn giant_spruce(ground: &mut impl Ground, pos: BlockPos, kind: TreeKind, random: &mut JavaRandom) -> bool {
    let height = random.below(3) + 13 + random.below(15);
    if !is_giant_spot(ground, pos, height) {
        return false;
    }

    CORNERS.iter().for_each(|(dx, dz)| ground.set(pos.offset(*dx, -1, *dz), DIRT));
    let crown = random.below(5) + [3, 13][(kind == TreeKind::GiantSpruce) as usize];
    let mut last = 0;
    for down in (0..=crown).rev() {
        let middle = pos.offset(0, height - down, 0);
        let radius = (down as f32 / crown as f32 * 3.5).floor() as i32;
        let wider = down > 0 && radius == last && middle.y & 1 == 0;
        wide_disc(ground, middle, radius + wider as i32, kind.leaves());
        last = radius;
    }

    for up in 0..height {
        for (dx, dz) in CORNERS.into_iter().filter(|corner| *corner == (0, 0) || up < height - 1) {
            put_if(ground, pos.offset(dx, up, dz), kind.log(), is_open);
        }
    }

    spread_podzol(ground, pos, random);

    true
}

fn spread_podzol(ground: &mut impl Ground, pos: BlockPos, random: &mut JavaRandom) {
    for (dx, dz) in [(-1, -1), (2, -1), (-1, 2), (2, 2)] {
        podzol_patch(ground, pos.offset(dx, 0, dz));
    }

    for _ in 0..5 {
        let spot = random.below(64);
        let (dx, dz) = (spot % 8, spot / 8);
        if dx == 0 || dx == 7 || dz == 0 || dz == 7 {
            podzol_patch(ground, pos.offset(dx - 3, 0, dz - 3));
        }
    }
}

fn podzol_patch(ground: &mut impl Ground, middle: BlockPos) {
    for (dx, dz) in square(2).filter(|(dx, dz)| !is_corner(*dx, *dz, 2)) {
        let spots = (-3..=2).rev().map(|up| (up, middle.offset(dx, up, dz)));
        let mut reached = spots.map(|(up, spot)| (up, spot, ground.block(spot)));
        let found = reached.find(|(up, _, state)| {
            let soil = matches!(state.id(), blocks::GRASS | blocks::DIRT);
            soil || !state.is_air() && *up < 0
        });
        if let Some((_, spot, state)) = found
            && matches!(state.id(), blocks::GRASS | blocks::DIRT)
        {
            ground.set(spot, BlockState::new(blocks::DIRT, 2));
        }
    }
}

fn leaning(value: f64) -> i32 {
    match rules().ground.rounds_to_zero {
        true => value as i32,
        false => value.floor() as i32,
    }
}

fn line(from: BlockPos, to: BlockPos, whole: impl Fn(f64) -> i32) -> impl Iterator<Item = BlockPos> {
    let gaps = [to.x - from.x, to.y - from.y, to.z - from.z];
    let steps = gaps.iter().map(|gap| gap.abs()).max().unwrap_or(0);
    let slopes = gaps.map(|gap| gap as f64 / steps.max(1) as f64);

    (0..=steps).map(move |step| {
        let at = |start: i32, slope: f64| whole(start as f64 + step as f64 * slope);

        BlockPos::new(at(from.x, slopes[0]), at(from.y, slopes[1]), at(from.z, slopes[2]))
    })
}

fn blocked_at(ground: &impl Ground, from: BlockPos, to: BlockPos) -> Option<i32> {
    let nudge = [0.5, 0.0][rules().ground.big_oaks_share_size as usize];
    let mut way = line(from, to, |value| leaning(value + nudge));

    way.position(|pos| !lets_trees_in(ground.block(pos))).map(|idx| idx as i32)
}

fn limb(ground: &mut impl Ground, from: BlockPos, to: BlockPos) {
    for pos in line(from, to, |value| (value + 0.5).floor() as i32) {
        let (dx, dz) = ((pos.x - from.x).abs(), (pos.z - from.z).abs());
        let axis = match dx.max(dz) {
            0 => 0,
            _ if rules().olden.logs_always_stand => 0,
            longest if dx == longest => 4,
            _ => 8,
        };
        ground.set(pos, BlockState::new(blocks::LOG, axis));
    }
}

pub fn big_oak_size(random: &mut JavaRandom) -> i32 {
    5 + random.below(12)
}

fn big_oak_room(ground: &impl Ground, pos: BlockPos, wanted: i32) -> Option<i32> {
    let blocked = blocked_at(ground, pos, pos.offset(0, wanted - 1, 0));
    if !is_soil(ground, pos.down()) || blocked.is_some_and(|free| free < 6) {
        return None;
    }

    Some(blocked.unwrap_or(wanted))
}

pub fn big_oak_like_the_last(ground: &mut impl Ground, pos: BlockPos, size: &mut Option<i32>, random: &mut JavaRandom) {
    let mut random = JavaRandom::new(random.long());
    let wanted = size.unwrap_or_else(|| big_oak_size(&mut random));
    let limit = big_oak_room(ground, pos, wanted).unwrap_or(wanted);
    *size = Some(limit);
    big_oak(ground, pos, limit, &mut random);
}

fn big_oak(ground: &mut impl Ground, pos: BlockPos, wanted: i32, random: &mut JavaRandom) -> bool {
    let Some(limit) = big_oak_room(ground, pos, wanted) else {
        return false;
    };

    let height = ((limit as f64 * 0.618) as i32).min(limit - 1);
    let branches = plan_branches(ground, pos, limit, height, random);
    for (branch, up) in branches.iter().flat_map(|branch| (0..5).map(move |up| (branch, up))) {
        let size = [3.0f64, 2.0][(up == 0 || up == 4) as usize];
        let reach = (size + 0.618) as i32;
        let inside = |side: i32| (side.abs() as f64 + 0.5).powi(2);
        for (dx, dz) in square(reach).filter(|(dx, dz)| inside(*dx) + inside(*dz) <= size * size) {
            put_leaf(ground, branch.tip.offset(dx, up, dz), TreeKind::BigOak.leaves());
        }
    }

    limb(ground, pos, pos.offset(0, height, 0));
    for branch in &branches {
        let joint = BlockPos::new(pos.x, branch.joint, pos.z);
        if joint != branch.tip && (branch.joint - pos.y) as f64 >= limit as f64 * 0.2 {
            limb(ground, joint, branch.tip);
        }
    }

    true
}

fn branch_reach(limit: i32, up: i32) -> f32 {
    if (up as f32) < limit as f32 * 0.3 {
        return -1.0;
    }

    let half = limit as f32 / 2.0;
    let gap = half - up as f32;
    if gap == 0.0 {
        return half * 0.5;
    }

    [(half * half - gap * gap).max(0.0).sqrt() * 0.5, 0.0][(gap.abs() >= half) as usize]
}

fn plan_branches(ground: &impl Ground, pos: BlockPos, limit: i32, height: i32, random: &mut JavaRandom) -> Vec<Branch> {
    let count = ((1.382 + (limit as f64 / 13.0).powi(2)) as i32).max(1);
    let crown = pos.y + height;
    let mut ret = vec![Branch {
        tip: pos.offset(0, limit - 5, 0),
        joint: crown,
    }];
    for up in (0..=limit - 5).rev() {
        let reach = branch_reach(limit, up);
        for _ in 0..[count, 0][(reach < 0.0) as usize] {
            let far = reach as f64 * (random.float() as f64 + 0.328);
            let angle = (random.float() * 2.0) as f64 * PI;
            let side = |start: i32, turn: f64| leaning(start as f64 + far * turn + 0.5);
            let tip = BlockPos::new(side(pos.x, angle.sin()), pos.y + up - 1, side(pos.z, angle.cos()));
            let (dx, dz) = (tip.x - pos.x, tip.z - pos.z);
            let slope = ((dx * dx + dz * dz) as f64).sqrt() * 0.381;
            let joint = ((tip.y as f64 - slope) as i32).min(crown);
            let clear = |from: BlockPos, to: BlockPos| blocked_at(ground, from, to).is_none();
            if clear(tip, tip.offset(0, 5, 0)) && clear(BlockPos::new(pos.x, joint, pos.z), tip) {
                ret.push(Branch { tip, joint });
            }
        }
    }

    ret
}

fn cap_face(dx: i32, dz: i32, radius: i32, inner: i32) -> u8 {
    let side = |along: i32, across: i32| match along {
        _ if along == -radius => -1,
        _ if along == radius => 1,
        _ if across.abs() == radius && along == -inner => -1,
        _ if across.abs() == radius && along == inner => 1,
        _ => 0,
    };

    (5 + side(dx, dz) + side(dz, dx) * 3) as u8
}

fn mushroom(ground: &mut impl Ground, pos: BlockPos, kind: TreeKind, random: &mut JavaRandom) -> bool {
    let height = random.below(3) + 4;
    let room = |up: i32| [3, 0][(up <= 3) as usize];
    let soil = matches!(ground.block(pos.down()).id(), blocks::GRASS | blocks::DIRT | blocks::MYCELIUM);
    if !has_room(ground, pos, height, room, is_open) || !soil {
        return false;
    }

    let brown = kind == TreeKind::BrownMushroom;
    let block = [blocks::RED_MUSHROOM_BLOCK, blocks::BROWN_MUSHROOM_BLOCK][brown as usize];
    for up in [height - 3, height][brown as usize]..=height {
        let radius = match (brown, up == height) {
            (true, _) => 3,
            (_, true) => 1,
            _ => 2,
        };
        let cornered = brown || up < height;
        for (dx, dz) in square(radius).filter(|(dx, dz)| !cornered || !is_corner(*dx, *dz, radius)) {
            let inner = [radius, radius - 1][cornered as usize];
            let face = cap_face(dx, dz, radius, inner);
            if face != 5 || up == height {
                put_if(ground, pos.offset(dx, up, dz), BlockState::new(block, face), |old| !is_solid(old));
            }
        }
    }

    trunk(ground, pos, BlockState::new(block, 10), height, |old| !is_solid(old));

    true
}
