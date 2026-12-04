//! Lecture des mondes sauvegardes : seed, liste des mondes, chunks deja explores
//! (biome de surface et structures trouvees). Ne modifie jamais le monde.

use crate::nbt::*;
use flate2::read::{GzDecoder, ZlibDecoder};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

pub struct Save {
    pub name: String,
    pub path: PathBuf,
    pub seed: Option<i64>,
}

fn short(s: &str) -> String {
    s.rsplit(':').next().unwrap_or(s).to_string()
}

// ---------------------------------------------------------------- seed

/// Une seed tapee comme dans le jeu : un nombre, sinon le hashCode Java du texte.
pub fn parse_seed(s: &str) -> Option<i64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if let Ok(n) = s.parse::<i64>() {
        return Some(n);
    }
    let mut h: i32 = 0;
    for c in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(c as i32);
    }
    Some(h as i64)
}

pub fn read_seed(world: &Path) -> Option<i64> {
    let f = fs::read(world.join("data/minecraft/world_gen_settings.dat")).ok()?;
    let mut buf = Vec::new();
    GzDecoder::new(&f[..]).read_to_end(&mut buf).ok()?;
    let root = parse_nbt(&buf)?;
    let seed = root.get("data").and_then(|d| d.get("seed")).or_else(|| root.get("seed"))?;
    seed.int()
}

pub fn saves() -> Vec<Save> {
    let base = PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("horizon/saves");
    let mut out: Vec<(std::time::SystemTime, Save)> = fs::read_dir(base)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.join("level.dat").exists()).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .map(|p| {
            let t = fs::metadata(p.join("level.dat")).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            (t, Save { name, seed: read_seed(&p), path: p })
        })
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out.into_iter().map(|(_, s)| s).collect()
}

pub fn wg_dir() -> Option<PathBuf> {
    let base = PathBuf::from(std::env::var("APPDATA").ok()?).join("horizon/.horizon-cache/mod-content");
    let mut found: Vec<(std::time::SystemTime, PathBuf)> = fs::read_dir(base)
        .ok()?
        .flatten()
        .map(|e| e.path().join("worldgen"))
        .filter(|p| p.join("settings.json").exists())
        .map(|p| (fs::metadata(&p).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH), p))
        .collect();
    found.sort();
    found.pop().map(|(_, p)| p)
}

// ---------------------------------------------------------------- chunks explores

pub struct ChunkInfo {
    pub cx: i32,
    pub cz: i32,
    pub biome: String,
    pub structs: Vec<(String, i32, i32)>,
}

fn is_air(s: &str) -> bool {
    matches!(s, "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air")
}

fn chunk_info(root: &V) -> Option<ChunkInfo> {
    let status = root.get("Status")?.str().unwrap_or("");
    if !status.ends_with("full") {
        return None;
    }
    let cx = root.get("xPos")?.int()? as i32;
    let cz = root.get("zPos")?.int()? as i32;

    // biome en surface : section non vide la plus haute, colonne centrale, cellule du haut
    let mut biome = String::new();
    for sec in root.get("sections")?.list().iter().rev() {
        let pal = sec.get("block_states").and_then(|b| b.get("palette")).map(|p| p.list()).unwrap_or(&[]);
        let non_air = pal.iter().any(|e| e.str().or_else(|| e.get("Name").and_then(|n| n.str())).map(|n| !is_air(n)).unwrap_or(false));
        if !non_air {
            continue;
        }
        let bio = sec.get("biomes")?;
        let bp = bio.get("palette")?.list();
        let idx = if bp.len() <= 1 {
            0
        } else {
            let bits = (usize::BITS - (bp.len() - 1).leading_zeros()).max(1) as usize;
            let per = 64 / bits;
            let i = (3 * 4 + 2) * 4 + 2; // y=3, z=2, x=2
            match bio.get("data") {
                Some(V::Raw(r)) => {
                    let l = longs(r).nth(i / per)?;
                    ((l >> ((i % per) * bits)) & ((1u64 << bits) - 1)) as usize
                }
                _ => 0,
            }
        };
        biome = short(bp.get(idx)?.str()?);
        break;
    }
    if biome.is_empty() {
        return None;
    }

    let mut structs = Vec::new();
    if let Some(V::Comp(starts)) = root.get("structures").and_then(|s| s.get("starts")) {
        for (name, st) in starts {
            let id = st.get("id").and_then(|i| i.str()).unwrap_or("INVALID");
            if id == "INVALID" {
                continue;
            }
            let sx = st.get("ChunkX").and_then(|v| v.int()).unwrap_or(cx as i64) as i32;
            let sz = st.get("ChunkZ").and_then(|v| v.int()).unwrap_or(cz as i64) as i32;
            if sx == cx && sz == cz {
                structs.push((name.to_string(), sx * 16 + 8, sz * 16 + 8));
            }
        }
    }
    Some(ChunkInfo { cx, cz, biome, structs })
}

fn read_region(path: &Path) -> Vec<ChunkInfo> {
    let Ok(data) = fs::read(path) else { return vec![] };
    let mut out = Vec::new();
    if data.len() < 8192 {
        return out;
    }
    for i in 0..1024 {
        let off = ((data[i * 4] as usize) << 16 | (data[i * 4 + 1] as usize) << 8 | data[i * 4 + 2] as usize) * 4096;
        if off == 0 || off + 5 > data.len() {
            continue;
        }
        let len = u32::from_be_bytes(data[off..off + 4].try_into().unwrap()) as usize;
        let ct = data[off + 4];
        let Some(body) = data.get(off + 5..off + 4 + len) else { continue };
        let mut buf = Vec::new();
        let ok = match ct {
            1 => GzDecoder::new(body).read_to_end(&mut buf).is_ok(),
            2 => ZlibDecoder::new(body).read_to_end(&mut buf).is_ok(),
            3 => {
                buf = body.to_vec();
                true
            }
            _ => false,
        };
        if ok {
            if let Some(ci) = parse_nbt(&buf).as_ref().and_then(chunk_info) {
                out.push(ci);
            }
        }
    }
    out
}

/// Lit toutes les regions d'une dimension en parallele.
pub fn explored(dir: &Path, progress: &(dyn Fn(f32) + Sync)) -> Vec<ChunkInfo> {
    let files: Vec<PathBuf> = fs::read_dir(dir.join("region"))
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "mca")).collect())
        .unwrap_or_default();
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let results = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..threads() {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= files.len() {
                    break;
                }
                let infos = read_region(&files[i]);
                results.lock().unwrap().extend(infos);
                progress((done.fetch_add(1, Ordering::Relaxed) + 1) as f32 / files.len() as f32);
            });
        }
    });
    results.into_inner().unwrap()
}

pub fn threads() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4)
}

