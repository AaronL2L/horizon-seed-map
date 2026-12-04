//! Biomes de l'End : replique de la source de biomes "the_end" de Minecraft 1.18+
//! (ile centrale, puis hautes terres, terres moyennes, terres steriles et petites iles selon le bruit des iles).

struct Rand(u64);
impl Rand {
    const M: u64 = (1 << 48) - 1;
    fn new(seed: i64) -> Self {
        Rand(((seed as u64) ^ 0x5DEECE66D) & Self::M)
    }
    fn next(&mut self, bits: u32) -> i32 {
        self.0 = self.0.wrapping_mul(0x5DEECE66D).wrapping_add(0xB) & Self::M;
        (self.0 >> (48 - bits)) as i64 as i32
    }
    fn next_int(&mut self, b: i32) -> i32 {
        if b & (b - 1) == 0 {
            return ((b as i64 * self.next(31) as i64) >> 31) as i32;
        }
        loop {
            let bits = self.next(31);
            let v = bits % b;
            if bits.wrapping_sub(v).wrapping_add(b - 1) >= 0 {
                return v;
            }
        }
    }
    fn next_double(&mut self) -> f64 {
        let a = self.next(26) as i64;
        let b = self.next(27) as i64;
        ((a << 27) + b) as f64 * 1.1102230246251565E-16
    }
}

const GRAD: [[f64; 3]; 16] = [
    [1., 1., 0.], [-1., 1., 0.], [1., -1., 0.], [-1., -1., 0.], [1., 0., 1.], [-1., 0., 1.], [1., 0., -1.], [-1., 0., -1.],
    [0., 1., 1.], [0., -1., 1.], [0., 1., -1.], [0., -1., -1.], [1., 1., 0.], [0., -1., 1.], [-1., 1., 0.], [0., -1., -1.],
];

/// SimplexNoise de Minecraft, en 2D seulement.
struct Simplex {
    p: [u8; 256],
}
impl Simplex {
    fn new(r: &mut Rand) -> Self {
        r.next_double();
        r.next_double();
        r.next_double();
        let mut p = [0u8; 256];
        for (i, v) in p.iter_mut().enumerate() {
            *v = i as u8;
        }
        for i in 0..256 {
            let j = r.next_int(256 - i as i32) as usize;
            p.swap(i, i + j);
        }
        Simplex { p }
    }
    fn pp(&self, i: i32) -> i32 {
        self.p[(i & 255) as usize] as i32
    }
    fn corner(g: usize, x: f64, y: f64) -> f64 {
        let t = 0.5 - x * x - y * y;
        if t < 0.0 {
            0.0
        } else {
            let t = t * t;
            t * t * (GRAD[g][0] * x + GRAD[g][1] * y)
        }
    }
    fn value(&self, x: f64, y: f64) -> f64 {
        let f2 = 0.5 * (3f64.sqrt() - 1.0);
        let g2 = (3.0 - 3f64.sqrt()) / 6.0;
        let f = (x + y) * f2;
        let i = (x + f).floor() as i32;
        let j = (y + f).floor() as i32;
        let g = (i + j) as f64 * g2;
        let (l, m) = (x - (i as f64 - g), y - (j as f64 - g));
        let (n, o) = if l > m { (1, 0) } else { (0, 1) };
        let (p, q) = (l - n as f64 + g2, m - o as f64 + g2);
        let (r, s) = (l - 1.0 + 2.0 * g2, m - 1.0 + 2.0 * g2);
        let (t, u) = (i & 255, j & 255);
        let v = (self.pp(t + self.pp(u)) % 12) as usize;
        let w = (self.pp(t + n + self.pp(u + o)) % 12) as usize;
        let xx = (self.pp(t + 1 + self.pp(u + 1)) % 12) as usize;
        70.0 * (Self::corner(v, l, m) + Self::corner(w, p, q) + Self::corner(xx, r, s))
    }
}

pub struct End {
    noise: Simplex,
}

impl End {
    pub fn new(seed: i64) -> Self {
        let mut r = Rand::new(seed);
        for _ in 0..17292 {
            r.next(32);
        }
        End { noise: Simplex::new(&mut r) }
    }

    fn height(&self, x: i32, z: i32) -> f32 {
        let (i, j, k, l) = (x / 2, z / 2, x % 2, z % 2);
        let mut f = (100.0 - ((x as f32) * (x as f32) + (z as f32) * (z as f32)).sqrt() * 8.0).clamp(-100.0, 80.0);
        for m in -12..=12 {
            for n in -12..=12 {
                let (o, p) = ((i + m) as i64, (j + n) as i64);
                if o * o + p * p > 4096 && self.noise.value(o as f64, p as f64) < -0.9f32 as f64 {
                    let g = ((o as f32).abs() * 3439.0 + (p as f32).abs() * 147.0) % 13.0 + 9.0;
                    let (h, q) = ((k - m * 2) as f32, (l - n * 2) as f32);
                    let r = (100.0 - (h * h + q * q).sqrt() * g).clamp(-100.0, 80.0);
                    f = f.max(r);
                }
            }
        }
        f
    }

    /// Biome a une position de blocs (seule la colonne compte).
    pub fn biome(&self, x: i32, z: i32) -> &'static str {
        let (cx, cz) = ((x >> 4) as i64, (z >> 4) as i64);
        if cx * cx + cz * cz <= 4096 {
            return "the_end";
        }
        let (bx, bz) = ((cx as i32) * 16 + 8, (cz as i32) * 16 + 8);
        let d = (self.height(bx / 8, bz / 8) as f64 - 8.0) / 128.0;
        if d > 0.25 {
            "end_highlands"
        } else if d >= -0.0625 {
            "end_midlands"
        } else if d < -0.21875 {
            "small_end_islands"
        } else {
            "end_barrens"
        }
    }
}
