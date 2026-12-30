use super::Game;
use crate::data::blocks::{self, BlockState};
use crate::world::position::{BlockPos, Face, SIDES, Vec3};
use crate::world::{Dimension, World};

const POWER_REACH: usize = 8;

const EXITS: [[(Face, i32); 2]; 10] = [
    [(Face::North, 0), (Face::South, 0)],
    [(Face::West, 0), (Face::East, 0)],
    [(Face::West, 0), (Face::East, 1)],
    [(Face::West, 1), (Face::East, 0)],
    [(Face::North, 1), (Face::South, 0)],
    [(Face::North, 0), (Face::South, 1)],
    [(Face::South, 0), (Face::East, 0)],
    [(Face::South, 0), (Face::West, 0)],
    [(Face::North, 0), (Face::West, 0)],
    [(Face::North, 0), (Face::East, 0)],
];

pub fn shape(state: BlockState) -> u8 {
    match state.id() {
        blocks::RAIL => state.meta().min(9),
        _ => (state.meta() & 7).min(5),
    }
}

pub fn exits(state: BlockState) -> [(Face, i32); 2] {
    EXITS[shape(state) as usize]
}

pub fn edge(pos: BlockPos, (face, rise): (Face, i32)) -> Vec3 {
    let (x, _, z) = face.offset();

    pos.corner() + Vec3::new(0.5 + x as f64 / 2.0, 0.0625 + rise as f64, 0.5 + z as f64 / 2.0)
}

fn joined(faces: &[Face], powered: bool, straight: bool, fallback: u8) -> u8 {
    let has = |face: Face| faces.contains(&face);
    let (along_z, along_x) = (has(Face::North) || has(Face::South), has(Face::West) || has(Face::East));
    if !along_z && !along_x {
        return fallback;
    }

    if straight || !along_x || !along_z {
        return along_x as u8 & !(along_z && straight) as u8;
    }

    let order: [u8; 4] = match powered {
        true => [6, 7, 9, 8],
        false => [8, 9, 7, 6],
    };
    let fits = |shape: &u8| EXITS[*shape as usize].iter().all(|(face, _)| has(*face));

    order.into_iter().find(fits).unwrap_or(fallback)
}

impl World {
    pub fn rail_beside(&self, pos: BlockPos, side: Face) -> Option<BlockPos> {
        let next = pos.side(side);

        [next, next.up(), next.down()].into_iter().find(|spot| self.block(*spot).is_rail())
    }

    fn rail_links(&self, pos: BlockPos) -> Vec<Face> {
        let exits = exits(self.block(pos));
        let linked = exits.into_iter().map(|(face, _)| face).filter(|face| {
            let next = self.rail_beside(pos, *face);
            next.is_some_and(|next| self.leads_back(next, *face))
        });

        linked.collect()
    }

    fn leads_back(&self, rail: BlockPos, from: Face) -> bool {
        exits(self.block(rail)).iter().any(|(face, _)| *face == from.opposite())
    }

    fn rail_accepts(&self, rail: BlockPos, from: Face) -> bool {
        self.leads_back(rail, from) || self.rail_links(rail).len() < 2
    }

    fn sloped(&self, pos: BlockPos, flat: u8) -> u8 {
        let above = |face: Face| self.block(pos.side(face).up()).is_rail();
        match flat {
            0 if above(Face::North) => 4,
            0 if above(Face::South) => 5,
            1 if above(Face::East) => 2,
            1 if above(Face::West) => 3,
            _ => flat,
        }
    }

    pub fn rail_state(&self, pos: BlockPos, state: BlockState) -> BlockState {
        let open = |face: &Face| self.rail_beside(pos, *face).is_some_and(|rail| self.rail_accepts(rail, *face));
        let faces: Vec<Face> = SIDES.into_iter().filter(open).collect();

        self.shaped(pos, state, &faces)
    }

    fn shaped(&self, pos: BlockPos, state: BlockState, faces: &[Face]) -> BlockState {
        let straight = state.id() != blocks::RAIL;
        let flat = joined(faces, !straight && self.is_powered(pos), straight, shape(state));
        let next = self.sloped(pos, flat);

        state.with_meta(next | [0, state.meta() & 8][straight as usize])
    }

    fn golden_reach(&self, pos: BlockPos, block: u16) -> bool {
        let starts = exits(self.block(pos)).map(|(face, _)| face);

        starts.into_iter().any(|face| self.power_along(pos, face, block))
    }

    fn power_along(&self, start: BlockPos, mut heading: Face, block: u16) -> bool {
        let mut spot = start;
        for _ in 0..POWER_REACH {
            let Some(next) = self.rail_beside(spot, heading).filter(|next| self.block(*next).id() == block) else {
                return false;
            };

            if self.is_powered(next) {
                return true;
            }

            let onward = exits(self.block(next)).into_iter().find(|(face, _)| *face != heading.opposite());
            heading = onward.map_or(heading, |(face, _)| face);
            spot = next;
        }

        false
    }
}

impl Game {
    pub fn join_rails(&mut self, dimension: Dimension, pos: BlockPos) {
        let world = self.world(dimension);
        let next = world.rail_state(pos, world.block(pos));
        self.set_quietly(dimension, pos, next);
        for (face, _) in exits(next) {
            let world = self.world(dimension);
            let Some(rail) = world.rail_beside(pos, face) else {
                continue;
            };

            let mut faces = world.rail_links(rail);
            if !faces.contains(&face.opposite()) {
                faces.push(face.opposite());
            }

            let reshaped = world.shaped(rail, world.block(rail), &faces);
            self.set_quietly(dimension, rail, reshaped);
        }
    }

    pub fn power_rail(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        let world = self.world(dimension);
        if state.id() == blocks::RAIL {
            let crossing = SIDES.iter().filter(|side| world.rail_beside(pos, **side).is_some()).count() == 3;
            if crossing {
                let next = world.rail_state(pos, state);
                self.set_quietly(dimension, pos, next);
            }

            return;
        }

        let powered = world.is_powered(pos) || world.golden_reach(pos, state.id());
        let next = state.with_meta(state.meta() & 7 | (powered as u8) << 3);
        if !self.set_quietly(dimension, pos, next) {
            return;
        }

        for (face, _) in exits(state) {
            let beside = self.world(dimension).rail_beside(pos, face);
            let same = beside.filter(|rail| self.world(dimension).block(*rail).id() == state.id());
            if let Some(rail) = same {
                self.power_rail(dimension, rail, self.world(dimension).block(rail));
            }
        }
    }

    pub fn press_rail(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        let area = crate::world::aabb::Aabb::block(pos).grown(-0.2, 0.0, -0.2);
        let pressed = self.entities.values().any(|entity| {
            let is_cart = matches!(entity.kind, super::entity::EntityKind::Cart(_));
            is_cart && entity.body.dimension == dimension && entity.body.aabb().intersects(&area)
        });
        if pressed {
            self.world_mut(dimension).schedule(pos, state.id(), 20);
        }

        let next = state.with_meta(state.meta() & 7 | (pressed as u8) << 3);
        if self.set_quietly(dimension, pos, next) {
            self.power_changed(dimension, pos);
        }

        self.containers_changed(dimension, pos);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rails_bend_towards_their_neighbours() {
        assert_eq!(joined(&[], false, false, 0), 0);
        assert_eq!(joined(&[Face::North], false, false, 1), 0);
        assert_eq!(joined(&[Face::East, Face::West], false, false, 0), 1);
        assert_eq!(joined(&[Face::South, Face::East], false, false, 0), 6);
        assert_eq!(joined(&[Face::North, Face::West], false, false, 0), 8);
        assert_eq!(joined(&[Face::North, Face::South, Face::East], true, false, 0), 6);
        assert_eq!(joined(&[Face::North, Face::South, Face::East], false, false, 0), 9);
        assert_eq!(joined(&[Face::East], false, true, 0), 1);
        assert_eq!(joined(&[Face::East, Face::North], false, true, 0), 0);
    }
}
