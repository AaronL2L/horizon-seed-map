//! Replique du generateur de climat/biomes de type Minecraft 1.18+ (bruit multi-parametres),
//! pilotee par les fichiers de donnees worldgen de Horizon.

use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;

// ------------------------------------------------------------ Xoroshiro128++

fn stafford13(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

#[derive(Clone)]
pub struct Xoro {
    lo: u64,
    hi: u64,
}

impl Xoro {
    pub fn new(lo: u64, hi: u64) -> Self {
        if lo == 0 && hi == 0 {
            Self { lo: 0x9e3779b97f4a7c15, hi: 0x6a09e667f3bcc909 }
        } else {
            Self { lo, hi }
        }
    }
    pub fn from_seed(seed: i64) -> Self {
        let lo = (seed as u64) ^ 0x6a09e667f3bcc909;
        let hi = lo.wrapping_add(0x9e3779b97f4a7c15);
        Self::new(stafford13(lo), stafford13(hi))
    }
    pub fn next_long(&mut self) -> u64 {
        let l = self.lo;
        let mut m = self.hi;
        let n = l.wrapping_add(m).rotate_left(17).wrapping_add(l);
        m ^= l;
        self.lo = l.rotate_left(49) ^ m ^ (m << 21);
        self.hi = m.rotate_left(28);
        n
    }
    pub fn next_f64(&mut self) -> f64 {
        (self.next_long() >> 11) as f64 * 1.1102230246251565E-16
    }
    pub fn next_below(&mut self, bound: u32) -> u32 {
        let b = bound as u64;
        let mut l = (self.next_long() as u32) as u64;
        let mut m = l * b;
        let mut n = m & 0xFFFF_FFFF;
        if n < b {
            let i = (bound.wrapping_neg() % bound) as u64;
            while n < i {
                l = (self.next_long() as u32) as u64;
                m = l * b;
                n = m & 0xFFFF_FFFF;
            }
        }
        (m >> 32) as u32
    }
    /// forkPositional : fabrique positionnelle
    pub fn fork(&mut self) -> (u64, u64) {
        (self.next_long(), self.next_long())
    }
}

fn hash_of(name: &str) -> (u64, u64) {
    let d = md5::compute(name.as_bytes()).0;
    (u64::from_be_bytes(d[0..8].try_into().unwrap()), u64::from_be_bytes(d[8..16].try_into().unwrap()))
}

fn from_hash(f: (u64, u64), name: &str) -> Xoro {
    let (a, b) = hash_of(name);
    Xoro::new(a ^ f.0, b ^ f.1)
}

// ------------------------------------------------------------ bruit de Perlin

const GRAD: [[f64; 3]; 16] = [
    [1., 1., 0.], [-1., 1., 0.], [1., -1., 0.], [-1., -1., 0.],
    [1., 0., 1.], [-1., 0., 1.], [1., 0., -1.], [-1., 0., -1.],
    [0., 1., 1.], [0., -1., 1.], [0., 1., -1.], [0., -1., -1.],
    [1., 1., 0.], [0., -1., 1.], [-1., 1., 0.], [0., -1., -1.],
];

struct Improved {
    p: [u8; 256],
    xo: f64,
    yo: f64,
    zo: f64,
}

impl Improved {
    fn new(r: &mut Xoro) -> Self {
        let xo = r.next_f64() * 256.0;
        let yo = r.next_f64() * 256.0;
        let zo = r.next_f64() * 256.0;
        let mut p = [0u8; 256];
        for (i, v) in p.iter_mut().enumerate() {
            *v = i as u8;
        }
        for i in 0..256usize {
            let j = r.next_below((256 - i) as u32) as usize;
            p.swap(i, i + j);
        }
        Self { p, xo, yo, zo }
    }
    #[inline]
    fn pm(&self, i: i32) -> i32 {
        self.p[(i & 0xFF) as usize] as i32
    }
    #[inline]
    fn gd(h: i32, x: f64, y: f64, z: f64) -> f64 {
        let g = &GRAD[(h & 15) as usize];
        g[0] * x + g[1] * y + g[2] * z
    }
    fn noise(&self, x: f64, y: f64, z: f64) -> f64 {
        let xf = x + self.xo;
        let yf = y + self.yo;
        let zf = z + self.zo;
        let xi = xf.floor();
        let yi = yf.floor();
        let zi = zf.floor();
        let (xr, yr, zr) = (xf - xi, yf - yi, zf - zi);
        let (xi, yi, zi) = (xi as i32, yi as i32, zi as i32);
        let i = self.pm(xi);
        let j = self.pm(xi + 1);
        let k = self.pm(i + yi);
        let l = self.pm(i + yi + 1);
        let m = self.pm(j + yi);
        let n = self.pm(j + yi + 1);
        let d = Self::gd(self.pm(k + zi), xr, yr, zr);
        let e = Self::gd(self.pm(m + zi), xr - 1., yr, zr);
        let f = Self::gd(self.pm(l + zi), xr, yr - 1., zr);
        let g = Self::gd(self.pm(n + zi), xr - 1., yr - 1., zr);
        let h = Self::gd(self.pm(k + zi + 1), xr, yr, zr - 1.);
        let o = Self::gd(self.pm(m + zi + 1), xr - 1., yr, zr - 1.);
        let q = Self::gd(self.pm(l + zi + 1), xr, yr - 1., zr - 1.);
        let r = Self::gd(self.pm(n + zi + 1), xr - 1., yr - 1., zr - 1.);
        let sm = |t: f64| t * t * t * (t * (t * 6. - 15.) + 10.);
        let (s, t, u) = (sm(xr), sm(yr), sm(zr));
        let lerp = |a: f64, b: f64, c: f64| b + a * (c - b);
        let a1 = lerp(s, d, e);
        let a2 = lerp(s, f, g);
        let a3 = lerp(s, h, o);
        let a4 = lerp(s, q, r);
        lerp(u, lerp(t, a1, a2), lerp(t, a3, a4))
    }
}

struct Perlin {
    octs: Vec<Option<Improved>>,
    amps: Vec<f64>,
    in0: f64,
    val0: f64,
}

fn wrap(v: f64) -> f64 {
    v - (v / 3.3554432E7 + 0.5).floor() * 3.3554432E7
}

impl Perlin {
    fn new(r: &mut Xoro, first: i32, amps: &[f64]) -> Self {
        let f = r.fork();
        let mut octs = Vec::new();
        for (i, a) in amps.iter().enumerate() {
            if *a != 0.0 {
                let mut rr = from_hash(f, &format!("octave_{}", first + i as i32));
                octs.push(Some(Improved::new(&mut rr)));
            } else {
                octs.push(None);
            }
        }
        let n = amps.len() as i32;
        Self {
            octs,
            amps: amps.to_vec(),
            in0: 2f64.powi(first),
            val0: 2f64.powi(n - 1) / (2f64.powi(n) - 1.0),
        }
    }
    fn value(&self, x: f64, y: f64, z: f64) -> f64 {
        let (mut e, mut g, mut d) = (self.in0, self.val0, 0.0);
        for (i, o) in self.octs.iter().enumerate() {
            if let Some(o) = o {
                d += self.amps[i] * o.noise(wrap(x * e), wrap(y * e), wrap(z * e)) * g;
            }
            e *= 2.0;
            g /= 2.0;
        }
        d
    }
}

pub struct Normal {
    a: Perlin,
    b: Perlin,
    vf: f64,
}

impl Normal {
    fn new(r: &mut Xoro, first: i32, amps: &[f64], vf: f64) -> Self {
        let a = Perlin::new(r, first, amps);
        let b = Perlin::new(r, first, amps);
        Self { a, b, vf }
    }
    pub fn value(&self, x: f64, y: f64, z: f64) -> f64 {
        const F: f64 = 1.0181268882175227;
        (self.a.value(x, y, z) + self.b.value(x * F, y * F, z * F)) * self.vf
    }
}

// ------------------------------------------------------------ fonctions de densite

enum Val {
    C(f64),
    S(Box<Spline>),
}
struct Spline {
    coord: Arc<Df>,
    pts: Vec<(f64, f64, Val)>, // location, derivative, value
}

impl Spline {
    fn eval(&self, x: i32, y: i32, z: i32) -> f64 {
        let f = self.coord.eval(x, y, z);
        let n = self.pts.len();
        let ev = |v: &Val| match v {
            Val::C(c) => *c,
            Val::S(s) => s.eval(x, y, z),
        };
        let i = self.pts.partition_point(|p| p.0 <= f) as isize - 1;
        if i < 0 {
            return ev(&self.pts[0].2) + self.pts[0].1 * (f - self.pts[0].0);
        }
        let i = i as usize;
        if i == n - 1 {
            return ev(&self.pts[i].2) + self.pts[i].1 * (f - self.pts[i].0);
        }
        let (g, h) = (self.pts[i].0, self.pts[i + 1].0);
        let k = (f - g) / (h - g);
        let l = ev(&self.pts[i].2);
        let m = ev(&self.pts[i + 1].2);
        let a = self.pts[i].1 * (h - g);
        let b = -self.pts[i + 1].1 * (h - g);
        let lerp = |t: f64, p: f64, q: f64| p + t * (q - p);
        lerp(k, l, m) + k * (1.0 - k) * lerp(k, a, b)
    }
}

enum Df {
    Const(f64),
    Noise { n: Arc<Normal>, sx: Option<Arc<Df>>, sz: Option<Arc<Df>>, xz: f64, y: f64 },
    Shift { n: Arc<Normal>, b: bool },
    Add(Arc<Df>, Arc<Df>),
    Mul(Arc<Df>, Arc<Df>),
    Min(Arc<Df>, Arc<Df>),
    Max(Arc<Df>, Arc<Df>),
    Abs(Arc<Df>),
    Square(Arc<Df>),
    Cube(Arc<Df>),
    Grad { from: f64, fv: f64, to: f64, tv: f64 },
    Lerp(Arc<Df>, Arc<Df>, Arc<Df>),
    Spline(Spline),
}

impl Df {
    fn eval(&self, x: i32, y: i32, z: i32) -> f64 {
        match self {
            Df::Const(c) => *c,
            Df::Noise { n, sx, sz, xz, y: ys } => {
                let dx = sx.as_ref().map(|s| s.eval(x, y, z)).unwrap_or(0.0);
                let dz = sz.as_ref().map(|s| s.eval(x, y, z)).unwrap_or(0.0);
                n.value(x as f64 * xz + dx, y as f64 * ys, z as f64 * xz + dz)
            }
            Df::Shift { n, b } => {
                let (x, z) = (x as f64 * 0.25, z as f64 * 0.25);
                if *b { n.value(z, x, 0.0) * 4.0 } else { n.value(x, 0.0, z) * 4.0 }
            }
            Df::Add(a, b) => a.eval(x, y, z) + b.eval(x, y, z),
            Df::Mul(a, b) => a.eval(x, y, z) * b.eval(x, y, z),
            Df::Min(a, b) => a.eval(x, y, z).min(b.eval(x, y, z)),
            Df::Max(a, b) => a.eval(x, y, z).max(b.eval(x, y, z)),
            Df::Abs(a) => a.eval(x, y, z).abs(),
            Df::Square(a) => a.eval(x, y, z).powi(2),
            Df::Cube(a) => a.eval(x, y, z).powi(3),
            Df::Grad { from, fv, to, tv } => {
                let t = ((y as f64 - from) / (to - from)).clamp(0.0, 1.0);
                fv + t * (tv - fv)
            }
            Df::Lerp(a, f, s) => {
                let fv = f.eval(x, y, z);
                fv + a.eval(x, y, z) * (s.eval(x, y, z) - fv)
            }
            Df::Spline(s) => s.eval(x, y, z),
        }
    }
}

// ------------------------------------------------------------ compilation JSON -> arbre

pub fn load_map(p: &Path) -> HashMap<String, Value> {
    let v: Value = serde_json::from_str(&fs::read_to_string(p).expect("lecture json")).expect("json");
    v.as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| {
            let v = if let Value::String(s) = v { serde_json::from_str(s).unwrap_or(Value::Null) } else { v.clone() };
            (k.clone(), v)
        })
        .collect()
}

/// mode du facteur de valeur des bruits : 0 = vanilla, 1 = base_amplitude, 2 = vanilla*base_amplitude
pub struct Builder {
    seed_f: (u64, u64),
    noise_defs: HashMap<String, Value>,
    dens: HashMap<String, Value>,
    noises: HashMap<String, Arc<Normal>>,
    memo: HashMap<String, Arc<Df>>,
    mode: u32,
}

impl Builder {
    fn noise(&mut self, name: &str) -> Arc<Normal> {
        if let Some(n) = self.noises.get(name) {
            return n.clone();
        }
        let d = self.noise_defs.get(name).unwrap_or_else(|| panic!("bruit inconnu {name}")).clone();
        let first = d["base_octave"].as_i64().unwrap_or(d["first_octave"].as_i64().unwrap_or(0)) as i32;
        let amps: Vec<f64> = match d["amplitude_modifiers"].as_array().or_else(|| d["amplitudes"].as_array()) {
            Some(a) => a.iter().map(|v| v.as_f64().unwrap()).collect(),
            None => vec![1.0; d["octave_count"].as_u64().unwrap_or(1) as usize],
        };
        let nz: Vec<usize> = amps.iter().enumerate().filter(|(_, a)| **a != 0.0).map(|(i, _)| i).collect();
        let span = (nz.last().unwrap() - nz.first().unwrap()) as f64;
        let vanilla = (1.0 / 6.0) / (0.1 * (1.0 + 1.0 / (span + 1.0)));
        let base = d["base_amplitude"].as_f64().unwrap_or(1.0);
        let vf = match self.mode {
            1 => base,
            2 => vanilla * base,
            _ => vanilla,
        };
        let mut r = from_hash(self.seed_f, name);
        let n = Arc::new(Normal::new(&mut r, first, &amps, vf));
        self.noises.insert(name.to_string(), n.clone());
        n
    }

    fn df(&mut self, v: &Value) -> Arc<Df> {
        match v {
            Value::Number(n) => Arc::new(Df::Const(n.as_f64().unwrap())),
            Value::String(s) => {
                if let Some(d) = self.memo.get(s) {
                    return d.clone();
                }
                let def = self.dens.get(s).unwrap_or_else(|| panic!("densite inconnue {s}")).clone();
                let d = self.df(&def);
                self.memo.insert(s.clone(), d.clone());
                d
            }
            Value::Object(o) => {
                let t = o["type"].as_str().unwrap().trim_start_matches("minecraft:").to_string();
                let sub = |b: &mut Builder, k: &str| b.df(&o[k]);
                Arc::new(match t.as_str() {
                    "constant" => Df::Const(o["argument"].as_f64().unwrap()),
                    "cache" | "flat_cache" | "cache_2d" | "cache_once" | "cache_all_in_cell" | "interpolated" => {
                        return sub(self, "input");
                    }
                    "blend_alpha" => Df::Const(1.0),
                    "blend_offset" => Df::Const(0.0),
                    "noise" => {
                        let n = self.noise(o["noise"].as_str().unwrap());
                        let sx = o.get("shift_x").map(|s| self.df(s));
                        let sz = o.get("shift_z").map(|s| self.df(s));
                        Df::Noise { n, sx, sz, xz: o["xz_scale"].as_f64().unwrap_or(1.0), y: o["y_scale"].as_f64().unwrap_or(1.0) }
                    }
                    "shift_a" => Df::Shift { n: self.noise(o["noise"].as_str().unwrap()), b: false },
                    "shift_b" => Df::Shift { n: self.noise(o["noise"].as_str().unwrap()), b: true },
                    "add" => Df::Add(sub(self, "left"), sub(self, "right")),
                    "mul" => Df::Mul(sub(self, "left"), sub(self, "right")),
                    "min" => Df::Min(sub(self, "left"), sub(self, "right")),
                    "max" => Df::Max(sub(self, "left"), sub(self, "right")),
                    "abs" => Df::Abs(sub(self, "input")),
                    "square" => Df::Square(sub(self, "input")),
                    "cube" => Df::Cube(sub(self, "input")),
                    "gradient" | "y_clamped_gradient" => Df::Grad {
                        from: o.get("from_coordinate").or(o.get("from_y")).and_then(|v| v.as_f64()).unwrap(),
                        fv: o["from_value"].as_f64().unwrap(),
                        to: o.get("to_coordinate").or(o.get("to_y")).and_then(|v| v.as_f64()).unwrap(),
                        tv: o["to_value"].as_f64().unwrap(),
                    },
                    "lerp" => Df::Lerp(sub(self, "alpha"), sub(self, "first"), sub(self, "second")),
                    "spline" => Df::Spline(self.spline(&o["spline"])),
                    other => panic!("type de densite non gere : {other}"),
                })
            }
            _ => panic!("densite invalide"),
        }
    }

    fn spline(&mut self, v: &Value) -> Spline {
        let coord = self.df(&v["coordinate"]);
        let pts = v["points"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                let val = if p["value"].is_number() { Val::C(p["value"].as_f64().unwrap()) } else { Val::S(Box::new(self.spline(&p["value"]))) };
                (p["location"].as_f64().unwrap(), p["derivative"].as_f64().unwrap(), val)
            })
            .collect();
        Spline { coord, pts }
    }
}

// ------------------------------------------------------------ echantillonneur climatique + biomes

fn qf(v: f64) -> i64 {
    ((v as f32) * 10000.0f32) as i64
}

#[derive(Clone)]
struct Param {
    min: i64,
    max: i64,
}
impl Param {
    fn dist(&self, t: i64) -> i64 {
        let l = t - self.max;
        let m = self.min - t;
        if l > 0 { l } else { m.max(0) }
    }
}

struct Entry {
    biome: String,
    p: [Param; 6], // temperature, humidity, continentalness, erosion, depth, weirdness
    offset: i64,
}

pub struct Climate {
    temp: Arc<Df>,
    hum: Arc<Df>,
    cont: Arc<Df>,
    eros: Arc<Df>,
    depth: Arc<Df>,
    ridges: Arc<Df>,
    entries: Vec<Entry>,
}

fn param(v: &Value) -> Param {
    if let Some(a) = v.as_array() {
        Param { min: qf(a[0].as_f64().unwrap()), max: qf(a[1].as_f64().unwrap()) }
    } else {
        let q = qf(v.as_f64().unwrap());
        Param { min: q, max: q }
    }
}

impl Climate {
    /// `wg` = dossier worldgen du cache Horizon (contient densities.json, noises.json, settings.json, biome_parameters/)
    pub fn new(wg: &Path, seed: i64, mode: u32, dim: &str) -> Self {
        let mut r = Xoro::from_seed(seed);
        let seed_f = r.fork();
        let mut b = Builder {
            seed_f,
            noise_defs: load_map(&wg.join("noises.json")),
            dens: load_map(&wg.join("densities.json")),
            noises: HashMap::new(),
            memo: HashMap::new(),
            mode,
        };
        let settings = load_map(&wg.join("settings.json"));
        let nr = settings[&format!("minecraft:{dim}")]["noise_router"].clone();
        let mut g = |k: &str| b.df(&nr[k]);
        let (temp, hum, cont, eros, depth, ridges) =
            (g("temperature"), g("vegetation"), g("continents"), g("erosion"), g("depth"), g("ridges"));
        let bp: Value = serde_json::from_str(&fs::read_to_string(wg.join(format!("biome_parameters/{dim}.json"))).unwrap()).unwrap();
        let entries = bp["biomes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                let p = &e["parameters"];
                Entry {
                    biome: e["biome"].as_str().unwrap().to_string(),
                    p: [param(&p["temperature"]), param(&p["humidity"]), param(&p["continentalness"]), param(&p["erosion"]), param(&p["depth"]), param(&p["weirdness"])],
                    offset: qf(p["offset"].as_f64().unwrap_or(0.0)),
                }
            })
            .collect();
        Climate { temp, hum, cont, eros, depth, ridges, entries }
    }

    /// 6 parametres bruts (non quantifies) en coordonnees de blocs
    pub fn params(&self, x: i32, y: i32, z: i32) -> [f64; 6] {
        [
            self.temp.eval(x, y, z),
            self.hum.eval(x, y, z),
            self.cont.eval(x, y, z),
            self.eros.eval(x, y, z),
            self.depth.eval(x, y, z),
            self.ridges.eval(x, y, z),
        ]
    }

    /// biome a une position "quart" (cellule 4x4x4)
    pub fn biome_at_quart(&self, qx: i32, qy: i32, qz: i32) -> &str {
        self.pick(&self.params(qx * 4, qy * 4, qz * 4))
    }

    /// Biome de surface en coordonnees de blocs : la profondeur est forcee a 0, comme a la surface du terrain.
    /// Evite les biomes de grotte que donne une altitude fixe sous les montagnes.
    pub fn biome_surface(&self, x: i32, z: i32) -> &str {
        let (x, z) = (x & !3, z & !3);
        let p = [self.temp.eval(x, 64, z), self.hum.eval(x, 64, z), self.cont.eval(x, 64, z), self.eros.eval(x, 64, z), 0.0, self.ridges.eval(x, 64, z)];
        self.pick(&p)
    }

    fn pick(&self, p: &[f64; 6]) -> &str {
        let t: Vec<i64> = p.iter().map(|v| qf(*v)).collect();
        let mut best = i64::MAX;
        let mut name = "";
        for e in &self.entries {
            let mut f = e.offset * e.offset;
            for i in 0..6 {
                let d = e.p[i].dist(t[i]);
                f += d * d;
                if f >= best {
                    break;
                }
            }
            if f < best {
                best = f;
                name = &e.biome;
            }
        }
        name
    }
}
