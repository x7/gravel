use super::loot::{Loot, Order};
use super::plan::{Bounds, Spot, aimed};
use crate::data::blocks::{self, BlockState};
use crate::game::block_entity::ContainerKind;
use crate::nbt::Compound;
use crate::random::JavaRandom;
use crate::version::rules;
use crate::world::generator::canvas::Canvas;
use crate::world::generator::trees::Ground;
use crate::world::level::double_list;
use crate::world::position::{BlockPos, Face};

const AIR: BlockState = BlockState::AIR;
const SIDES: [Face; 4] = [Face::North, Face::East, Face::South, Face::West];

type Drawing = Box<dyn Fn(&mut Painter) + Send + Sync>;

pub struct Part {
    pub bounds: Bounds,
    pub facing: Face,
    pub dry: bool,
    draw: Drawing,
}

pub struct Painter<'a> {
    pub canvas: &'a mut Canvas,
    pub random: &'a mut JavaRandom,
    pub tile: Bounds,
    pub room: Bounds,
    pub facing: Face,
    pub desert: bool,
}

impl Part {
    pub fn new(bounds: Bounds, facing: Face, dry: bool, draw: impl Fn(&mut Painter) + Send + Sync + 'static) -> Self {
        Part {
            bounds,
            facing,
            dry,
            draw: Box::new(draw),
        }
    }

    pub fn paint(&self, canvas: &mut Canvas, tile: Bounds, random: &mut JavaRandom) {
        let mut painter = Painter {
            canvas,
            random,
            tile,
            room: self.bounds,
            facing: self.facing,
            desert: false,
        };
        (self.draw)(&mut painter);
    }
}

fn sandy(state: BlockState) -> BlockState {
    match state.id() {
        blocks::LOG | blocks::COBBLESTONE | blocks::GRAVEL => BlockState::new(blocks::SANDSTONE, 0),
        blocks::PLANKS => BlockState::new(blocks::SANDSTONE, 2),
        blocks::OAK_STAIRS | blocks::STONE_STAIRS => BlockState::new(blocks::SANDSTONE_STAIRS, state.meta()),
        _ => state,
    }
}

pub fn is_full(state: BlockState) -> bool {
    state.is_cube()
}

pub fn away_from_walls(canvas: &Canvas, pos: BlockPos) -> Face {
    let full = |face: Face| is_full(canvas.block(pos.side(face)));
    let backed = |face: &Face| full(face.opposite()) && !full(*face);

    [Face::West, Face::East, Face::North].into_iter().find(backed).unwrap_or(Face::South)
}

pub fn chest_facing(canvas: &Canvas, pos: BlockPos) -> Face {
    let full = |face: Face| is_full(canvas.block(pos.side(face)));
    let walls: Vec<Face> = SIDES.into_iter().filter(|side| full(*side)).collect();
    if walls.len() == 1 {
        return walls[0].opposite();
    }

    let mut face = Face::North;
    for turn in [Face::opposite, Face::clockwise, Face::opposite] {
        if full(face) {
            face = turn(face);
        }
    }

    face
}

impl Painter<'_> {
    pub fn inside(&mut self, corner: Spot, [width, height, depth]: Spot) -> Painter<'_> {
        let [x, y, z] = corner;
        let far = [x + width - 1, y + height - 1, z + depth - 1];

        Painter {
            room: Bounds::between(self.at(corner), self.at(far)),
            canvas: self.canvas,
            random: self.random,
            tile: self.tile,
            facing: self.facing,
            desert: self.desert,
        }
    }

    pub fn at(&self, [x, y, z]: Spot) -> BlockPos {
        let (low, high) = (self.room.low, self.room.high);
        let y = low.y + y;
        match self.facing {
            Face::North => BlockPos::new(low.x + x, y, high.z - z),
            Face::West => BlockPos::new(high.x - z, y, low.z + x),
            Face::East => BlockPos::new(low.x + z, y, low.z + x),
            _ => BlockPos::new(low.x + x, y, low.z + z),
        }
    }

    pub fn reaches(&self, pos: BlockPos) -> bool {
        self.tile.contains(pos)
    }

    pub fn has_passed(&self, from: Spot, to: Spot) -> bool {
        let current = tile_of(self.tile.low);

        [from, to].into_iter().all(|spot| tile_of(self.at(spot)) < current)
    }

    pub fn recall(&mut self, spot: Spot, state: BlockState) {
        if self.has_passed(spot, spot) {
            self.canvas.set(self.at(spot), state);
        }
    }

    pub fn block(&self, spot: Spot) -> BlockState {
        let pos = self.at(spot);

        match self.reaches(pos) {
            true => self.canvas.block(pos),
            false => AIR,
        }
    }

    pub fn set(&mut self, spot: Spot, state: BlockState) {
        self.lay(spot, aimed(self.skinned(state), self.facing));
    }

    fn skinned(&self, state: BlockState) -> BlockState {
        match self.desert {
            true => sandy(state),
            false => state,
        }
    }

    pub fn lay(&mut self, spot: Spot, state: BlockState) {
        let pos = self.at(spot);
        if self.reaches(pos) {
            self.canvas.set(pos, state);
        }
    }

    pub fn sets(&mut self, spots: &[Spot], state: BlockState) {
        spots.iter().for_each(|spot| self.set(*spot, state));
    }

    pub fn fill(&mut self, from: Spot, to: Spot, state: BlockState) {
        cells(from, to).for_each(|spot| self.set(spot, state));
    }

    pub fn clear(&mut self, from: Spot, to: Spot) {
        self.fill(from, to, AIR);
    }

    pub fn replace(&mut self, from: Spot, to: Spot, mut pick: impl FnMut(&mut JavaRandom, bool) -> BlockState) {
        for spot in cells(from, to) {
            if self.block(spot).is_air() {
                continue;
            }

            let state = pick(self.random, is_edge(spot, from, to));
            self.set(spot, state);
        }
    }

    pub fn sprinkle(&mut self, chance: f32, from: Spot, to: Spot, state: BlockState) {
        for spot in cells(from, to) {
            self.maybe(chance, spot, state);
        }
    }

    pub fn maybe(&mut self, chance: f32, spot: Spot, state: BlockState) {
        if self.random.float() < chance {
            self.set(spot, state);
        }
    }

    pub fn maybe_torches(&mut self, chance: f32, spots: &[Spot]) {
        for spot in spots {
            if self.random.float() < chance {
                self.loose_torches(&[*spot]);
            }
        }
    }

    pub fn loose_torches(&mut self, spots: &[Spot]) {
        for spot in spots.iter().filter(|_| rules().rooms.torches_find_walls) {
            let pos = self.at(*spot);
            let walls = [Face::West, Face::East, Face::North, Face::South, Face::Down];
            let wall = walls.iter().position(|face| is_full(self.canvas.block(pos.side(*face))));
            if let Some(idx) = wall {
                self.lay(*spot, BlockState::new(blocks::TORCH, idx as u8 + 1));
            }
        }
    }

    pub fn torch(&mut self, spot: Spot, facing: Face) {
        let wall = self.at(spot).side(facing.opposite());
        let held = match self.reaches(wall) {
            true => is_full(self.canvas.block(wall)),
            false => tile_of(wall) < tile_of(self.tile.low),
        };
        let side = [Face::East, Face::West, Face::South, Face::North].iter().position(|face| *face == facing);
        if held {
            self.lay(spot, BlockState::new(blocks::TORCH, side.unwrap() as u8 + 1));
        }
    }

    pub fn clear_above(&mut self, spot: Spot) {
        let mut pos = self.at(spot);
        if !self.reaches(pos) {
            return;
        }

        while pos.y < 255 && !self.canvas.block(pos).is_air() {
            self.canvas.set(pos, AIR);
            pos = pos.up();
        }
    }

    pub fn pave(&mut self, x: i32, z: i32) {
        let top = self.canvas.on_floor(x, z).down();
        if !self.reaches(BlockPos::new(x, 64, z)) {
            return;
        }

        self.canvas.set(top, self.skinned(BlockState::new(blocks::GRAVEL, 0)));
        if rules().rooms.firm_roads {
            self.canvas.set(top.down(), self.skinned(BlockState::new(blocks::COBBLESTONE, 0)));
        }
    }

    pub fn pillar(&mut self, spot: Spot, state: BlockState) {
        let state = self.skinned(state);
        let mut pos = self.at(spot);
        if !self.reaches(pos) {
            return;
        }

        while pos.y > 1 && (self.canvas.block(pos).is_air() || self.canvas.block(pos).is_liquid()) {
            self.canvas.set(pos, state);
            pos = pos.down();
        }
    }

    pub fn pillars(&mut self, from: [i32; 2], to: [i32; 2], state: BlockState) {
        self.pillars_from(-1, from, to, state);
    }

    pub fn pillars_from(&mut self, y: i32, from: [i32; 2], to: [i32; 2], state: BlockState) {
        for spot in cells([from[0], y, from[1]], [to[0], y, to[1]]) {
            self.pillar(spot, state);
        }
    }

    pub fn wall(&mut self, from: Spot, to: Spot, mut pick: impl FnMut(&mut JavaRandom) -> BlockState) {
        for spot in cells(from, to) {
            let state = pick(self.random);
            self.set(spot, state);
        }
    }

    pub fn dispenser(&mut self, spot: Spot, facing: u8) {
        let pos = self.at(spot);
        if !self.reaches(pos) || self.canvas.block(pos).id() == blocks::DISPENSER {
            return;
        }

        self.set(spot, BlockState::new(blocks::DISPENSER, facing));
        let order = Order::roll(Loot::Arrows, 2, 0, self.random);
        self.store(pos, ContainerKind::Dispenser, order);
    }

    fn store(&mut self, pos: BlockPos, kind: ContainerKind, order: Order) {
        let mut slots = vec![None; kind.size()];
        order.stock(&mut slots, self.random);
        self.canvas.plan.container(pos, kind, slots);
    }

    pub fn chest(&mut self, spot: Spot, loot: Loot, low: i32, range: i32) {
        if self.reaches(self.at(spot)) {
            self.always_chest(spot, loot, low, range);
        }
    }

    pub fn always_chest(&mut self, spot: Spot, loot: Loot, low: i32, range: i32) {
        let pos = self.at(spot);
        let order = Order::roll(loot, low, range, self.random);
        if !self.reaches(pos) || self.canvas.block(pos).id() == blocks::CHEST {
            return;
        }

        let facing = (rules().rooms.chest_facing)(self.canvas, pos);
        self.canvas.set(pos, BlockState::new(blocks::CHEST, facing as u8));
        self.store(pos, ContainerKind::Chest, order);
    }

    pub fn spawner(&mut self, spot: Spot, mob: &'static str) {
        let pos = self.at(spot);
        if self.reaches(pos) {
            self.canvas.set(pos, BlockState::new(blocks::MOB_SPAWNER, 0));
            self.canvas.plan.spawner(pos, mob);
        }
    }

    pub fn being(&mut self, spot: Spot, name: &str, extra: Compound) {
        let pos = self.at(spot);
        if self.reaches(pos) {
            let place = double_list(&[pos.x as f64 + 0.5, pos.y as f64, pos.z as f64 + 0.5]);
            self.canvas.plan.being(pos, extra.with("id", name).with("Pos", place));
        }
    }

    pub fn door(&mut self, [x, y, z]: Spot, id: u16, halves: [u8; 2]) {
        self.lay([x, y, z], BlockState::new(id, halves[0]));
        self.lay([x, y + 1, z], BlockState::new(id, halves[1]));
    }
}

pub fn tile_of(pos: BlockPos) -> (i32, i32) {
    ((pos.x - 8) >> 4, (pos.z - 8) >> 4)
}

pub fn is_edge(spot: Spot, from: Spot, to: Spot) -> bool {
    (0..3).any(|axis| spot[axis] == from[axis] || spot[axis] == to[axis])
}

pub fn cells(from: Spot, to: Spot) -> impl Iterator<Item = Spot> {
    let [x, y, z] = from;

    (y..=to[1]).flat_map(move |y| (x..=to[0]).flat_map(move |x| (z..=to[2]).map(move |z| [x, y, z])))
}
