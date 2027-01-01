use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::Game;
use crate::data::blocks;
use crate::world::position::{BlockPos, SIDES, Vec3};
use crate::world::{QuickMap, World};

const MAX_NODES: usize = 300;
const DROP_LIMIT: i32 = 3;
const FRESH_FOR: i64 = 40;
const SEARCHES_PER_TICK: usize = 12;

#[derive(Default)]
pub struct Path {
    steps: Vec<BlockPos>,
    at: usize,
    goal: BlockPos,
    made: i64,
}

fn guess(from: BlockPos, to: BlockPos) -> i32 {
    (from.x - to.x).abs() + (from.y - to.y).abs() + (from.z - to.z).abs()
}

impl World {
    fn is_open(&self, pos: BlockPos) -> bool {
        let state = self.block(pos);
        let door = state.is_door() && state.id() != blocks::IRON_DOOR;
        let harmful = state.is_lava() || matches!(state.id(), blocks::FIRE | blocks::CACTUS | blocks::WEB);

        !harmful && (door || !state.blocks_movement())
    }

    fn can_stand(&self, pos: BlockPos, cells: i32) -> bool {
        let below = self.block(pos.down());
        let floor = below.blocks_movement() && !below.is_fence() || below.is_water();

        floor && below.id() != blocks::CACTUS && (0..cells).all(|up| self.is_open(pos.offset(0, up, 0)))
    }

    fn step_to(&self, from: BlockPos, next: BlockPos, cells: i32) -> Option<BlockPos> {
        if self.can_stand(next, cells) {
            return Some(next);
        }

        let headroom = self.is_open(from.offset(0, cells, 0));
        if headroom && self.can_stand(next.up(), cells) {
            return Some(next.up());
        }

        if !(0..cells).all(|up| self.is_open(next.offset(0, up, 0))) {
            return None;
        }

        (1..=DROP_LIMIT).map(|down| next.offset(0, -down, 0)).find(|spot| self.can_stand(*spot, cells))
    }

    pub fn find_path(&self, from: BlockPos, to: BlockPos, cells: i32) -> Vec<BlockPos> {
        let mut came: QuickMap<BlockPos, (BlockPos, i32)> = QuickMap::default();
        let mut open = BinaryHeap::from([(Reverse(guess(from, to)), Reverse(0), from)]);
        let mut best = (guess(from, to), from);
        came.insert(from, (from, 0));
        while let Some((_, Reverse(cost), pos)) = open.pop() {
            if pos == to || came.len() > MAX_NODES {
                break;
            }

            for next in SIDES.iter().filter_map(|side| self.step_to(pos, pos.side(*side), cells)) {
                let cost = cost + 1;
                if came.get(&next).is_some_and(|(_, known)| *known <= cost) {
                    continue;
                }

                came.insert(next, (pos, cost));
                open.push((Reverse(cost + guess(next, to)), Reverse(cost), next));
                if guess(next, to) < best.0 {
                    best = (guess(next, to), next);
                }
            }
        }

        let mut ret = vec![best.1];
        let mut spot = best.1;
        while spot != from {
            spot = came[&spot].0;
            ret.push(spot);
        }

        ret.reverse();

        ret
    }
}

impl Game {
    pub fn next_step(&mut self, id: i32, goal: Vec3) -> Vec3 {
        let tick = self.tick;
        let entity = &self.entities[&id];
        let (pos, height) = (entity.body.pos, entity.body.height);
        let world = self.world(entity.body.dimension);
        let direct = (goal.y - pos.y).abs() < 1.5 && world.can_see(pos.raised(0.5), goal.raised(0.5));
        if direct || !entity.body.on_ground {
            return goal;
        }

        let target = BlockPos::containing(goal);
        let mob = entity.mob().unwrap();
        let stale = tick - mob.path.made > FRESH_FOR || guess(mob.path.goal, target) > 2 || mob.path.steps.is_empty();
        if stale && self.searches < SEARCHES_PER_TICK {
            let steps = world.find_path(BlockPos::containing(pos.raised(0.2)), target, (height.ceil() as i32).max(1));
            self.searches += 1;
            self.entities.get_mut(&id).unwrap().mob_mut().unwrap().path = Path {
                steps,
                at: 1,
                goal: target,
                made: tick,
            };
        }

        let path = &mut self.entities.get_mut(&id).unwrap().mob_mut().unwrap().path;
        let middle = |step: &BlockPos| step.middle();
        while path.steps.get(path.at).is_some_and(|step| (middle(step) - pos).horizontal() < 0.6) {
            path.at += 1;
        }

        path.steps.get(path.at).map_or(goal, middle)
    }
}
