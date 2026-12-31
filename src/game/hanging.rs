use super::Game;
use super::entity::{Entity, EntityKind};
use super::plugins::wire::Spot;
use crate::data::items;
use crate::item::{ItemStack, Slot};
use crate::refused;
use crate::version::rules;
use crate::world::position::{BlockPos, Face, Vec3};
use crate::world::{Dimension, World};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hung {
    pub pos: BlockPos,
    pub face: Face,
}

pub const ARTS: [(&str, i32, i32); 26] = [
    ("Kebab", 1, 1),
    ("Aztec", 1, 1),
    ("Alban", 1, 1),
    ("Aztec2", 1, 1),
    ("Bomb", 1, 1),
    ("Plant", 1, 1),
    ("Wasteland", 1, 1),
    ("Pool", 2, 1),
    ("Courbet", 2, 1),
    ("Sea", 2, 1),
    ("Sunset", 2, 1),
    ("Creebet", 2, 1),
    ("Wanderer", 1, 2),
    ("Graham", 1, 2),
    ("Match", 2, 2),
    ("Bust", 2, 2),
    ("Stage", 2, 2),
    ("Void", 2, 2),
    ("SkullAndRoses", 2, 2),
    ("Wither", 2, 2),
    ("Fighters", 4, 2),
    ("Pointer", 4, 4),
    ("Pigscene", 4, 4),
    ("BurningSkull", 4, 4),
    ("Skeleton", 4, 3),
    ("DonkeyKong", 4, 3),
];

impl Hung {
    pub fn spot(&self) -> Vec3 {
        let (x, _, z) = self.face.offset();

        self.pos.center() + Vec3::new(x as f64 * -0.46, -0.25, z as f64 * -0.46)
    }

    fn cells(&self, width: i32, height: i32) -> Vec<BlockPos> {
        let (x, _, z) = self.face.clockwise().opposite().offset();
        let across = -(width - 1) / 2..=width / 2;

        across
            .flat_map(|side| (-(height - 1) / 2..=height / 2).map(move |up| (side, up)))
            .map(|(side, up)| self.pos.offset(x * side, up, z * side))
            .collect()
    }

    fn is_held(&self, world: &World, size: (i32, i32)) -> bool {
        let holds = |pos: &BlockPos| {
            let behind = world.block(pos.side(self.face.opposite()));
            behind.blocks_movement() && !world.block(*pos).blocks_movement()
        };

        self.cells(size.0, size.1).iter().all(holds)
    }
}

fn hung_cells(entity: &Entity) -> Option<(Face, Vec<BlockPos>)> {
    match &entity.kind {
        EntityKind::Frame { hung, .. } => Some((hung.face, hung.cells(1, 1))),
        EntityKind::Painting { hung, art } => Some((hung.face, hung.cells(ARTS[*art].1, ARTS[*art].2))),
        _ => None,
    }
}

pub fn old_direction(facing: u8) -> u8 {
    [2, 1, 0, 3][facing as usize & 3]
}

impl Game {
    fn hangs_free(&self, dimension: Dimension, hung: &Hung, size: (i32, i32)) -> bool {
        let wanted = hung.cells(size.0, size.1);
        let near = self.entities.values().filter(|entity| entity.body.dimension == dimension && !entity.body.removed);
        let mut taken = near.filter_map(hung_cells);
        let overlaps = taken.any(|(face, cells)| face == hung.face && cells.iter().any(|cell| wanted.contains(cell)));

        !overlaps && hung.is_held(self.world(dimension), size)
    }

    pub fn hang(&mut self, id: i32, pos: BlockPos, face: Face, item: i16) -> bool {
        let dimension = self.players[&id].body.dimension;
        if !face.is_horizontal() {
            return false;
        }

        let hung = Hung { pos, face };
        let kind = match item {
            items::ITEM_FRAME => self.hangs_free(dimension, &hung, (1, 1)).then_some(EntityKind::Frame {
                hung,
                item: None,
                turn: 0,
            }),
            _ => self.pick_art(dimension, &hung).map(|art| EntityKind::Painting { hung, art }),
        };
        let Some(kind) = kind else {
            return false;
        };

        let made = self.spawn_hung(dimension, hung, kind);
        let wall = Spot(dimension, pos.side(face.opposite()));
        let refused = refused!(self, "hang", made, id, wall, face.index() as i32);
        self.entities.get_mut(&made).unwrap().body.removed |= refused;

        !refused
    }

    pub fn spawn_hung(&mut self, dimension: Dimension, hung: Hung, kind: EntityKind) -> i32 {
        let id = self.spawn(dimension, hung.spot(), Vec3::ZERO, kind);
        let body = &mut self.entities.get_mut(&id).unwrap().body;
        body.yaw = hung.face.horizontal_index() as f32 * 90.0;
        body.push_motion = false;

        id
    }

    fn pick_art(&mut self, dimension: Dimension, hung: &Hung) -> Option<usize> {
        let fits = |art: &usize| self.hangs_free(dimension, hung, (ARTS[*art].1, ARTS[*art].2));
        let fitting: Vec<usize> = (0..ARTS.len()).filter(fits).collect();
        let picked = self.random.below(fitting.len() as i32) as usize;

        fitting.get(picked).copied()
    }

    pub fn tick_hung(&mut self, id: i32) {
        let entity = &self.entities[&id];
        if (entity.body.age + id as i64) % 20 != 0 {
            return;
        }

        let dimension = entity.body.dimension;
        let world = self.world(dimension);
        let held = match &entity.kind {
            EntityKind::Frame { hung, .. } => hung.is_held(world, (1, 1)),
            EntityKind::Painting { hung, art } => hung.is_held(world, (ARTS[*art].1, ARTS[*art].2)),
            EntityKind::Knot { pos } => world.block(*pos).is_fence(),
            _ => true,
        };
        if !held {
            self.break_hung(id, false, "PHYSICS", None);
        }
    }

    pub fn break_hung(&mut self, id: i32, creative: bool, cause: &str, by: Option<i32>) {
        let hangs = hung_cells(&self.entities[&id]).is_some();
        if hangs && refused!(self, "unhang", id, cause, by) {
            return;
        }

        let entity = self.entities.get_mut(&id).unwrap();
        entity.body.removed = true;
        let (dimension, pos) = (entity.body.dimension, entity.body.block());
        let (item, inside) = match &mut entity.kind {
            EntityKind::Frame { item, .. } => (items::ITEM_FRAME, item.take()),
            EntityKind::Painting { .. } => (items::PAINTING, None),
            _ => return self.free_leashed(id),
        };
        let shell = (!creative).then(|| ItemStack::new(item, 1, 0));
        self.sound(dimension, pos.center(), "dig.cloth", 1.0, 1.0);
        if self.level.rule("doEntityDrops") {
            shell.into_iter().chain(inside).for_each(|stack| self.scatter_item(dimension, pos, stack));
        }
    }

    pub fn strike_frame(&mut self, id: i32, creative: bool, cause: &str, by: Option<i32>) {
        let entity = self.entities.get_mut(&id).unwrap();
        let (dimension, pos) = (entity.body.dimension, entity.body.block());
        let inside: Slot = match &mut entity.kind {
            EntityKind::Frame { item, .. } => item.take(),
            _ => None,
        };
        let Some(stack) = inside else {
            return self.break_hung(id, creative, cause, by);
        };

        self.frame_changed(id);
        if !creative {
            self.scatter_item(dimension, pos, stack);
        }
    }

    pub fn use_frame(&mut self, id: i32, target: i32) {
        let held = self.players[&id].inventory.held_item().clone();
        let entity = self.entities.get_mut(&target).unwrap();
        let EntityKind::Frame { item, turn, .. } = &mut entity.kind else {
            return;
        };

        if item.is_some() {
            *turn = (*turn + 1 + rules().hooks_saved_in_wall as u8) % 8;
            return self.frame_changed(target);
        }

        let Some(held) = held else {
            return;
        };

        *item = Some(held.with_count(1));
        *turn = 0;
        self.players.get_mut(&id).unwrap().use_up_held();
        self.frame_changed(target);
    }

    fn frame_changed(&mut self, id: i32) {
        let entity = &self.entities[&id];
        if let EntityKind::Frame { hung, .. } = entity.kind {
            self.containers_changed(entity.body.dimension, hung.pos.side(hung.face.opposite()));
        }
    }

    pub fn frame_signal(&self, dimension: Dimension, wall: BlockPos) -> Option<u8> {
        self.entities.values().find_map(|entity| match &entity.kind {
            EntityKind::Frame { hung, item, turn } if entity.body.dimension == dimension => {
                let hangs_here = hung.pos.side(hung.face.opposite()) == wall;
                hangs_here.then_some([0, turn % 8 + 1][item.is_some() as usize])
            }
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn big_paintings_cover_the_right_cells() {
        let hung = Hung {
            pos: BlockPos::new(0, 10, 0),
            face: Face::South,
        };
        assert_eq!(hung.cells(1, 1), vec![BlockPos::new(0, 10, 0)]);
        assert_eq!(hung.cells(2, 1).len(), 2);
        let big = hung.cells(4, 3);
        assert_eq!(big.len(), 12);
        assert!(big.iter().all(|cell| cell.z == 0 && (9..=11).contains(&cell.y)));
        assert!(big.contains(&BlockPos::new(2, 11, 0)) && big.contains(&BlockPos::new(-1, 9, 0)));
    }
}
