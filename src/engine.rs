//! Moteur de carte pour une seed : biomes des trois dimensions calcules a la demande
//! (tuiles a plusieurs niveaux de zoom), releve autour d'un point, structures par zone.

use crate::end::End;
use crate::scan;
use crate::structures::Structures;
use crate::worldgen::{load_map, Climate};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// Cellules par cote d'une tuile (on calcule une bordure d'une cellule en plus).
pub const TILE: i32 = 64;
/// Releve autour d'un point : pas et rayon en blocs.
pub const SURVEY_STEP: i32 = 64;
pub const SURVEY_R: i32 = 12288;
/// Cote d'une zone de structures, en blocs.
pub const STRUCT_TILE: i32 = 2048;

const DIMS: [(&str, &str, &str); 3] = [("overworld", "Overworld", "overworld"), ("nether", "Nether", "the_nether"), ("end", "End", "the_end")];

pub struct Engine {
    pub seed: i64,
    pub gen: u32,
    ow: Climate,
    nether: Climate,
    end: End,
    st: Structures,
    index: HashMap<String, u8>,
    pub info: String,
}

fn short(s: &str) -> &str {
    s.rsplit(':').next().unwrap_or(s)
}

impl Engine {
    pub fn new(wg: &Path, seed: i64, world: Option<&Path>, gen: u32, progress: &(dyn Fn(f32, &str) + Sync)) -> Self {
        progress(0.0, "Préparation du générateur");
        let ow = Climate::new(wg, seed, 0, "overworld");
        let nether = Climate::new(wg, seed, 0, "nether");
        let end = End::new(seed);
        let st = Structures::new(wg, seed);

        let mut palette: Vec<String> = load_map(&wg.join("biomes.json")).keys().map(|k| short(k).to_string()).collect();
        palette.sort();
        let mut index: HashMap<String, u8> = palette.iter().enumerate().map(|(i, b)| (b.clone(), i as u8)).collect();

        let world = world.filter(|w| scan::read_seed(w) == Some(seed));
        let mut dims = Vec::new();
        for (n, (key, name, dir)) in DIMS.iter().enumerate() {
            let mut chunks = Vec::new();
            let mut real: Vec<(String, i32, i32)> = Vec::new();
            if let Some(w) = world {
                let p = w.join("dimensions/minecraft").join(dir);
                if p.join("region").exists() {
                    let label = format!("Lecture des zones explorées · {name}");
                    let infos = scan::explored(&p, &|f| progress((n as f32 + f) / 3.0 * 0.95, &label));
                    for ci in infos {
                        let id = match index.get(&ci.biome) {
                            Some(&i) => i,
                            None => {
                                palette.push(ci.biome.clone());
                                let i = (palette.len() - 1).min(254) as u8;
                                index.insert(ci.biome.clone(), i);
                                i
                            }
                        };
                        chunks.push(json!([ci.cx, ci.cz, id]));
                        real.extend(ci.structs.into_iter().map(|(s, x, z)| (short(&s).to_string(), x, z)));
                    }
                }
            }
            real.sort();
            real.dedup();
            let strongholds: Vec<Value> = if n == 0 { st.strongholds().into_iter().map(|(x, z)| json!([x, z])).collect() } else { vec![] };
            dims.push(json!({
                "key": key, "name": name,
                "layers": if n == 0 { vec!["Surface", "Grottes"] } else { vec![] },
                "chunks": chunks,
                "real": real.iter().map(|(s, x, z)| json!([s, x, z])).collect::<Vec<_>>(),
                "strongholds": strongholds,
            }));
        }
        progress(1.0, "Terminé");
        let info = json!({
            "gen": gen, "seed": seed.to_string(),
            "world": world.and_then(|w| w.file_name()).map(|n| n.to_string_lossy().to_string()),
            "threads": scan::threads(),
            "biomes": palette,
            "tile": TILE, "survey": {"step": SURVEY_STEP, "r": SURVEY_R}, "structTile": STRUCT_TILE,
            "dims": dims,
        })
        .to_string();
        Engine { seed, gen, ow, nether, end, st, index, info }
    }

    fn id(&self, b: &str) -> u8 {
        *self.index.get(short(b)).unwrap_or(&255)
    }

    /// Biome en blocs. Overworld : couche 0 = surface, 1 = grottes (Y -16).
    pub fn biome(&self, dim: usize, layer: usize, x: i32, z: i32) -> &str {
        match dim {
            0 if layer == 0 => self.ow.biome_surface(x, z),
            0 => self.ow.biome_at_quart(x >> 2, -4, z >> 2),
            1 => self.nether.biome_at_quart(x >> 2, 16, z >> 2),
            _ => self.end.biome(x, z),
        }
    }

    /// Tuile de (TILE+2)^2 octets : cellules de `4 << lod` blocs, bordure d'une cellule incluse.
    pub fn tile(&self, dim: usize, layer: usize, lod: u32, tx: i32, tz: i32) -> Vec<u8> {
        let cell = 4i64 << lod.min(12);
        let n = TILE + 2;
        let ox = tx as i64 * TILE as i64 * cell - cell + cell / 2;
        let oz = tz as i64 * TILE as i64 * cell - cell + cell / 2;
        let mut out = Vec::with_capacity((n * n) as usize);
        let mut memo: HashMap<(i32, i32), u8> = HashMap::new();
        for j in 0..n as i64 {
            for i in 0..n as i64 {
                let (x, z) = ((ox + i * cell).clamp(-30_000_000, 30_000_000) as i32, (oz + j * cell).clamp(-30_000_000, 30_000_000) as i32);
                let id = if dim == 2 && cell < 16 {
                    *memo.entry((x >> 4, z >> 4)).or_insert_with(|| self.id(self.end.biome(x, z)))
                } else {
                    self.id(self.biome(dim, layer, x, z))
                };
                out.push(id);
            }
        }
        out
    }

    /// Releve centre sur (cx, cz) : grille de (2R/STEP)^2 cellules, calculee sur tous les coeurs.
    pub fn survey(&self, dim: usize, layer: usize, cx: i32, cz: i32) -> Vec<u8> {
        let n = (2 * SURVEY_R / SURVEY_STEP) as usize;
        let (x0, z0) = (cx - SURVEY_R + SURVEY_STEP / 2, cz - SURVEY_R + SURVEY_STEP / 2);
        let rows: Vec<Mutex<Vec<u8>>> = (0..n).map(|_| Mutex::new(Vec::new())).collect();
        let next = AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..scan::threads() {
                s.spawn(|| loop {
                    let j = next.fetch_add(1, Ordering::Relaxed);
                    if j >= n {
                        break;
                    }
                    let z = z0 + j as i32 * SURVEY_STEP;
                    *rows[j].lock().unwrap() = (0..n as i32).map(|i| self.id(self.biome(dim, layer, x0 + i * SURVEY_STEP, z))).collect();
                });
            }
        });
        rows.into_iter().flat_map(|r| r.into_inner().unwrap()).collect()
    }

    /// Structures predites dans une zone de STRUCT_TILE blocs : JSON [[nom, x, z], ...].
    pub fn structs(&self, dim: usize, tx: i32, tz: i32) -> String {
        let (x0, z0) = (tx * STRUCT_TILE, tz * STRUCT_TILE);
        let biome = |x: i32, y: i32, z: i32| -> String {
            match dim {
                0 if y >= 64 => self.ow.biome_surface(x, z).to_string(),
                0 => self.ow.biome_at_quart(x >> 2, y >> 2, z >> 2).to_string(),
                1 => self.nether.biome_at_quart(x >> 2, y >> 2, z >> 2).to_string(),
                // cites de l'End : seulement sur les hautes terres (le jeu exige un sol assez haut)
                _ => match self.end.biome(x, z) {
                    "end_midlands" => "end_barrens".to_string(),
                    b => b.to_string(),
                },
            }
        };
        let list = self.st.find(&biome, x0, z0, x0 + STRUCT_TILE - 1, z0 + STRUCT_TILE - 1, true);
        Value::Array(list.into_iter().map(|(s, x, z)| json!([short(&s), x, z])).collect()).to_string()
    }
}
