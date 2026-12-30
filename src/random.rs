#[derive(Clone)]
pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Random(mix(seed ^ 0x9e37_79b9_7f4a_7c15))
    }

    pub fn from_entropy() -> Self {
        Random::new(rand::random())
    }

    pub fn for_chunk(seed: i64, x: i32, z: i32, salt: u64) -> Self {
        let spot = (x as u32 as u64) << 32 | z as u32 as u64;

        Random::new(mix(seed as u64 ^ mix(spot)).wrapping_add(salt))
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);

        mix(self.0)
    }

    pub fn below(&mut self, limit: i32) -> i32 {
        if limit <= 1 {
            return 0;
        }

        (self.next() % limit as u64) as i32
    }

    pub fn between(&mut self, low: i32, high: i32) -> i32 {
        low + self.below(high - low + 1)
    }

    pub fn double(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn float(&mut self) -> f32 {
        self.double() as f32
    }

    pub fn gaussian(&mut self) -> f64 {
        let radius = (-2.0 * (1.0 - self.double()).ln()).sqrt();

        radius * (self.double() * std::f64::consts::TAU).cos()
    }
}

fn mix(mut value: u64) -> u64 {
    value = (value ^ value >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ value >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);

    value ^ value >> 31
}

pub trait Dice {
    fn below(&mut self, limit: i32) -> i32;
    fn float(&mut self) -> f32;

    fn between(&mut self, low: i32, high: i32) -> i32 {
        low + self.below(high - low + 1)
    }
}

impl Dice for Random {
    fn below(&mut self, limit: i32) -> i32 {
        Random::below(self, limit)
    }

    fn float(&mut self) -> f32 {
        Random::float(self)
    }
}

impl Dice for JavaRandom {
    fn below(&mut self, limit: i32) -> i32 {
        JavaRandom::below(self, limit)
    }

    fn float(&mut self) -> f32 {
        JavaRandom::float(self)
    }
}

#[derive(Clone)]
pub struct JavaRandom(i64);

impl JavaRandom {
    const FACTOR: i64 = 0x5deece66d;
    const MASK: i64 = (1 << 48) - 1;

    pub fn new(seed: i64) -> Self {
        JavaRandom((seed ^ Self::FACTOR) & Self::MASK)
    }

    pub fn for_chunk(seed: i64, x: i32, z: i32) -> Self {
        let mut random = JavaRandom::new(seed);
        let (across, along) = (random.long(), random.long());

        JavaRandom::new((x as i64).wrapping_mul(across) ^ (z as i64).wrapping_mul(along) ^ seed)
    }

    pub fn for_ground(x: i32, z: i32) -> Self {
        JavaRandom::for_region(0, x, z, 0)
    }

    pub fn for_region(seed: i64, x: i32, z: i32, salt: i64) -> Self {
        let place = (x as i64).wrapping_mul(341873128712).wrapping_add((z as i64).wrapping_mul(132897987541));

        JavaRandom::new(place.wrapping_add(seed).wrapping_add(salt))
    }

    pub fn for_features(seed: i64, x: i32, z: i32) -> Self {
        let mut random = JavaRandom::new(seed);
        let mut odd = || random.long() / 2 * 2 + 1;
        let (across, along) = (odd(), odd());

        JavaRandom::new((x as i64).wrapping_mul(across).wrapping_add((z as i64).wrapping_mul(along)) ^ seed)
    }

    fn bits(&mut self, count: u32) -> i32 {
        self.0 = self.0.wrapping_mul(Self::FACTOR).wrapping_add(0xb) & Self::MASK;

        (self.0 >> (48 - count)) as i32
    }

    pub fn int(&mut self) -> i32 {
        self.bits(32)
    }

    pub fn below(&mut self, limit: i32) -> i32 {
        if limit & (limit - 1) == 0 {
            return ((limit as i64 * self.bits(31) as i64) >> 31) as i32;
        }

        loop {
            let bits = self.bits(31);
            let ret = bits % limit;
            if bits.wrapping_sub(ret).wrapping_add(limit - 1) >= 0 {
                return ret;
            }
        }
    }

    pub fn long(&mut self) -> i64 {
        ((self.bits(32) as i64) << 32).wrapping_add(self.bits(32) as i64)
    }

    pub fn bool(&mut self) -> bool {
        self.bits(1) != 0
    }

    pub fn float(&mut self) -> f32 {
        self.bits(24) as f32 / (1 << 24) as f32
    }

    pub fn double(&mut self) -> f64 {
        (((self.bits(26) as i64) << 27) + self.bits(27) as i64) as f64 / (1i64 << 53) as f64
    }
}

pub fn is_slime_chunk(seed: i64, x: i32, z: i32) -> bool {
    let squares = (x.wrapping_mul(x).wrapping_mul(4987142) as i64)
        .wrapping_add(x.wrapping_mul(5947611) as i64)
        .wrapping_add(z.wrapping_mul(z) as i64 * 4392871)
        .wrapping_add(z.wrapping_mul(389711) as i64);

    JavaRandom::new(seed.wrapping_add(squares) ^ 987234911).below(10) == 0
}
