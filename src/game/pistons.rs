use super::Game;
use super::block_entity::BlockEntity;
use super::blocks::is_diode;
use super::plugins::wire::{Spot, spots_tag};
use crate::data::blocks::{self, BlockState};
use crate::refused;
use crate::version::{rules, wire};
use crate::world::aabb::Aabb;
use crate::world::position::{BlockPos, FACES, Face, Vec3};
use crate::world::{Dimension, World};

const PUSH_LIMIT: usize = 12;
const TRAVEL_TICKS: i64 = 2;

pub struct Moving {
    dimension: Dimension,
    pos: BlockPos,
    state: BlockState,
    until: i64,
}

struct Push<'a> {
    world: &'a World,
    piston: BlockPos,
    facing: Face,
    moved: Vec<BlockPos>,
    broken: Vec<BlockPos>,
}

fn is_slime(state: BlockState) -> bool {
    state.id() == blocks::SLIME
}

impl Push<'_> {
    fn can_move(&self, pos: BlockPos) -> bool {
        let state = self.world.block(pos);
        let height = rules().build_height;
        let inside = (1..height - 1).contains(&pos.side(self.facing).y) && (0..height).contains(&pos.y);

        inside && can_be_pushed(state) && !breaks_when_pushed(state)
    }

    fn is_open(&self, pos: BlockPos) -> bool {
        self.world.block(pos).is_air()
    }

    fn start(&mut self, pos: BlockPos) -> bool {
        if self.is_open(pos) {
            return true;
        }

        if breaks_when_pushed(self.world.block(pos)) {
            self.broken.push(pos);
            return true;
        }

        if !self.can_move(pos) || !self.add_line(pos) {
            return false;
        }

        let mut idx = 0;
        while idx < self.moved.len() {
            if is_slime(self.world.block(self.moved[idx])) && !self.add_branches(self.moved[idx]) {
                return false;
            }

            idx += 1;
        }

        true
    }

    fn add_line(&mut self, pos: BlockPos) -> bool {
        if self.is_open(pos) || !self.can_move(pos) || pos == self.piston || self.moved.contains(&pos) {
            return true;
        }

        let mut line = vec![pos];
        let mut spot = pos;
        while is_slime(self.world.block(spot)) {
            spot = spot.side(self.facing.opposite());
            if self.is_open(spot) || !self.can_move(spot) || spot == self.piston {
                break;
            }

            line.insert(0, spot);
        }

        if line.len() + self.moved.len() > PUSH_LIMIT {
            return false;
        }

        line.retain(|spot| !self.moved.contains(spot));
        self.moved.extend(line);

        self.add_ahead(pos)
    }

    fn add_ahead(&mut self, pos: BlockPos) -> bool {
        let mut spot = pos.side(self.facing);
        loop {
            let state = self.world.block(spot);
            if state.is_air() || self.moved.contains(&spot) {
                return true;
            }

            if breaks_when_pushed(state) {
                self.broken.push(spot);
                return true;
            }

            if !self.can_move(spot) || spot == self.piston || self.moved.len() >= PUSH_LIMIT {
                return false;
            }

            self.moved.push(spot);
            spot = spot.side(self.facing);
        }
    }

    fn add_branches(&mut self, pos: BlockPos) -> bool {
        let ahead = self.facing;
        let mut across = FACES.into_iter().filter(|face| *face != ahead && *face != ahead.opposite());

        across.all(|face| self.add_line(pos.side(face)))
    }
}

impl Game {
    pub fn move_piston(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        let powered = self.world(dimension).is_powered(pos);
        let extended = state.meta() & 8 != 0;
        let Some(facing) = Face::from_index(state.meta() as i32 & 7).filter(|_| powered != extended) else {
            return;
        };

        let head = pos.side(facing);
        let far = head.side(facing);
        self.land_blocks(|moving| moving.dimension == dimension && [head, far].contains(&moving.pos));
        match powered {
            true => self.extend_piston(dimension, pos, state, facing),
            false => self.retract_piston(dimension, pos, state, facing),
        }
    }

    fn plan_push(&self, dimension: Dimension, piston: BlockPos, start: BlockPos, facing: Face) -> Option<Push<'_>> {
        let mut push = Push {
            world: self.world(dimension),
            piston,
            facing,
            moved: Vec::new(),
            broken: Vec::new(),
        };

        push.start(start).then_some(push)
    }

    fn show_piston(&self, dimension: Dimension, pos: BlockPos, state: BlockState, action: u8) {
        let packet = wire().block_action(pos, action, state.meta() & 7, state.id());
        self.send_near(dimension, pos.center(), 64.0, None, packet);
    }

    fn extend_piston(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState, facing: Face) {
        let head = pos.side(facing);
        let Some(push) = self.plan_push(dimension, pos, head, facing) else {
            return;
        };

        let (moved, broken) = (push.moved, push.broken);
        if !self.may_push(dimension, pos, facing, &moved, true) {
            return;
        }

        self.show_piston(dimension, pos, state, 0);
        self.shift_blocks(dimension, moved, broken, facing);
        let sticky = (state.id() == blocks::STICKY_PISTON) as u8 * 8;
        let arm = BlockState::new(blocks::PISTON_HEAD, facing.index() | sticky);
        self.set_quietly(dimension, pos, state.with_meta(state.meta() | 8));
        self.shove(dimension, &[(head, false)], facing);
        self.start_moving(dimension, head, arm);
        self.sound(dimension, pos.center(), "tile.piston.out", 0.5, 0.7);
        self.power_changed(dimension, pos);
    }

    fn retract_piston(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState, facing: Face) {
        let (head, next) = (pos.side(facing), pos.side(facing).side(facing));
        let arm = self.world(dimension).block(head);
        if arm.id() == blocks::PISTON_HEAD {
            self.set_quietly(dimension, head, BlockState::AIR);
        }

        let pulled = self.world(dimension).block(next);
        let sticks = state.id() == blocks::STICKY_PISTON && !breaks_when_pushed(pulled);
        let push = self.plan_push(dimension, pos, next, facing.opposite()).filter(|_| sticks);
        let (moved, broken) = push.map_or_else(Default::default, |push| (push.moved, push.broken));
        if !self.may_push(dimension, pos, facing, &moved, false) {
            self.set_quietly(dimension, head, arm);
            return;
        }

        self.show_piston(dimension, pos, state, 1);
        if !moved.is_empty() || !broken.is_empty() {
            self.shift_blocks(dimension, moved, broken, facing.opposite());
        }

        self.set_quietly(dimension, pos, state.with_meta(state.meta() & 7));
        self.sound(dimension, pos.center(), "tile.piston.in", 0.5, 0.7);
        for spot in [pos, head] {
            self.notify_around(dimension, spot);
            self.power_changed(dimension, spot);
        }
    }

    fn may_push(&mut self, dimension: Dimension, pos: BlockPos, facing: Face, moved: &[BlockPos], out: bool) -> bool {
        !refused!(self, "piston", Spot(dimension, pos), facing.index() as i32, spots_tag(dimension, moved), out)
    }

    fn shift_blocks(&mut self, dimension: Dimension, moved: Vec<BlockPos>, broken: Vec<BlockPos>, facing: Face) {
        broken.into_iter().for_each(|spot| self.destroy_block(dimension, spot));
        let world = self.world(dimension);
        let states: Vec<BlockState> = moved.iter().map(|spot| world.block(*spot)).collect();
        let shoved: Vec<(BlockPos, bool)> =
            moved.iter().zip(&states).map(|(spot, state)| (spot.side(facing), is_slime(*state))).collect();
        for spot in &moved {
            self.set_quietly(dimension, *spot, BlockState::AIR);
        }

        for (spot, state) in moved.iter().zip(states) {
            self.start_moving(dimension, spot.side(facing), state);
        }

        self.shove(dimension, &shoved, facing);
        for spot in moved {
            self.notify_around(dimension, spot);
            self.power_changed(dimension, spot);
        }
    }

    fn start_moving(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        self.set_quietly(dimension, pos, BlockState::new(blocks::PISTON_EXTENSION, state.meta()));
        self.moving.push(Moving {
            dimension,
            pos,
            state,
            until: self.tick + TRAVEL_TICKS,
        });
    }

    pub fn tick_pistons(&mut self) {
        let now = self.tick;
        self.land_blocks(|moving| moving.until <= now);
    }

    pub fn land_blocks(&mut self, wanted: impl Fn(&Moving) -> bool) {
        let (landed, left): (Vec<Moving>, Vec<Moving>) = std::mem::take(&mut self.moving).into_iter().partition(wanted);
        self.moving = left;
        let landed: Vec<Moving> = landed
            .into_iter()
            .filter(|moving| self.world(moving.dimension).block(moving.pos).id() == blocks::PISTON_EXTENSION)
            .collect();
        for moving in &landed {
            self.set_quietly(moving.dimension, moving.pos, moving.state);
        }

        for moving in landed {
            self.notify_around(moving.dimension, moving.pos);
            self.power_changed(moving.dimension, moving.pos);
        }
    }

    fn shove(&mut self, dimension: Dimension, spots: &[(BlockPos, bool)], facing: Face) {
        let spots: Vec<(Aabb, bool)> = spots.iter().map(|(pos, bouncy)| (Aabb::block(*pos), *bouncy)).collect();
        let (x, y, z) = facing.offset();
        let by = Vec3::new(x as f64, y as f64, z as f64);
        for entity in self.entities.values_mut().filter(|entity| entity.body.dimension == dimension) {
            let area = entity.body.aabb();
            let mut hits = spots.iter().filter(|(spot, _)| spot.intersects(&area)).peekable();
            if hits.peek().is_none() {
                continue;
            }

            entity.body.pos += by;
            entity.body.push_motion = true;
            if hits.any(|(_, bouncy)| *bouncy) {
                let motion = &mut entity.body.motion;
                *motion = Vec3::new(
                    [motion.x, by.x][(x != 0) as usize],
                    [motion.y, by.y][(y != 0) as usize],
                    [motion.z, by.z][(z != 0) as usize],
                );
            }
        }
    }
}

pub fn can_be_pushed(state: BlockState) -> bool {
    let id = state.id();
    let piston = matches!(id, blocks::PISTON | blocks::STICKY_PISTON) && state.meta() & 8 != 0;
    let fixed = matches!(id, blocks::OBSIDIAN | blocks::PISTON_HEAD | blocks::BEDROCK | blocks::PORTAL);

    !piston && !fixed && state.info().hardness.is_some() && BlockEntity::for_block(id, None).is_none()
}

pub fn breaks_when_pushed(state: BlockState) -> bool {
    let id = state.id();
    let soft = state.info().hardness == Some(0.0) && !state.blocks_movement();
    let named = matches!(
        id,
        blocks::MELON_BLOCK
            | blocks::PUMPKIN
            | blocks::LIT_PUMPKIN
            | blocks::CACTUS
            | blocks::DRAGON_EGG
            | blocks::COCOA
            | blocks::CAKE
            | blocks::BED
            | blocks::WEB
            | blocks::FLOWER_POT
            | blocks::LEVER
    );

    soft || named
        || state.is_liquid()
        || state.is_leaves()
        || state.is_door()
        || state.is_button()
        || state.is_pressure_plate()
        || state.is_climbable()
        || is_diode(state)
}
