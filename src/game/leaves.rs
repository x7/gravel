use super::Game;
use super::plugins::wire::Spot;
use crate::data::blocks::BlockState;
use crate::refused;
use crate::version::rules;
use crate::world::position::{BlockPos, FACES, Face};
use crate::world::{Dimension, World};

const HOLDS: [Face; 6] = [Face::Down, Face::Up, Face::West, Face::East, Face::North, Face::South];
const ARM: i32 = 3;
const LOG_REACH: i32 = 4;
const LEAF_REACH: i32 = 1;

struct Canopy<'a> {
    world: &'a mut World,
    rewritten: bool,
}

impl Canopy<'_> {
    fn rewrites_around(&mut self, pos: BlockPos) -> bool {
        for spot in leaves_around(self.world, pos, ARM) {
            self.finds_log(spot, ARM, None);
        }

        self.rewritten
    }

    fn finds_log(&mut self, pos: BlockPos, steps: i32, back: Option<Face>) -> bool {
        let mut ways = (1..).zip(HOLDS).filter(|(_, face)| back != Some(*face));
        let Some((side, _)) = ways.find(|(_, face)| self.leads_to_log(pos.side(*face), steps, *face)) else {
            return false;
        };

        let held = self.world.block(pos).with_meta(side);
        self.rewritten |= self.world.set_block(pos, held);

        true
    }

    fn leads_to_log(&mut self, next: BlockPos, steps: i32, face: Face) -> bool {
        let state = self.world.block(next);

        state.is_log() || steps > 1 && state.is_leaves() && self.finds_log(next, steps - 1, Some(face.opposite()))
    }
}

fn leaves_around(world: &World, pos: BlockPos, reach: i32) -> Vec<BlockPos> {
    let span = -reach..=reach;
    let columns = span.clone().flat_map(|x| span.clone().map(move |y| (x, y)));

    columns
        .flat_map(|(x, y)| span.clone().map(move |z| pos.offset(x, y, z)))
        .filter(|spot| world.block(*spot).is_leaves())
        .collect()
}

impl Game {
    pub fn leaf_tick(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        if !rules().primal.leaves_rot {
            return;
        }

        let Some(mark) = rules().leaf_mark else {
            if state.meta() == 0 && !self.leans_on_log(dimension, pos) {
                self.rot(dimension, pos);
            }

            return;
        };

        if !mark.is_on(state.meta()) {
            return;
        }

        match self.log_in_reach(dimension, pos) {
            Some(true) => {
                self.set_quietly(dimension, pos, state.with_meta(mark.without(state.meta())));
            }
            Some(false) => self.rot(dimension, pos),
            None => {}
        }
    }

    pub fn alert_leaves(&mut self, dimension: Dimension, pos: BlockPos, lost: BlockState) {
        let Some(mark) = rules().leaf_mark else {
            return;
        };
        let reach = match lost {
            _ if lost.is_log() => LOG_REACH,
            _ if lost.is_leaves() => LEAF_REACH,
            _ => return,
        };

        for spot in leaves_around(self.world(dimension), pos, reach) {
            let state = self.world(dimension).block(spot);
            self.set_quietly(dimension, spot, state.with_meta(mark.with(state.meta())));
        }
    }

    pub fn leaf_lets_go(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        if rules().leaf_mark.is_none() {
            self.set_quietly(dimension, pos, state.with_meta(0));
        }
    }

    fn leans_on_log(&mut self, dimension: Dimension, pos: BlockPos) -> bool {
        let mut canopy = Canopy {
            world: self.world_mut(dimension),
            rewritten: false,
        };

        canopy.finds_log(pos, ARM, None) || canopy.rewrites_around(pos)
    }

    fn log_in_reach(&self, dimension: Dimension, pos: BlockPos) -> Option<bool> {
        let world = self.world(dimension);
        let mut seen = vec![pos];
        let mut edge = vec![pos];
        for _ in 0..LOG_REACH {
            let around: Vec<BlockPos> = edge.iter().flat_map(|pos| FACES.map(|face| pos.side(face))).collect();
            if around.iter().any(|pos| !world.is_loaded(*pos)) {
                return None;
            }

            if around.iter().any(|pos| world.block(*pos).is_log()) {
                return Some(true);
            }

            edge = around.into_iter().filter(|pos| world.block(*pos).is_leaves() && !seen.contains(pos)).collect();
            edge.sort();
            edge.dedup();
            seen.extend(&edge);
        }

        Some(false)
    }

    fn rot(&mut self, dimension: Dimension, pos: BlockPos) {
        if refused!(self, "decay", Spot(dimension, pos)) {
            return;
        }

        let state = self.world(dimension).block(pos);
        let loot = super::drops::drops(state, &super::drops::Tool::NONE, &mut self.random);
        self.change_block(dimension, pos, BlockState::AIR);
        loot.into_iter().for_each(|stack| self.scatter_item(dimension, pos, stack));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::blocks;
    use crate::game::paths::tests::corridor;

    const TWIG: BlockPos = BlockPos::new(8, 64, 8);

    fn canopy(name: &str, log: [i32; 3], leaves: &[[i32; 3]]) -> World {
        let mut world = corridor(name, std::iter::once(BlockPos::new(8, 1, 8)));
        world.set_block(TWIG.offset(log[0], log[1], log[2]), BlockState::new(blocks::LOG, 0));
        for [x, y, z] in leaves {
            world.set_block(TWIG.offset(*x, *y, *z), BlockState::new(blocks::LEAVES, 9));
        }

        world.set_block(TWIG, BlockState::new(blocks::LEAVES, 0));

        world
    }

    fn sides(world: &World, leaves: &[[i32; 3]]) -> Vec<u8> {
        leaves.iter().map(|[x, y, z]| world.block(TWIG.offset(*x, *y, *z)).meta()).collect()
    }

    fn scan(world: &mut World) -> bool {
        let mut canopy = Canopy {
            world,
            rewritten: false,
        };

        canopy.finds_log(TWIG, ARM, None) || canopy.rewrites_around(TWIG)
    }

    #[test]
    fn leaves_remember_the_side_the_original_wrote() {
        let corners = [
            ([1, 0, 0], [0, 1, 0], [0, 0, -2], [3, 1, 1]),
            ([1, 0, 0], [0, -1, 0], [0, 0, -2], [1, 2, 3]),
            ([-1, 0, 0], [0, 0, 1], [0, -2, 0], [4, 3, 5]),
            ([0, -1, 0], [0, 0, 1], [-2, 0, 0], [2, 1, 5]),
        ];
        for (one, two, log, wanted) in corners {
            let add = |a: [i32; 3], b: [i32; 3]| [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
            let leaves = [add(log, one), add(log, two), add(add(log, one), two)];
            let mut world = canopy("corner", log, &leaves);
            assert!(scan(&mut world));
            assert_eq!(sides(&world, &leaves), wanted);
            assert!(scan(&mut world), "marks around a corner are rewritten every time");
        }
    }

    #[test]
    fn a_lone_leaf_waits_once_for_its_neighbours() {
        let leaves = [[-3, 1, 0]];
        let mut world = canopy("lone", [-3, 0, 0], &leaves);
        assert!(scan(&mut world));
        assert_eq!(sides(&world, &leaves), [1]);
        assert!(!scan(&mut world));
    }
}
