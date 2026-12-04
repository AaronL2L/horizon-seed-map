//! Placement des structures (random_spread) : positions predites + filtre par biome.

use crate::worldgen::load_map;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

struct LegacyRand(u64);
impl LegacyRand {
    const M: u64 = (1u64 << 48) - 1;
    fn new(seed: i64) -> Self {
        Self(((seed as u64) ^ 0x5DEECE66D) & Self::M)
    }
    fn next(&mut self, bits: u32) -> i32 {
        self.0 = (self.0.wrapping_mul(0x5DEECE66D).wrapping_add(0xB)) & Self::M;
        (self.0 >> (48 - bits)) as i32
    }
    fn set_seed(&mut self, seed: i64) {
        self.0 = ((seed as u64) ^ 0x5DEECE66D) & Self::M;
    }
    fn next_long(&mut self) -> i64 {
        let a = self.next(32) as i64;
        let b = self.next(32) as i64;
        (a << 32).wrapping_add(b)
    }
    fn next_float(&mut self) -> f32 {
        self.next(24) as f32 / 16777216.0
    }
    fn next_double(&mut self) -> f64 {
        let a = self.next(26) as i64;
        let b = self.next(27) as i64;
        ((a << 27) + b) as f64 * 1.1102230246251565E-16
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
}

struct SetDef {
    id: String,
    frequency: f32,
    method: u8, // 0 = defaut, 1/2/3 = legacy_type_N
    exclusion: Option<(String, i32)>,
    spacing: i32,
    separation: i32,
    salt: i64,
    triangular: bool,
    structures: Vec<String>,
    weights: Vec<i32>,
}

pub struct Structures {
    sets: Vec<SetDef>,
    tags: HashMap<String, Vec<String>>, // structure -> biomes valides (noms courts)
    seed: i64,
    rings: Option<(i32, i32, i32)>,
}

fn resolve_tag(name: &str, tags: &HashMap<String, Value>, out: &mut Vec<String>, depth: u32) {
    if depth > 8 {
        return;
    }
    if let Some(v) = tags.get(name) {
        for e in v["values"].as_array().into_iter().flatten() {
            let s = e.as_str().unwrap_or("");
            if let Some(t) = s.strip_prefix('#') {
                resolve_tag(t, tags, out, depth + 1);
            } else {
                out.push(s.rsplit(':').next().unwrap_or(s).to_string());
            }
        }
    }
}

impl Structures {
    pub fn new(wg: &Path, seed: i64) -> Self {
        let sets_raw = load_map(&wg.join("structure_sets.json"));
        let structs = load_map(&wg.join("structures.json"));
        let btags = load_map(&wg.join("biome_tags.json"));
        let mut sets = Vec::new();
        let mut tags = HashMap::new();
        let mut rings = None;
        let mut names: Vec<_> = sets_raw.keys().cloned().collect();
        names.sort();
        for k in names {
            let v = &sets_raw[&k];
            let p = &v["placement"];
            if p["type"].as_str() == Some("minecraft:concentric_rings") {
                rings = Some((p["count"].as_i64().unwrap_or(128) as i32, p["distance"].as_i64().unwrap_or(32) as i32, p["spread"].as_i64().unwrap_or(3) as i32));
                continue;
            }
            if p["type"].as_str() != Some("minecraft:random_spread") {
                continue;
            }
            let list: Vec<String> = v["structures"].as_array().unwrap().iter().map(|s| s["structure"].as_str().unwrap().to_string()).collect();
            let weights: Vec<i32> = v["structures"].as_array().unwrap().iter().map(|s| s["weight"].as_i64().unwrap_or(1) as i32).collect();
            for s in &list {
                if let Some(b) = structs.get(s).and_then(|d| d["biomes"].as_str()) {
                    let mut out = Vec::new();
                    resolve_tag(b.trim_start_matches('#'), &btags, &mut out, 0);
                    tags.insert(s.clone(), out);
                }
            }
            sets.push(SetDef {
                id: k.clone(),
                frequency: p["frequency"].as_f64().unwrap_or(1.0) as f32,
                method: match p["frequency_reduction_method"].as_str() {
                    Some("legacy_type_1") => 1,
                    Some("legacy_type_2") => 2,
                    Some("legacy_type_3") => 3,
                    _ => 0,
                },
                exclusion: p.get("exclusion_zone").map(|e| (e["other_set"].as_str().unwrap().to_string(), e["chunk_count"].as_i64().unwrap() as i32)),
                spacing: p["spacing"].as_i64().unwrap() as i32,
                separation: p["separation"].as_i64().unwrap() as i32,
                salt: p["salt"].as_i64().unwrap(),
                triangular: p["spread_type"].as_str() == Some("triangular"),
                structures: list,
                weights,
            });
        }
        Structures { sets, tags, seed, rings }
    }

    /// Forteresses : positions des anneaux (sans l'ajustement de biome, precision ~ +-100 blocs, la 1re est la plus fiable).
    pub fn strongholds(&self) -> Vec<(i32, i32)> {
        let Some((count, distance, mut spread)) = self.rings else { return vec![] };
        let mut r = LegacyRand::new(self.seed);
        let mut angle = r.next_double() * std::f64::consts::PI * 2.0;
        let (mut circle, mut pos) = (0, 0);
        let mut out = Vec::new();
        for i in 0..count {
            let dist = (4 * distance + distance * circle * 6) as f64 + (r.next_double() - 0.5) * (distance as f64 * 2.5);
            let cx = (angle.cos() * dist).round() as i32;
            let cz = (angle.sin() * dist).round() as i32;
            out.push((cx * 16 + 8, cz * 16 + 8));
            angle += std::f64::consts::PI * 2.0 / spread as f64;
            pos += 1;
            if pos == spread {
                circle += 1;
                pos = 0;
                spread += 2 * spread / (circle + 1);
                spread = spread.min(count - i);
                angle += r.next_double() * std::f64::consts::PI * 2.0;
            }
        }
        out
    }

    fn start_chunk(&self, s: &SetDef, rx: i32, rz: i32) -> (i32, i32) {
        let seed = (rx as i64)
            .wrapping_mul(341873128712)
            .wrapping_add((rz as i64).wrapping_mul(132897987541))
            .wrapping_add(self.seed)
            .wrapping_add(s.salt);
        let mut r = LegacyRand::new(seed);
        let n = s.spacing - s.separation;
        let (dx, dz) = if s.triangular {
            let a = r.next_int(n) + r.next_int(n);
            let b = r.next_int(n) + r.next_int(n);
            (a / 2, b / 2)
        } else {
            let a = r.next_int(n);
            (a, r.next_int(n))
        };
        (rx * s.spacing + dx, rz * s.spacing + dz)
    }

    fn freq_ok(&self, s: &SetDef, cx: i32, cz: i32) -> bool {
        if s.frequency >= 1.0 {
            return true;
        }
        let mut r = LegacyRand::new(0);
        let (x, z) = (cx as i64, cz as i64);
        match s.method {
            1 => {
                r.set_seed(((cx >> 4) ^ ((cz >> 4) << 4)) as i64 ^ self.seed);
                r.next_int(1);
                r.next_int((1.0 / s.frequency) as i32) == 0
            }
            2 => {
                r.set_seed(x.wrapping_mul(341873128712).wrapping_add(z.wrapping_mul(132897987541)).wrapping_add(self.seed).wrapping_add(10387320));
                r.next_float() < s.frequency
            }
            3 => {
                r.set_seed(self.seed);
                let (a, b) = (r.next_long(), r.next_long());
                r.set_seed(x.wrapping_mul(a) ^ z.wrapping_mul(b) ^ self.seed);
                r.next_double() < s.frequency as f64
            }
            _ => {
                r.set_seed(x.wrapping_mul(341873128712).wrapping_add(z.wrapping_mul(132897987541)).wrapping_add(self.seed).wrapping_add(s.salt));
                r.next_float() < s.frequency
            }
        }
    }

    /// Altitude a laquelle le jeu verifie le biome de depart.
    fn check_y(name: &str) -> i32 {
        match name.rsplit(':').next().unwrap_or(name) {
            "ancient_city" => -27,
            "trial_chambers" => -32,
            "bastion_remnant" => 33,
            _ => 64,
        }
    }

    fn biome_ok(&self, st: &str, b: &str) -> bool {
        self.tags.get(st).map(|t| t.iter().any(|x| x == b)).unwrap_or(false)
    }

    /// Structures plausibles dans le rectangle de blocs ; (nom, x, z) au centre du chunk de depart.
    /// `biome(x, y, z)` donne le biome en blocs (y >= 64 : surface). Les jeux tres denses
    /// (tresors, une structure par chunk possible) ne sont parcourus que si `dense`.
    pub fn find(&self, biome: &dyn Fn(i32, i32, i32) -> String, x0: i32, z0: i32, x1: i32, z1: i32, dense: bool) -> Vec<(String, i32, i32)> {
        let mut out = Vec::new();
        for s in &self.sets {
            if s.id.ends_with("mineshafts") || s.id.ends_with("nether_fossils") || (s.spacing <= 2 && !dense) {
                continue;
            }
            let (cx0, cz0, cx1, cz1) = (x0.div_euclid(16), z0.div_euclid(16), x1.div_euclid(16), z1.div_euclid(16));
            for rz in cz0.div_euclid(s.spacing)..=cz1.div_euclid(s.spacing) {
                for rx in cx0.div_euclid(s.spacing)..=cx1.div_euclid(s.spacing) {
                    let (cx, cz) = self.start_chunk(s, rx, rz);
                    let (bx, bz) = (cx * 16 + 8, cz * 16 + 8);
                    if bx < x0 || bx > x1 || bz < z0 || bz > z1 {
                        continue;
                    }
                    if !self.freq_ok(s, cx, cz) {
                        continue;
                    }
                    if let Some((other, cnt)) = &s.exclusion {
                        if let Some(o) = self.sets.iter().find(|o| o.id == *other) {
                            let mut blocked = false;
                            'ex: for rz2 in (cz - cnt).div_euclid(o.spacing)..=(cz + cnt).div_euclid(o.spacing) {
                                for rx2 in (cx - cnt).div_euclid(o.spacing)..=(cx + cnt).div_euclid(o.spacing) {
                                    let (ox, oz) = self.start_chunk(o, rx2, rz2);
                                    if (ox - cx).abs() <= *cnt && (oz - cz).abs() <= *cnt && self.freq_ok(o, ox, oz) {
                                        blocked = true;
                                        break 'ex;
                                    }
                                }
                            }
                            if blocked {
                                continue;
                            }
                        }
                    }
                    let test = |st: &str| {
                        let b = biome(bx, Self::check_y(st), bz);
                        self.biome_ok(st, b.rsplit(':').next().unwrap_or(&b))
                    };
                    if s.structures.len() == 1 {
                        if test(&s.structures[0]) {
                            out.push((s.structures[0].clone(), bx, bz));
                        }
                        continue;
                    }
                    // comme le jeu : tirage pondere, et si le biome ne convient pas on retire et on recommence
                    let mut r = LegacyRand::new(self.seed);
                    let (a, b) = (r.next_long(), r.next_long());
                    r.set_seed((cx as i64).wrapping_mul(a) ^ (cz as i64).wrapping_mul(b) ^ self.seed);
                    let mut left: Vec<usize> = (0..s.structures.len()).collect();
                    let mut total: i32 = s.weights.iter().sum();
                    while !left.is_empty() && total > 0 {
                        let mut j = r.next_int(total);
                        let mut k = 0;
                        for (n, &i) in left.iter().enumerate() {
                            j -= s.weights[i];
                            k = n;
                            if j < 0 {
                                break;
                            }
                        }
                        let i = left[k];
                        if test(&s.structures[i]) {
                            out.push((s.structures[i].clone(), bx, bz));
                            break;
                        }
                        left.remove(k);
                        total -= s.weights[i];
                    }
                }
            }
        }
        out
    }
}
