use super::Game;
use super::placing::horizontal;
use crate::data::blocks::{self, BlockState};
use crate::world::aabb::Aabb;
use crate::world::position::{BlockPos, Face, SIDES};
use crate::world::{Dimension, World};

const REACH: i32 = 41;
const PULLED: u8 = 1;
const TIGHT: u8 = 4;
const CUT: u8 = 8;

fn along(pos: BlockPos, face: Face, steps: i32) -> BlockPos {
    let (x, _, z) = face.offset();

    pos.offset(x * steps, 0, z * steps)
}

impl World {
    fn wire_end(&self, hook: BlockPos, facing: Face) -> Option<i32> {
        let hooked = |state: BlockState| {
            state.id() == blocks::TRIPWIRE_HOOK && horizontal(state.meta() & 3) == facing.opposite()
        };
        let next = |steps: &i32| self.block(along(hook, facing, *steps));
        let end = (1..=REACH).find(|steps| next(steps).id() != blocks::TRIPWIRE)?;

        (end > 1 && hooked(next(&end))).then_some(end)
    }

    fn hooks_of(&self, wire: BlockPos) -> Vec<BlockPos> {
        let end = |side: Face| {
            let spots = (0..=REACH).map(|steps| along(wire, side, steps));
            let last = spots.into_iter().find(|spot| self.block(*spot).id() != blocks::TRIPWIRE)?;
            let state = self.block(last);
            let faces_wire = horizontal(state.meta() & 3) == side.opposite();
            (state.id() == blocks::TRIPWIRE_HOOK && faces_wire).then_some(last)
        };

        SIDES.into_iter().filter_map(end).collect()
    }
}

impl Game {
    pub fn check_hook(&mut self, dimension: Dimension, hook: BlockPos) {
        let world = self.world(dimension);
        let state = world.block(hook);
        let facing = horizontal(state.meta() & 3);
        let end = world.wire_end(hook, facing);
        let wires: Vec<BlockPos> = (1..end.unwrap_or(1)).map(|steps| along(hook, facing, steps)).collect();
        let pulls = |state: BlockState| state.meta() & PULLED != 0 && state.meta() & CUT == 0;
        let pulled = wires.iter().any(|wire| pulls(world.block(*wire)));
        let level = (end.is_some() as u8) << 2 | (pulled as u8) << 3;
        for wire in wires {
            let state = self.world(dimension).block(wire);
            self.set_quietly(dimension, wire, state.with_meta(state.meta() | TIGHT));
        }

        let other = end.map(|end| along(hook, facing, end));
        for hook in [Some(hook), other].into_iter().flatten() {
            self.set_hook(dimension, hook, level);
        }
    }

    fn set_hook(&mut self, dimension: Dimension, hook: BlockPos, level: u8) {
        let state = self.world(dimension).block(hook);
        let next = state.with_meta(state.meta() & 3 | level);
        if state == next {
            return;
        }

        let (was, now) = (state.meta() & 8 != 0, level & 8 != 0);
        let sound = match (was, now, level & 4 != 0) {
            (false, true, _) => Some(("random.click", 0.6)),
            (true, false, _) => Some(("random.click", 0.5)),
            (_, _, true) => Some(("random.click", 0.7)),
            _ => Some(("random.bowhit", 1.2)),
        };
        if let Some((name, pitch)) = sound {
            self.sound(dimension, hook.center(), name, 0.4, pitch);
        }

        self.switch(dimension, hook, next);
    }

    pub fn check_tripwire(&mut self, dimension: Dimension, pos: BlockPos) {
        if self.world(dimension).block(pos).id() == blocks::TRIPWIRE_HOOK {
            return self.world_mut(dimension).schedule(pos, blocks::TRIPWIRE_HOOK, 1);
        }

        let hooks = self.world(dimension).hooks_of(pos);
        hooks.into_iter().for_each(|hook| self.check_hook(dimension, hook));
    }

    pub fn trip_wire(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        self.set_quietly(dimension, pos, state.with_meta(state.meta() | PULLED));
        self.world_mut(dimension).schedule(pos, blocks::TRIPWIRE, 10);
        self.check_tripwire(dimension, pos);
    }

    pub fn relax_wire(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        let area = Aabb::in_block(pos, &[0.0, 0.0, 0.0, 1.0, 0.5, 1.0]);
        let players = self.players.values().filter(|player| player.is_alive() && !player.is_spectator());
        let bodies = players.map(|player| &player.body).chain(self.entities.values().map(|entity| &entity.body));
        let touched = bodies
            .filter(|body| body.dimension == dimension && !body.removed)
            .any(|body| body.aabb().intersects(&area));
        if touched {
            return self.world_mut(dimension).schedule(pos, blocks::TRIPWIRE, 10);
        }

        self.set_quietly(dimension, pos, state.with_meta(state.meta() & !PULLED));
        self.check_tripwire(dimension, pos);
    }

    pub fn cut_wire(&mut self, dimension: Dimension, pos: BlockPos) {
        for side in SIDES {
            let steps = (1..=REACH)
                .find(|steps| self.world(dimension).block(along(pos, side, *steps)).id() != blocks::TRIPWIRE);
            let hook = along(pos, side, steps.unwrap_or(1));
            let state = self.world(dimension).block(hook);
            if state.id() == blocks::TRIPWIRE_HOOK && state.meta() & 4 != 0 {
                self.set_hook(dimension, hook, 12);
                self.world_mut(dimension).schedule(hook, blocks::TRIPWIRE_HOOK, 10);
            }
        }
    }
}
