use crate::random::JavaRandom;

const WRAP: i64 = 1 << 24;
const SLOPES: [[f64; 3]; 16] = [
    [1.0, 1.0, 0.0],
    [-1.0, 1.0, 0.0],
    [1.0, -1.0, 0.0],
    [-1.0, -1.0, 0.0],
    [1.0, 0.0, 1.0],
    [-1.0, 0.0, 1.0],
    [1.0, 0.0, -1.0],
    [-1.0, 0.0, -1.0],
    [0.0, 1.0, 1.0],
    [0.0, -1.0, 1.0],
    [0.0, 1.0, -1.0],
    [0.0, -1.0, -1.0],
    [1.0, 1.0, 0.0],
    [0.0, -1.0, 1.0],
    [-1.0, 1.0, 0.0],
    [0.0, -1.0, -1.0],
];

struct Table {
    cells: [u8; 512],
    shift: [f64; 3],
}

#[derive(Clone, Copy)]
pub struct Lattice {
    pub start: [i32; 3],
    pub size: [usize; 3],
    pub scale: [f64; 3],
}

pub struct Perlin {
    octaves: Vec<Table>,
}

pub struct Simplex {
    octaves: Vec<Table>,
}

#[derive(Clone, Copy)]
struct Spot {
    cell: usize,
    part: f64,
    fade: f64,
}

pub fn mix(amount: f64, from: f64, to: f64) -> f64 {
    from + amount * (to - from)
}

fn spot(value: f64) -> Spot {
    let floor = value.floor();
    let part = value - floor;

    Spot {
        cell: (floor as i64 & 255) as usize,
        part,
        fade: part * part * part * (part * (part * 6.0 - 15.0) + 10.0),
    }
}

impl Table {
    fn new(random: &mut JavaRandom) -> Self {
        let shift = std::array::from_fn(|_| random.double() * 256.0);
        let mut cells: [u8; 512] = std::array::from_fn(|idx| idx as u8);
        for idx in 0..256 {
            let other = random.below(256 - idx as i32) as usize + idx;
            cells.swap(idx, other);
        }

        cells.copy_within(..256, 256);

        Table { cells, shift }
    }

    fn at(&self, index: usize) -> usize {
        self.cells[index & 511] as usize
    }

    fn slope(&self, index: usize, x: f64, y: f64, z: f64) -> f64 {
        let slope = &SLOPES[self.at(index) & 15];

        slope[0] * x + slope[1] * y + slope[2] * z
    }

    fn flat(&self, x: Spot, z: Spot) -> f64 {
        let left = self.at(self.at(x.cell)) + z.cell;
        let right = self.at(self.at(x.cell + 1)) + z.cell;
        let near = mix(x.fade, self.slope(left, x.part, 0.0, z.part), self.slope(right, x.part - 1.0, 0.0, z.part));
        let far = mix(
            x.fade,
            self.slope(left + 1, x.part, 0.0, z.part - 1.0),
            self.slope(right + 1, x.part - 1.0, 0.0, z.part - 1.0),
        );

        mix(z.fade, near, far)
    }

    fn edges(&self, x: Spot, y: Spot, z: Spot) -> [f64; 4] {
        let (left, right) = (self.at(x.cell) + y.cell, self.at(x.cell + 1) + y.cell);
        let edge = |up: usize, ahead: usize| {
            let (first, second) = (self.at(left + up) + z.cell + ahead, self.at(right + up) + z.cell + ahead);
            let (dy, dz) = (y.part - up as f64, z.part - ahead as f64);
            mix(x.fade, self.slope(first, x.part, dy, dz), self.slope(second, x.part - 1.0, dy, dz))
        };

        [edge(0, 0), edge(1, 0), edge(0, 1), edge(1, 1)]
    }

    fn column(&self, out: &mut [f64], x: Spot, z: Spot, start: f64, step: f64, weight: f64) {
        let mut last = usize::MAX;
        let mut edges = [0.0; 4];
        for (idx, cell) in out.iter_mut().enumerate() {
            let y = spot(start + self.shift[1] + idx as f64 * step);
            if y.cell != last {
                last = y.cell;
                edges = self.edges(x, y, z);
            }

            let (near, far) = (mix(y.fade, edges[0], edges[1]), mix(y.fade, edges[2], edges[3]));
            *cell += mix(z.fade, near, far) * weight;
        }
    }

    fn simplex(&self, x: f64, y: f64) -> f64 {
        let root = 3f64.sqrt();
        let (skew, unskew) = (0.5 * (root - 1.0), (3.0 - root) / 6.0);
        let floor = |value: f64| value as i64 - (value <= 0.0) as i64;
        let lean = (x + y) * skew;
        let (column, row) = (floor(x + lean), floor(y + lean));
        let back = (column + row) as f64 * unskew;
        let (x, y) = (x - (column as f64 - back), y - (row as f64 - back));
        let (dx, dy) = ((x > y) as usize, (x <= y) as usize);
        let (column, row) = ((column & 255) as usize, (row & 255) as usize);
        let corner = |right: usize, down: usize, x: f64, y: f64| {
            let slope = &SLOPES[self.at(column + right + self.at(row + down)) % 12];
            let reach = (0.5 - x * x - y * y).max(0.0);
            reach * reach * (reach * reach) * (slope[0] * x + slope[1] * y)
        };
        let first = corner(0, 0, x, y);
        let second = corner(dx, dy, x - dx as f64 + unskew, y - dy as f64 + unskew);
        let third = corner(1, 1, x - 1.0 + 2.0 * unskew, y - 1.0 + 2.0 * unskew);

        70.0 * (first + second + third)
    }
}

impl Perlin {
    pub fn new(random: &mut JavaRandom, octaves: usize) -> Self {
        Perlin {
            octaves: (0..octaves).map(|_| Table::new(random)).collect(),
        }
    }

    pub fn sample(&self, lattice: Lattice) -> Vec<f64> {
        let [width, height, depth] = lattice.size;
        let mut ret = vec![0.0; width * height * depth];
        let mut frequency = 1.0;
        for table in &self.octaves {
            let begin = |axis: usize| {
                let start = lattice.start[axis] as f64 * frequency * lattice.scale[axis];
                let floor = start.floor();
                start - floor + (floor as i64 % WRAP) as f64
            };
            let (left, back) = (begin(0) + table.shift[0], begin(2) + table.shift[2]);
            let step = lattice.scale.map(|scale| scale * frequency);
            let lift = lattice.start[1] as f64 * step[1];
            for (idx, column) in ret.chunks_exact_mut(height).enumerate() {
                let x = spot(left + (idx / depth) as f64 * step[0]);
                let z = spot(back + (idx % depth) as f64 * step[2]);
                if height == 1 {
                    column[0] += table.flat(x, z) / frequency;
                    continue;
                }

                table.column(column, x, z, lift, step[1], 1.0 / frequency);
            }

            frequency /= 2.0;
        }

        ret
    }
}

impl Simplex {
    pub fn new(random: &mut JavaRandom, octaves: usize) -> Self {
        Simplex {
            octaves: (0..octaves).map(|_| Table::new(random)).collect(),
        }
    }

    pub fn at(&self, x: f64, z: f64) -> f64 {
        let layers = self.octaves.iter().zip((0..).map(|octave| 0.5f64.powi(octave)));

        layers.map(|(table, scale)| table.simplex(x * scale, z * scale) / scale).sum()
    }

    pub fn patch(&self, x: i32, z: i32, scale: f64) -> [f64; 256] {
        self.layered(x, z, scale, 0.5)
    }

    pub fn ripples(&self, x: i32, z: i32, scale: f64, stretch: f64) -> [f64; 256] {
        self.layered(x, z, scale / 1.5, stretch)
    }

    fn layered(&self, x: i32, z: i32, scale: f64, stretch: f64) -> [f64; 256] {
        std::array::from_fn(|idx| {
            let (x, z) = ((x + (idx as i32 & 15)) as f64, (z + (idx as i32 >> 4)) as f64);
            let layers = self.octaves.iter().zip(0..).map(|(table, octave)| {
                let step = scale * stretch.powi(octave);
                let noise = table.simplex(x * step + table.shift[0], z * step + table.shift[1]);
                noise * (0.55 / 0.5f64.powi(octave))
            });
            layers.sum()
        })
    }
}

pub fn spread(grid: &[f64], cells: [usize; 3], step: [usize; 3], mut write: impl FnMut([usize; 3], f64)) {
    let [wide, tall, deep] = cells;
    let at = |x: usize, y: usize, z: usize| grid[(x * (deep + 1) + z) * (tall + 1) + y];
    for cell in 0..wide * tall * deep {
        let (x, y, z) = (cell / (deep * tall), cell % tall, cell / tall % deep);
        let lower = [at(x, y, z), at(x, y, z + 1), at(x + 1, y, z), at(x + 1, y, z + 1)];
        let upper = [
            at(x, y + 1, z),
            at(x, y + 1, z + 1),
            at(x + 1, y + 1, z),
            at(x + 1, y + 1, z + 1),
        ];
        let mut level = lower;
        for up in 0..step[1] {
            let corner = [x * step[0], y * step[1] + up, z * step[2]];
            spread_level(level, corner, step, &mut write);
            level = std::array::from_fn(|idx| level[idx] + (upper[idx] - lower[idx]) / step[1] as f64);
        }
    }
}

fn spread_level(level: [f64; 4], corner: [usize; 3], step: [usize; 3], write: &mut impl FnMut([usize; 3], f64)) {
    let (mut near, mut far) = (level[0], level[1]);
    let near_step = (level[2] - level[0]) / step[0] as f64;
    let far_step = (level[3] - level[1]) / step[0] as f64;
    for dx in 0..step[0] {
        let slope = (far - near) / step[2] as f64;
        let mut value = near - slope;
        for dz in 0..step[2] {
            value += slope;
            write([corner[0] + dx, corner[1], corner[2] + dz], value);
        }

        near += near_step;
        far += far_step;
    }
}
