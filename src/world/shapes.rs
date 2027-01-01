use super::World;
use super::aabb::Aabb;
use super::position::{BlockPos, Face, Vec3};
use crate::data::blocks::{self, BlockState};
use crate::version::rules;

type Shape = [f64; 6];

const DOOR: f64 = 0.1875;

pub struct RayHit {
    pub pos: BlockPos,
    pub face: Face,
    pub spot: Vec3,
}

fn side_slab(face: Face, depth: f64) -> Shape {
    match face {
        Face::Down => [0.0, 0.0, 0.0, 1.0, depth, 1.0],
        Face::Up => [0.0, 1.0 - depth, 0.0, 1.0, 1.0, 1.0],
        Face::North => [0.0, 0.0, 0.0, 1.0, 1.0, depth],
        Face::South => [0.0, 0.0, 1.0 - depth, 1.0, 1.0, 1.0],
        Face::West => [0.0, 0.0, 0.0, depth, 1.0, 1.0],
        Face::East => [1.0 - depth, 0.0, 0.0, 1.0, 1.0, 1.0],
    }
}

fn overlap(first: Shape, second: Shape) -> Shape {
    std::array::from_fn(|idx| match idx < 3 {
        true => first[idx].max(second[idx]),
        false => first[idx].min(second[idx]),
    })
}

pub fn stairs_facing(state: BlockState) -> Face {
    [Face::East, Face::West, Face::South, Face::North][state.meta() as usize & 3]
}

pub fn door_halves(facing: u8, hinge: bool) -> [u8; 2] {
    let upper = 8 | hinge as u8;
    match (rules().olden.mirrored_doors_stand_open, hinge) {
        (false, _) => [facing, upper],
        (true, false) => [facing, facing | 8],
        (true, true) => [(facing + 3) & 3 | 4, (facing + 3) & 3 | 12],
    }
}

fn door_shape(lower: u8, upper: u8) -> Shape {
    let closed = [Face::West, Face::North, Face::East, Face::South][lower as usize & 3];
    if lower & 4 == 0 {
        return side_slab(closed, DOOR);
    }

    let hinge = upper & 1 != 0 && !rules().olden.mirrored_doors_stand_open;
    let open = match hinge {
        false => closed.clockwise(),
        _ => closed.clockwise().opposite(),
    };

    side_slab(open, DOOR)
}

impl World {
    fn connects(&self, pos: BlockPos, face: Face, state: BlockState) -> bool {
        let beside = self.block(pos.side(face));
        if state.is_pane() {
            let glass = matches!(beside.id(), blocks::GLASS | blocks::STAINED_GLASS);
            return beside.is_pane() || beside.is_cube() || glass;
        }

        if state.id() == blocks::COBBLESTONE_WALL {
            return beside.id() == state.id() || beside.is_fence_gate() || beside.is_cube();
        }

        let nether = |state: BlockState| state.id() == blocks::NETHER_BRICK_FENCE;
        let same_kind = beside.is_fence() && nether(beside) == nether(state);

        same_kind || beside.is_fence_gate() || beside.is_cube()
    }

    fn post_shapes(&self, pos: BlockPos, state: BlockState, half: f64, height: f64, out: &mut Vec<Shape>) {
        let sides = [Face::North, Face::South, Face::West, Face::East].map(|face| self.connects(pos, face, state));
        let (low, high) = (0.5 - half, 0.5 + half);
        let reach = |connected: bool, edge: f64, middle: f64| match connected {
            true => edge,
            false => middle,
        };
        let along_z = [
            low,
            0.0,
            reach(sides[0], 0.0, low),
            high,
            height,
            reach(sides[1], 1.0, high),
        ];
        let along_x = [
            reach(sides[2], 0.0, low),
            0.0,
            low,
            reach(sides[3], 1.0, high),
            height,
            high,
        ];
        if state.is_pane() && !sides.contains(&true) {
            out.push([low, 0.0, 0.0, high, height, 1.0]);
            out.push([0.0, 0.0, low, 1.0, height, high]);
            return;
        }

        if state.id() == blocks::COBBLESTONE_WALL {
            out.push([along_x[0], 0.0, along_z[2], along_x[3], height, along_z[5]]);
            return;
        }

        out.push(along_z);
        out.push(along_x);
    }

    fn stairs_shapes(&self, pos: BlockPos, state: BlockState, out: &mut Vec<Shape>) {
        let (facing, flipped) = (stairs_facing(state), state.meta() & 4);
        let (base, step) = match flipped {
            0 => (side_slab(Face::Down, 0.5), side_slab(Face::Up, 0.5)),
            _ => (side_slab(Face::Up, 0.5), side_slab(Face::Down, 0.5)),
        };
        let turned = |beside: BlockPos| {
            let other = self.block(beside);
            let facing_other = stairs_facing(other);
            let crosses = facing_other != facing && facing_other != facing.opposite();
            (other.is_stairs() && other.meta() & 4 == flipped && crosses).then_some(facing_other)
        };
        let is_twin = |beside: BlockPos| {
            let other = self.block(beside);
            other.is_stairs() && other.meta() & 7 == state.meta() & 7
        };
        let back = overlap(step, side_slab(facing, 0.5));
        out.push(base);

        let outer = turned(pos.side(facing)).filter(|other| !is_twin(pos.side(other.opposite())));
        if let Some(other) = outer {
            out.push(overlap(back, side_slab(other, 0.5)));
            return;
        }

        out.push(back);
        let inner = turned(pos.side(facing.opposite())).filter(|other| !is_twin(pos.side(*other)));
        if let Some(other) = inner {
            let front = overlap(step, side_slab(facing.opposite(), 0.5));
            out.push(overlap(front, side_slab(other, 0.5)));
        }
    }

    fn door_metas(&self, pos: BlockPos, state: BlockState) -> (u8, u8) {
        match state.meta() & 8 {
            0 => (state.meta(), self.block(pos.up()).meta()),
            _ => (self.block(pos.down()).meta(), state.meta()),
        }
    }

    pub fn door_stands_open(&self, pos: BlockPos, state: BlockState) -> bool {
        self.door_metas(pos, state).0 & 4 != 0
    }

    pub fn shapes(&self, pos: BlockPos, out: &mut Vec<Shape>) {
        let state = self.block(pos);
        if state.is_air() {
            return;
        }

        if state.id() == blocks::SNOW_LAYER && rules().bare.snow_bears_nothing {
            return;
        }

        if state.id() == blocks::PISTON_EXTENSION {
            return out.push([0.0, 0.0, 0.0, 1.0, 1.0, 1.0]);
        }

        if state.is_fence() && rules().olden.early_fences {
            return out.push([0.0, 0.0, 0.0, 1.0, 1.5, 1.0]);
        }

        if state.is_fence() {
            return self.post_shapes(pos, state, 0.125, 1.5, out);
        }

        if state.is_pane() {
            return self.post_shapes(pos, state, 0.0625, 1.0, out);
        }

        if state.id() == blocks::COBBLESTONE_WALL {
            return self.post_shapes(pos, state, 0.25, 1.5, out);
        }

        if state.is_stairs() {
            return self.stairs_shapes(pos, state, out);
        }

        if state.is_door() {
            let (lower, upper) = self.door_metas(pos, state);
            return out.push(door_shape(lower, upper));
        }

        let shapes = &state.info().shapes;
        let shape = shapes.get(state.meta() as usize).or(shapes.first().filter(|_| shapes.len() == 1));
        out.extend(shape.into_iter().flatten());
    }

    pub fn collisions(&self, area: &Aabb) -> Vec<Aabb> {
        let (mut ret, mut shapes) = (Vec::new(), Vec::new());
        let reach = Aabb::new(area.min.raised(-0.5), area.max);
        for pos in reach.blocks() {
            shapes.clear();
            self.shapes(pos, &mut shapes);
            ret.extend(shapes.iter().map(|shape| Aabb::in_block(pos, shape)));
        }

        ret.retain(|shape| shape.intersects(area));

        ret
    }

    pub fn is_free(&self, area: &Aabb) -> bool {
        self.collisions(area).is_empty()
    }

    pub fn slide(&self, moving: Aabb, by: Vec3) -> Vec3 {
        let obstacles = self.collisions(&moving.stretched(by));
        let y = obstacles.iter().fold(by.y, |left, obstacle| obstacle.clip_y(&moving, left));
        let moving = moving.moved(Vec3::new(0.0, y, 0.0));
        let x = obstacles.iter().fold(by.x, |left, obstacle| obstacle.clip_x(&moving, left));
        let moving = moving.moved(Vec3::new(x, 0.0, 0.0));
        let z = obstacles.iter().fold(by.z, |left, obstacle| obstacle.clip_z(&moving, left));

        Vec3::new(x, y, z)
    }

    pub fn slide_with_steps(&self, moving: Aabb, by: Vec3, step: f64) -> Vec3 {
        let flat = self.slide(moving, by);
        if flat.x == by.x && flat.z == by.z {
            return flat;
        }

        let lift = self.slide(moving, Vec3::new(0.0, step, 0.0));
        let raised = moving.moved(lift);
        let across = self.slide(raised, Vec3::new(by.x, 0.0, by.z));
        let drop = self.slide(raised.moved(across), Vec3::new(0.0, -lift.y, 0.0));
        if across.x * across.x + across.z * across.z <= flat.x * flat.x + flat.z * flat.z {
            return flat;
        }

        Vec3::new(across.x, lift.y + drop.y, across.z)
    }

    fn ray_through(&self, pos: BlockPos, from: Vec3, to: Vec3, shapes: &mut Vec<Shape>) -> Option<RayHit> {
        shapes.clear();
        self.shapes(pos, shapes);
        let hits = shapes.iter().filter_map(|shape| Aabb::in_block(pos, shape).hit_by_ray(from, to));
        let (time, axis, positive) = hits.min_by(|first, second| first.0.total_cmp(&second.0))?;
        let faces = [
            [Face::West, Face::East],
            [Face::Down, Face::Up],
            [Face::North, Face::South],
        ];
        let spot = from + (to - from) * time;

        Some(RayHit {
            pos,
            face: faces[axis][positive as usize],
            spot,
        })
    }

    pub fn raycast(&self, from: Vec3, to: Vec3) -> Option<RayHit> {
        let mut shapes = Vec::new();

        walk_ray(from, to, |pos| self.ray_through(pos, from, to, &mut shapes))
    }

    pub fn raycast_liquid(&self, from: Vec3, to: Vec3) -> Option<RayHit> {
        let mut shapes = Vec::new();

        walk_ray(from, to, |pos| {
            let state = self.block(pos);
            if state.is_liquid() && state.meta() == 0 {
                return Some(RayHit {
                    pos,
                    face: Face::Up,
                    spot: pos.center(),
                });
            }

            self.ray_through(pos, from, to, &mut shapes)
        })
    }

    pub fn can_see(&self, from: Vec3, to: Vec3) -> bool {
        self.raycast(from, to).is_none()
    }

    pub fn is_solid_top(&self, pos: BlockPos) -> bool {
        let state = self.block(pos);
        let flipped = (state.is_stairs() && state.meta() & 4 != 0) || (state.is_slab() && state.meta() & 8 != 0);

        state.is_sturdy()
            || flipped && !rules().olden.flipped_tops_hold_nothing
            || state == BlockState::new(blocks::SNOW_LAYER, rules().handling.deepest_snow)
            || matches!(state.id(), blocks::HOPPER | blocks::REDSTONE_BLOCK)
    }
}

pub fn walk_ray<T>(from: Vec3, to: Vec3, mut visit: impl FnMut(BlockPos) -> Option<T>) -> Option<T> {
    let direction = to - from;
    let mut pos = BlockPos::containing(from);
    let end = BlockPos::containing(to);
    let steps = (end.x - pos.x).abs() + (end.y - pos.y).abs() + (end.z - pos.z).abs();
    let start = [from.x, from.y, from.z];
    let delta = [direction.x, direction.y, direction.z];
    let mut next: [f64; 3] = std::array::from_fn(|axis| {
        let ahead = match delta[axis] > 0.0 {
            true => start[axis].floor() + 1.0 - start[axis],
            false => start[axis].floor() - start[axis],
        };
        match delta[axis] == 0.0 {
            true => f64::INFINITY,
            false => ahead / delta[axis],
        }
    });

    for _ in 0..=steps.min(512) {
        if let Some(found) = visit(pos) {
            return Some(found);
        }

        let axis = (0..3).min_by(|first, second| next[*first].total_cmp(&next[*second])).unwrap();
        let sign = delta[axis].signum() as i32;
        next[axis] += (1.0 / delta[axis]).abs();
        match axis {
            0 => pos.x += sign,
            1 => pos.y += sign,
            _ => pos.z += sign,
        }
    }

    None
}
