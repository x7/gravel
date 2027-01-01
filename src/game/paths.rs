use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::Game;
use crate::data::blocks;
use crate::version::rules;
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

fn number(pos: BlockPos) -> i32 {
    pos.x | pos.y << 10 | pos.z << 20
}

fn gets_mixed_up(from: BlockPos, to: BlockPos) -> bool {
    let strange = |x: i32| !(0..1024).contains(&x);

    rules().raw.paths_get_mixed_up && (strange(from.x) || strange(to.x))
}

fn guess(from: BlockPos, to: BlockPos) -> i32 {
    (from.x - to.x).abs() + (from.y - to.y).abs() + (from.z - to.z).abs()
}

impl World {
    fn is_open(&self, pos: BlockPos) -> bool {
        let state = self.block(pos);
        let wild = &rules().wild;
        let door = match wild.simple_paths {
            true => state.is_door() && !wild.doors_stop_mobs && self.door_stands_open(pos, state),
            false => state.is_door() && state.id() != blocks::IRON_DOOR,
        };
        let harmful = match state.id() {
            blocks::FIRE => !wild.simple_paths,
            blocks::CACTUS | blocks::WEB => true,
            _ => state.is_lava() && !wild.lava_tempts_mobs,
        };

        !harmful && (door || !state.blocks_movement())
    }

    fn can_stand(&self, pos: BlockPos, cells: i32) -> bool {
        let below = self.block(pos.down());
        let simple = rules().wild.simple_paths;
        let steady = simple || !below.is_fence() && below.id() != blocks::CACTUS;
        let floats = below.is_water() || below.is_lava() && rules().wild.lava_tempts_mobs;
        let floor = below.blocks_movement() && steady || floats;

        floor && (0..cells).all(|up| self.is_open(pos.offset(0, up, 0)))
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
        let mixed = rules().raw.paths_get_mixed_up;
        let mut numbered: QuickMap<i32, BlockPos> = QuickMap::from_iter([(number(from), from)]);
        let to = match mixed {
            true => *numbered.entry(number(to)).or_insert(to),
            false => to,
        };
        let mut came: QuickMap<BlockPos, (BlockPos, i32)> = QuickMap::default();
        let mut open = BinaryHeap::from([(Reverse(guess(from, to)), Reverse(0), from)]);
        let mut best = (guess(from, to), from);
        came.insert(from, (from, 0));
        while let Some((_, Reverse(cost), pos)) = open.pop() {
            if pos == to || came.len() > MAX_NODES {
                break;
            }

            for next in SIDES.iter().filter_map(|side| self.step_to(pos, pos.side(*side), cells)) {
                let next = match mixed {
                    true => *numbered.entry(number(next)).or_insert(next),
                    false => next,
                };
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
        let target = BlockPos::containing(goal);
        let from = BlockPos::containing(pos.raised(0.2));
        let mixed = gets_mixed_up(from, target);
        let direct = !mixed && (goal.y - pos.y).abs() < 1.5 && world.can_see(pos.raised(0.5), goal.raised(0.5));
        if direct || !entity.body.on_ground {
            return goal;
        }

        let mob = entity.mob().unwrap();
        let lost = mixed && mob.path.at >= mob.path.steps.len();
        let stale =
            lost || tick - mob.path.made > FRESH_FOR || guess(mob.path.goal, target) > 2 || mob.path.steps.is_empty();
        if stale && self.searches < SEARCHES_PER_TICK {
            let steps = world.find_path(from, target, (height.ceil() as i32).max(1));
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

        path.steps.get(path.at).map_or([goal, pos][mixed as usize], middle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::blocks::BlockState;
    use crate::version::current;
    use crate::world::Dimension;
    use crate::world::chunk::Chunk;
    use crate::world::generator::Generator;
    use crate::world::loader::ChunkLoader;
    use crate::world::storage::Storage;

    const FLOOR: i32 = 60;

    fn corridor(name: &str, floor: impl Iterator<Item = BlockPos>) -> World {
        let folder = std::env::temp_dir().join(format!("gravel-{name}-{}", std::process::id()));
        let generator = Generator::new("flat", Dimension::Overworld, 0, false);
        let loader = ChunkLoader::start(Storage::new(folder), generator, true, 1);
        let mut world = World::new(Dimension::Overworld, loader, 0);
        for pos in floor {
            if !world.is_loaded(pos) {
                world.insert(Chunk::empty(pos.chunk(), true));
            }

            world.set_block(pos, BlockState::new(blocks::STONE, 0));
        }

        world
    }

    fn passes(world: &mut World, middle: [(u16, u8); 3]) -> bool {
        let goal = BlockPos::new(12, FLOOR + 1, 5);
        for (up, (id, meta)) in middle.into_iter().enumerate() {
            world.set_block(BlockPos::new(7, FLOOR + up as i32, 5), BlockState::new(id, meta));
        }

        world.find_path(BlockPos::new(2, FLOOR + 1, 5), goal, 2).last() == Some(&goal)
    }

    #[test]
    fn mobs_find_their_way_as_they_did() {
        let mut world = corridor("paths", (0..16).map(|x| BlockPos::new(x, FLOOR, 5)));
        let (simple, oldest) = (rules().wild.simple_paths, ["b1.2_01", "b1.3_01", "b1.4_01"].contains(&current().name));
        let stone = (blocks::STONE, 0);
        assert!(passes(&mut world, [stone, (0, 0), (0, 0)]));
        assert_eq!(passes(&mut world, [stone, (blocks::FIRE, 0), (0, 0)]), simple);
        for (door, opens) in [(blocks::WOODEN_DOOR, !simple), (blocks::IRON_DOOR, false)] {
            assert_eq!(passes(&mut world, [stone, (door, 0), (door, 8)]), opens);
        }

        let through_iron = passes(&mut world, [stone, (blocks::IRON_DOOR, 4), (blocks::IRON_DOOR, 8)]);
        assert_eq!(through_iron, simple && !oldest);
        assert_eq!(passes(&mut world, [(blocks::LAVA, 0), (0, 0), (0, 0)]), oldest);
    }

    #[test]
    fn mobs_got_lost_in_the_west() {
        let lost = current().name == "b1.2_01";
        for (x, known) in [(5, true), (-5, !lost)] {
            let world = corridor("west", (0..16).map(|z| BlockPos::new(x, FLOOR, z)));
            let goal = BlockPos::new(x, FLOOR + 1, 12);
            let path = world.find_path(BlockPos::new(x, FLOOR + 1, 2), goal, 2);
            assert_eq!(path.last() == Some(&goal), known, "x {x}");
        }
    }
}
