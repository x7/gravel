use super::position::{BlockPos, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

const EDGE: f64 = 1.0e-7;

impl Aabb {
    pub fn new(min: Vec3, max: Vec3) -> Self {
        Aabb { min, max }
    }

    pub fn standing(feet: Vec3, width: f64, height: f64) -> Self {
        let half = width / 2.0;

        Aabb {
            min: Vec3::new(feet.x - half, feet.y, feet.z - half),
            max: Vec3::new(feet.x + half, feet.y + height, feet.z + half),
        }
    }

    pub fn in_block(pos: BlockPos, shape: &[f64; 6]) -> Self {
        let corner = pos.corner();

        Aabb {
            min: corner + Vec3::new(shape[0], shape[1], shape[2]),
            max: corner + Vec3::new(shape[3], shape[4], shape[5]),
        }
    }

    pub fn block(pos: BlockPos) -> Self {
        Aabb::in_block(pos, &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0])
    }

    pub fn moved(self, by: Vec3) -> Self {
        Aabb::new(self.min + by, self.max + by)
    }

    pub fn grown(self, x: f64, y: f64, z: f64) -> Self {
        let by = Vec3::new(x, y, z);

        Aabb::new(self.min - by, self.max + by)
    }

    pub fn stretched(self, by: Vec3) -> Self {
        let low = Vec3::new(by.x.min(0.0), by.y.min(0.0), by.z.min(0.0));
        let high = Vec3::new(by.x.max(0.0), by.y.max(0.0), by.z.max(0.0));

        Aabb::new(self.min + low, self.max + high)
    }

    pub fn intersects(&self, other: &Aabb) -> bool {
        self.min.x < other.max.x
            && self.max.x > other.min.x
            && self.min.y < other.max.y
            && self.max.y > other.min.y
            && self.min.z < other.max.z
            && self.max.z > other.min.z
    }

    pub fn blocks(&self) -> impl Iterator<Item = BlockPos> + use<> {
        let low = BlockPos::containing(self.min);
        let high = BlockPos::containing(self.max - Vec3::new(EDGE, EDGE, EDGE));
        let columns = (low.x..=high.x).flat_map(move |x| (low.z..=high.z).map(move |z| (x, z)));

        columns.flat_map(move |(x, z)| (low.y..=high.y).map(move |y| BlockPos::new(x, y, z)))
    }

    pub fn clip_x(&self, moving: &Aabb, by: f64) -> f64 {
        if moving.max.y <= self.min.y || moving.min.y >= self.max.y {
            return by;
        }

        if moving.max.z <= self.min.z || moving.min.z >= self.max.z {
            return by;
        }

        clip(self.min.x, self.max.x, moving.min.x, moving.max.x, by)
    }

    pub fn clip_y(&self, moving: &Aabb, by: f64) -> f64 {
        if moving.max.x <= self.min.x || moving.min.x >= self.max.x {
            return by;
        }

        if moving.max.z <= self.min.z || moving.min.z >= self.max.z {
            return by;
        }

        clip(self.min.y, self.max.y, moving.min.y, moving.max.y, by)
    }

    pub fn clip_z(&self, moving: &Aabb, by: f64) -> f64 {
        if moving.max.x <= self.min.x || moving.min.x >= self.max.x {
            return by;
        }

        if moving.max.y <= self.min.y || moving.min.y >= self.max.y {
            return by;
        }

        clip(self.min.z, self.max.z, moving.min.z, moving.max.z, by)
    }

    pub fn hit_by_ray(&self, from: Vec3, to: Vec3) -> Option<(f64, usize, bool)> {
        let direction = to - from;
        let axes = [
            (from.x, direction.x, self.min.x, self.max.x),
            (from.y, direction.y, self.min.y, self.max.y),
            (from.z, direction.z, self.min.z, self.max.z),
        ];
        let (mut near, mut far, mut hit) = (0.0f64, 1.0f64, (1, true));
        for (axis, (start, delta, low, high)) in axes.into_iter().enumerate() {
            if delta.abs() < 1.0e-12 && (start < low || start > high) {
                return None;
            }

            if delta.abs() < 1.0e-12 {
                continue;
            }

            let (first, second) = ((low - start) / delta, (high - start) / delta);
            if first.min(second) > near {
                near = first.min(second);
                hit = (axis, delta < 0.0);
            }

            far = far.min(first.max(second));
        }

        (near <= far).then_some((near, hit.0, hit.1))
    }
}

fn clip(low: f64, high: f64, moving_low: f64, moving_high: f64, by: f64) -> f64 {
    if by > 0.0 && moving_high <= low + EDGE {
        return by.min(low - moving_high).max(0.0);
    }

    if by < 0.0 && moving_low >= high - EDGE {
        return by.max(high - moving_low).min(0.0);
    }

    by
}
