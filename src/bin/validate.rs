//! Compare les biomes calcules par notre replique du worldgen avec ceux stockes dans les chunks reels.
//! Usage : validate [monde] [dossier_worldgen] [nb_chunks]

use flate2::read::{GzDecoder, ZlibDecoder};
use horizon_seed_map::nbt::*;
use horizon_seed_map::structures::Structures;
use horizon_seed_map::worldgen::Climate;
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::PathBuf;

struct Cell {
    qx: i32,
    qy: i32,
    qz: i32,
    biome: String,
}

fn short(s: &str) -> &str {
    s.rsplit(':').next().unwrap_or(s)
}

fn chunk_cells(root: &V) -> Option<(i32, i32, Vec<Cell>)> {
    let cx = root.get("xPos")?.int()? as i32;
    let cz = root.get("zPos")?.int()? as i32;
    if !root.get("Status")?.str().unwrap_or("").ends_with("full") {
        return None;
    }
    let mut out = Vec::new();
    for sec in root.get("sections")?.list() {
        let y = sec.get("Y")?.int()? as i32;
        let bio = sec.get("biomes")?;
        let bp = bio.get("palette")?.list();
        let bits = if bp.len() <= 1 { 0 } else { ((usize::BITS - (bp.len() - 1).leading_zeros()) as usize).max(1) };
        let data: Vec<u64> = match bio.get("data") {
            Some(V::Raw(r)) => longs(r).collect(),
            _ => vec![],
        };
        for i in 0..64usize {
            let idx = if bits == 0 || data.is_empty() {
                0
            } else {
                let per = 64 / bits;
                ((data[i / per] >> ((i % per) * bits)) & ((1u64 << bits) - 1)) as usize
            };
            let Some(name) = bp.get(idx).and_then(|b| b.str()) else { continue };
            let (qx, qz, qy) = ((i % 4) as i32, ((i / 4) % 4) as i32, (i / 16) as i32);
            out.push(Cell { qx: cx * 4 + qx, qy: y * 4 + qy, qz: cz * 4 + qz, biome: name.to_string() });
        }
    }
    Some((cx, cz, out))
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let world = PathBuf::from(a.get(1).expect("usage : validate <dossier du monde> [worldgen] [chunks] [struct]"));
    let wg = a.get(2).filter(|s| !s.is_empty()).map(PathBuf::from).or_else(horizon_seed_map::scan::wg_dir).expect("worldgen introuvable");
    let want: usize = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(40);
    let seed = horizon_seed_map::scan::read_seed(&world).expect("seed du monde illisible");

    // collecte d'un echantillon de chunks
    let dimv = std::env::var("DIM").unwrap_or("overworld".into());
    let dir = world.join(format!("dimensions/minecraft/{}/region", if dimv == "nether" { "the_nether" } else { "overworld" }));
    let mut files: Vec<PathBuf> = fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().map(|e| e == "mca").unwrap_or(false)).collect();
    files.sort();
    let mut chunks: Vec<(i32, i32, Vec<Cell>)> = Vec::new();
    let step = (files.len() / 12).max(1);
    'outer: for f in files.iter().step_by(step) {
        let Ok(data) = fs::read(f) else { continue };
        if data.len() < 8192 {
            continue;
        }
        let mut taken = 0;
        for i in (0..1024).step_by(37) {
            let off = ((data[i * 4] as usize) << 16 | (data[i * 4 + 1] as usize) << 8 | data[i * 4 + 2] as usize) * 4096;
            if off == 0 || off + 5 > data.len() {
                continue;
            }
            let len = u32::from_be_bytes(data[off..off + 4].try_into().unwrap()) as usize;
            let Some(body) = data.get(off + 5..off + 4 + len) else { continue };
            let mut buf = Vec::new();
            let ok = match data[off + 4] {
                1 => GzDecoder::new(body).read_to_end(&mut buf).is_ok(),
                2 => ZlibDecoder::new(body).read_to_end(&mut buf).is_ok(),
                3 => {
                    buf = body.to_vec();
                    true
                }
                _ => false,
            };
            if !ok {
                continue;
            }
            if let Some(root) = parse_nbt(&buf) {
                if let Some(c) = chunk_cells(&root) {
                    chunks.push(c);
                    taken += 1;
                    if chunks.len() >= want {
                        break 'outer;
                    }
                    if taken >= 4 {
                        break;
                    }
                }
            }
        }
    }
    println!("{} chunks echantillonnes, seed {seed}", chunks.len());

    if a.get(4).map(|s| s == "struct").unwrap_or(false) {
        check_structs(&world, &wg, seed);
        return;
    }
    if std::env::var("DIM").is_ok() {
        let cl = Climate::new(&wg, seed, std::env::var("MODE").ok().and_then(|m| m.parse().ok()).unwrap_or(0u32), &dimv);
        let mut agg: BTreeMap<String, (f64, f64, f64, f64, usize)> = BTreeMap::new();
        for (_, _, cells) in &chunks {
            for c in cells.iter().filter(|c| c.qy % 8 == 0) {
                let p = cl.params(c.qx * 4, c.qy * 4, c.qz * 4);
                let e = agg.entry(short(&c.biome).to_string()).or_default();
                e.0 += p[0]; e.1 += p[1]; e.2 = e.2.min(p[0]); e.3 = e.3.max(p[0]); e.4 += 1;
            }
        }
        for (k, v) in &agg { println!("{k}: n={} meanT={:.3} meanH={:.3} minT={:.3} maxT={:.3}", v.4, v.0 / v.4 as f64, v.1 / v.4 as f64, v.2, v.3); }
    }
    for mode in [std::env::var("MODE").ok().and_then(|m| m.parse().ok()).unwrap_or(0u32)] {
        let cl = Climate::new(&wg, seed, mode, &dimv);
        let (mut ok, mut tot) = (0usize, 0usize);
        let mut by: BTreeMap<i32, (usize, usize)> = BTreeMap::new();
        let mut confus: BTreeMap<(String, String), usize> = BTreeMap::new();
        for (_, _, cells) in &chunks {
            for c in cells {
                let mine = cl.biome_at_quart(c.qx, c.qy, c.qz);
                let hit = short(mine) == short(&c.biome);
                tot += 1;
                let band = (c.qy * 4).div_euclid(64) * 64;
                let e = by.entry(band).or_default();
                e.1 += 1;
                if hit {
                    ok += 1;
                    e.0 += 1;
                } else {
                    *confus.entry((short(&c.biome).to_string(), short(mine).to_string())).or_default() += 1;
                }
            }
        }
        println!("\n=== mode {mode} : {:.2}% ({ok}/{tot})", 100.0 * ok as f64 / tot.max(1) as f64);
        for (b, (o, t)) in &by {
            println!("  Y {:>4}..{:>4} : {:.1}% ({o}/{t})", b, b + 63, 100.0 * *o as f64 / (*t).max(1) as f64);
        }
        let mut v: Vec<_> = confus.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1));
        for ((real, mine), n) in v.iter().take(6) {
            println!("  reel {real} <- calcule {mine} : {n}");
        }
    }
}

/// Compare les structures predites avec les vraies dans une zone autour de l'origine.
fn check_structs(world: &PathBuf, wg: &PathBuf, seed: i64) {
    let cl = Climate::new(wg, seed, 0, "overworld");
    let st = Structures::new(wg, seed);
    let mut real: std::collections::BTreeSet<(String, i32, i32)> = Default::default();
    let mut seen: std::collections::BTreeSet<(i32, i32)> = Default::default();
    for rz in -3..=2i32 {
        for rx in -3..=2i32 {
            let f = world.join(format!("dimensions/minecraft/overworld/region/r.{rx}.{rz}.mca"));
            let Ok(data) = fs::read(&f) else { continue };
            if data.len() < 8192 { continue; }
            for i in 0..1024 {
                let off = ((data[i * 4] as usize) << 16 | (data[i * 4 + 1] as usize) << 8 | data[i * 4 + 2] as usize) * 4096;
                if off == 0 || off + 5 > data.len() { continue; }
                let len = u32::from_be_bytes(data[off..off + 4].try_into().unwrap()) as usize;
                let Some(body) = data.get(off + 5..off + 4 + len) else { continue };
                let mut buf = Vec::new();
                if data[off + 4] != 2 || ZlibDecoder::new(body).read_to_end(&mut buf).is_err() { continue; }
                let Some(root) = parse_nbt(&buf) else { continue };
                if !root.get("Status").and_then(|s| s.str()).unwrap_or("").ends_with("full") { continue; }
                let cx = root.get("xPos").and_then(|v| v.int()).unwrap_or(0) as i32;
                let cz = root.get("zPos").and_then(|v| v.int()).unwrap_or(0) as i32;
                seen.insert((cx, cz));
                if let Some(V::Comp(starts)) = root.get("structures").and_then(|s| s.get("starts")) {
                    for (name, s) in starts {
                        if s.get("id").and_then(|i| i.str()).unwrap_or("INVALID") == "INVALID" { continue; }
                        let sx = s.get("ChunkX").and_then(|v| v.int()).unwrap_or(cx as i64) as i32;
                        let sz = s.get("ChunkZ").and_then(|v| v.int()).unwrap_or(cz as i64) as i32;
                        if sx == cx && sz == cz { real.insert((name.to_string(), sx * 16 + 8, sz * 16 + 8)); }
                    }
                }
            }
        }
    }
    println!("reels strongholds: {:?}", real.iter().filter(|(n,_,_)| n.contains("stronghold")).collect::<Vec<_>>());
    println!("predits (8 premiers): {:?}", &st.strongholds()[..8]);
    let biome = |x: i32, y: i32, z: i32| -> String { if y >= 64 { cl.biome_surface(x, z).to_string() } else { cl.biome_at_quart(x >> 2, y >> 2, z >> 2).to_string() } };
    let pred = st.find(&biome, -3 * 512, -3 * 512, 3 * 512 - 1, 3 * 512 - 1, false);
    let pset: std::collections::BTreeSet<(String, i32, i32)> = pred.into_iter().filter(|(_, x, z)| seen.contains(&(x.div_euclid(16), z.div_euclid(16)))).collect();
    let pos_real: std::collections::BTreeSet<(i32, i32)> = real.iter().map(|(_, x, z)| (*x, *z)).collect();
    let pos_pred: std::collections::BTreeSet<(i32, i32)> = pset.iter().map(|(_, x, z)| (*x, *z)).collect();
    let hit = pos_real.intersection(&pos_pred).count();
    println!("chunks charges : {}", seen.len());
    println!("reelles : {}  predites (zone chargee) : {}  communes : {}", pos_real.len(), pos_pred.len(), hit);
    let mut miss: BTreeMap<String, usize> = BTreeMap::new();
    for (n, x, z) in &real { if !pos_pred.contains(&(*x, *z)) && !n.contains("stronghold") { *miss.entry(n.clone()).or_default() += 1; } }
    println!("reelles ratees : {:?}", miss);
    let mut extra: BTreeMap<String, usize> = BTreeMap::new();
    for (n, x, z) in &pset { if !pos_real.contains(&(*x, *z)) { *extra.entry(n.clone()).or_default() += 1; } }
    println!("predites en trop : {:?}", extra);
}
