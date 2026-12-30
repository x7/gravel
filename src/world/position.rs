use std::ops::{Add, AddAssign, Mul, Sub};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
pub struct BlockPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChunkPos {
    pub x: i32,
    pub z: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

pub const FACES: [Face; 6] = [Face::Down, Face::Up, Face::North, Face::South, Face::West, Face::East];
pub const SIDES: [Face; 4] = [Face::North, Face::South, Face::West, Face::East];

impl Face {
    pub fn from_index(index: i32) -> Option<Face> {
        FACES.get(usize::try_from(index).ok()?).copied()
    }

    pub fn index(self) -> u8 {
        self as u8
    }

    pub fn opposite(self) -> Face {
        FACES[self as usize ^ 1]
    }

    pub fn offset(self) -> (i32, i32, i32) {
        match self {
            Face::Down => (0, -1, 0),
            Face::Up => (0, 1, 0),
            Face::North => (0, 0, -1),
            Face::South => (0, 0, 1),
            Face::West => (-1, 0, 0),
            Face::East => (1, 0, 0),
        }
    }

    pub fn from_yaw(yaw: f32) -> Face {
        match quarter(yaw) {
            0 => Face::South,
            1 => Face::West,
            2 => Face::North,
            _ => Face::East,
        }
    }

    pub fn horizontal_index(self) -> u8 {
        match self {
            Face::South => 0,
            Face::West => 1,
            Face::North => 2,
            _ => 3,
        }
    }

    pub fn is_horizontal(self) -> bool {
        !matches!(self, Face::Up | Face::Down)
    }

    pub fn clockwise(self) -> Face {
        match self {
            Face::North => Face::East,
            Face::East => Face::South,
            Face::South => Face::West,
            Face::West => Face::North,
            other => other,
        }
    }
}

pub fn quarter(yaw: f32) -> u8 {
    ((yaw as f64 * 4.0 / 360.0 + 0.5).floor() as i64 & 3) as u8
}

impl BlockPos {
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        BlockPos { x, y, z }
    }

    pub fn containing(spot: Vec3) -> Self {
        BlockPos::new(spot.x.floor() as i32, spot.y.floor() as i32, spot.z.floor() as i32)
    }

    pub fn offset(self, x: i32, y: i32, z: i32) -> Self {
        BlockPos::new(self.x + x, self.y + y, self.z + z)
    }

    pub fn side(self, face: Face) -> Self {
        let (x, y, z) = face.offset();

        self.offset(x, y, z)
    }

    pub fn up(self) -> Self {
        self.offset(0, 1, 0)
    }

    pub fn down(self) -> Self {
        self.offset(0, -1, 0)
    }

    pub fn chunk(self) -> ChunkPos {
        ChunkPos::new(self.x >> 4, self.z >> 4)
    }

    pub fn middle(self) -> Vec3 {
        self.corner() + Vec3::new(0.5, 0.0, 0.5)
    }

    pub fn center(self) -> Vec3 {
        Vec3::new(self.x as f64 + 0.5, self.y as f64 + 0.5, self.z as f64 + 0.5)
    }

    pub fn corner(self) -> Vec3 {
        Vec3::new(self.x as f64, self.y as f64, self.z as f64)
    }
}

impl ChunkPos {
    pub const fn new(x: i32, z: i32) -> Self {
        ChunkPos { x, z }
    }

    pub fn containing(spot: Vec3) -> Self {
        BlockPos::containing(spot).chunk()
    }

    pub fn distance(self, other: ChunkPos) -> i32 {
        (self.x - other.x).abs().max((self.z - other.z).abs())
    }

    pub fn around(self, radius: i32) -> impl Iterator<Item = ChunkPos> {
        let side = radius * 2 + 1;

        (0..side * side).map(move |idx| ChunkPos::new(self.x + idx % side - radius, self.z + idx / side - radius))
    }
}

impl Vec3 {
    pub const ZERO: Vec3 = Vec3::new(0.0, 0.0, 0.0);

    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Vec3 { x, y, z }
    }

    pub fn length_squared(self) -> f64 {
        self.x * self.x + self.y * self.y + self.z * self.z
    }

    pub fn length(self) -> f64 {
        self.length_squared().sqrt()
    }

    pub fn horizontal(self) -> f64 {
        self.x.hypot(self.z)
    }

    pub fn distance_squared(self, other: Vec3) -> f64 {
        (self - other).length_squared()
    }

    pub fn normalized(self) -> Vec3 {
        let len = self.length();
        if len < 1.0e-8 {
            return Vec3::ZERO;
        }

        self * (1.0 / len)
    }

    pub fn raised(self, height: f64) -> Vec3 {
        Vec3::new(self.x, self.y + height, self.z)
    }

    pub fn looking(yaw: f32, pitch: f32) -> Vec3 {
        let (yaw, pitch) = ((yaw as f64).to_radians(), (pitch as f64).to_radians());

        Vec3::new(-yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos())
    }
}

impl Add for Vec3 {
    type Output = Vec3;

    fn add(self, other: Vec3) -> Vec3 {
        Vec3::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }
}

impl AddAssign for Vec3 {
    fn add_assign(&mut self, other: Vec3) {
        *self = *self + other;
    }
}

impl Sub for Vec3 {
    type Output = Vec3;

    fn sub(self, other: Vec3) -> Vec3 {
        Vec3::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }
}

impl Mul<f64> for Vec3 {
    type Output = Vec3;

    fn mul(self, factor: f64) -> Vec3 {
        Vec3::new(self.x * factor, self.y * factor, self.z * factor)
    }
}
