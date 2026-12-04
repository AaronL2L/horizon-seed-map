//! Horizon Seed Map : fenetre qui affiche la carte des biomes et structures d'une seed.
//! L'interface (ui.html) parle au programme par IPC et lit les tuiles via le protocole app://,
//! calculees a la demande sur un groupe de threads.

#![windows_subsystem = "windows"]

use horizon_seed_map::engine::Engine;
use horizon_seed_map::scan;
use serde_json::{json, Value};
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{Icon, WindowBuilder};
use wry::http::{header, Request, Response};
use wry::{WebContext, WebViewBuilder};

const UI: &str = include_str!(concat!(env!("OUT_DIR"), "/ui.html"));
const ICON: &[u8] = include_bytes!("../assets/icon-256.rgba");

type Resp = Response<Cow<'static, [u8]>>;

fn respond(mime: &str, body: Vec<u8>) -> Resp {
    Response::builder()
        .header(header::CONTENT_TYPE, mime)
        .header(header::CACHE_CONTROL, "no-store")
        .body(Cow::Owned(body))
        .unwrap()
}

fn not_found() -> Resp {
    Response::builder().status(404).body(Cow::Borrowed(&[][..])).unwrap()
}

fn saves_json() -> Vec<u8> {
    let list: Vec<Value> = scan::saves()
        .into_iter()
        .map(|s| json!({"name": s.name, "path": s.path.to_string_lossy(), "seed": s.seed.map(|v| v.to_string())}))
        .collect();
    json!({"saves": list, "worldgen": scan::wg_dir().is_some()}).to_string().into_bytes()
}

/// Textures du jeu, lues dans le cache d'Horizon de l'utilisateur (rien n'est embarque dans l'exe).
fn texture(rel: &str) -> Option<Vec<u8>> {
    if rel.contains("..") || !rel.ends_with(".png") {
        return None;
    }
    let base = PathBuf::from(std::env::var("APPDATA").ok()?).join("horizon/.horizon-cache/resourcepacks");
    std::fs::read_dir(base).ok()?.flatten().find_map(|e| std::fs::read(e.path().join("assets/minecraft/textures").join(rel)).ok())
}

/// La copie de l'exe (raccourci du bureau) se remplace par la derniere compilation si elle est plus recente.
/// Renvoie vrai si une nouvelle version vient d'etre lancee.
fn refresh_copy() -> bool {
    let Ok(me) = std::env::current_exe() else { return false };
    let old = me.with_extension("old");
    let _ = std::fs::remove_file(&old);
    let Some(dir) = me.parent() else { return false };
    let built = dir.join("target/release/horizon-seed-map.exe");
    let mtime = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    match (mtime(&built), mtime(&me)) {
        (Some(b), Some(m)) if b > m => {}
        _ => return false,
    }
    if std::fs::rename(&me, &old).is_err() {
        return false;
    }
    if std::fs::copy(&built, &me).is_err() {
        let _ = std::fs::rename(&old, &me);
        return false;
    }
    std::process::Command::new(&me).args(std::env::args_os().skip(1)).spawn().is_ok()
}

// ---------------------------------------------------------------- mise a jour depuis GitHub
// curl.exe est fourni avec Windows 10 et 11 : pas de client HTTP a embarquer.

const REPO: &str = "AaronL2L/horizon-seed-map";

fn version() -> &'static str {
    option_env!("HSM_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}

fn curl() -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let mut c = std::process::Command::new(PathBuf::from(root).join("System32\\curl.exe"));
    c.creation_flags(0x0800_0000); // pas de console
    c.args(["-sSfL", "--max-time", "300", "-H", "User-Agent: horizon-seed-map"]);
    c
}

fn vnums(v: &str) -> Vec<u64> {
    v.trim_start_matches('v').split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

/// Derniere release plus recente que cet exe : (version, lien de l'exe).
fn check_update() -> Option<(String, String)> {
    let me = std::env::current_exe().ok()?;
    if option_env!("HSM_VERSION").is_none() && me.components().any(|c| c.as_os_str() == "target") {
        return None; // build de developpement
    }
    let out = curl().arg(format!("https://api.github.com/repos/{REPO}/releases/latest")).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let v: Value = serde_json::from_slice(&out.stdout).ok()?;
    let tag = v["tag_name"].as_str()?;
    if vnums(tag) <= vnums(version()) {
        return None;
    }
    let exe = v["assets"].as_array()?.iter().find(|a| a["name"].as_str().is_some_and(|n| n.ends_with(".exe")))?;
    Some((tag.trim_start_matches('v').to_string(), exe["browser_download_url"].as_str()?.to_string()))
}

/// Telecharge la nouvelle version a cote de l'exe, prend sa place et la lance.
fn install_update(url: &str) -> Result<(), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let new = me.with_extension("new");
    let ok = curl().arg("-o").arg(&new).arg(url).status().map(|s| s.success()).unwrap_or(false);
    let data = std::fs::read(&new).unwrap_or_default();
    if !ok || data.len() < 500_000 || !data.starts_with(b"MZ") {
        let _ = std::fs::remove_file(&new);
        return Err("Téléchargement impossible. Vérifie ta connexion et réessaie.".into());
    }
    let old = me.with_extension("old");
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&me, &old).map_err(|_| "Impossible de remplacer l'application (dossier protégé ?).".to_string())?;
    if std::fs::rename(&new, &me).is_err() {
        let _ = std::fs::rename(&old, &me);
        return Err("Impossible de remplacer l'application.".into());
    }
    std::process::Command::new(&me).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// Groupe de threads pour les calculs de tuiles.
struct Pool(Mutex<mpsc::Sender<Box<dyn FnOnce() + Send>>>);
impl Pool {
    fn new(n: usize) -> Self {
        let (tx, rx) = mpsc::channel::<Box<dyn FnOnce() + Send>>();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..n {
            let rx = rx.clone();
            std::thread::spawn(move || loop {
                let job = rx.lock().unwrap().recv();
                match job {
                    Ok(f) => f(),
                    Err(_) => break,
                }
            });
        }
        Pool(Mutex::new(tx))
    }
    fn run(&self, f: impl FnOnce() + Send + 'static) {
        let _ = self.0.lock().unwrap().send(Box::new(f));
    }
}

fn nums(parts: &[&str]) -> Option<Vec<i64>> {
    parts.iter().map(|p| p.parse().ok()).collect()
}

/// Repond aux requetes /tile, /survey et /structs pour le moteur courant.
fn compute(engine: &Engine, path: &str) -> Option<Resp> {
    let p: Vec<&str> = path.trim_matches('/').split('/').collect();
    let v = nums(&p[1..])?;
    if v.first().copied()? != engine.gen as i64 {
        return None;
    }
    match (p[0], v.len()) {
        ("tile", 6) => Some(respond("application/octet-stream", engine.tile(v[1] as usize, v[2] as usize, v[3] as u32, v[4] as i32, v[5] as i32))),
        ("survey", 5) => Some(respond("application/octet-stream", engine.survey(v[1] as usize, v[2] as usize, v[3] as i32, v[4] as i32))),
        ("structs", 4) => Some(respond("application/json", engine.structs(v[1] as usize, v[2] as i32, v[3] as i32).into_bytes())),
        _ => None,
    }
}

fn main() {
    if refresh_copy() {
        return;
    }
    let event_loop = EventLoopBuilder::<String>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let window = WindowBuilder::new()
        .with_title("Horizon Seed Map")
        .with_inner_size(LogicalSize::new(1440.0, 900.0))
        .with_min_inner_size(LogicalSize::new(900.0, 600.0))
        .with_window_icon(Icon::from_rgba(ICON.to_vec(), 256, 256).ok())
        .build(&event_loop)
        .expect("fenetre");

    let engine: Arc<RwLock<Option<Arc<Engine>>>> = Arc::new(RwLock::new(None));
    let gen = Arc::new(AtomicU32::new(0));
    let busy = Arc::new(Mutex::new(false));
    let pool = Arc::new(Pool::new(scan::threads()));

    let data_dir = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("HorizonSeedMap");
    let mut ctx = WebContext::new(Some(data_dir));

    let served = engine.clone();
    let upd_url: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let upd_found = upd_url.clone();
    let webview = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_asynchronous_custom_protocol("app".into(), move |_id, req: Request<Vec<u8>>, responder| {
            let path = req.uri().path().to_string();
            match path.as_str() {
                "/" => responder.respond(respond("text/html; charset=utf-8", UI.as_bytes().to_vec())),
                "/saves.json" => responder.respond(respond("application/json", saves_json())),
                "/update.json" => {
                    let found = upd_found.clone();
                    std::thread::spawn(move || {
                        let body = match check_update() {
                            Some((v, url)) => {
                                *found.lock().unwrap() = Some(url);
                                json!({"current": version(), "version": v})
                            }
                            None => json!({"current": version()}),
                        };
                        responder.respond(respond("application/json", body.to_string().into_bytes()));
                    });
                }
                "/info.json" => {
                    let e = served.read().unwrap().clone();
                    responder.respond(match e {
                        Some(e) => respond("application/json", e.info.clone().into_bytes()),
                        None => not_found(),
                    })
                }
                p if p.starts_with("/tex/") => responder.respond(match texture(&p[5..]) {
                    Some(b) => respond("image/png", b),
                    None => not_found(),
                }),
                _ => {
                    let e = served.read().unwrap().clone();
                    match e {
                        Some(e) => pool.run(move || responder.respond(compute(&e, &path).unwrap_or_else(not_found))),
                        None => responder.respond(not_found()),
                    }
                }
            }
        })
        .with_ipc_handler(move |req: Request<String>| {
            let Ok(msg) = serde_json::from_str::<Value>(req.body()) else { return };
            if msg["cmd"] == "update" {
                let (proxy, url) = (proxy.clone(), upd_url.lock().unwrap().clone());
                std::thread::spawn(move || match url.ok_or_else(|| "Aucune mise à jour trouvée.".to_string()).and_then(|u| install_update(&u)) {
                    Ok(()) => std::process::exit(0),
                    Err(m) => {
                        let _ = proxy.send_event(format!("app.updateFail({})", json!(m)));
                    }
                });
                return;
            }
            if msg["cmd"] != "generate" {
                return;
            }
            {
                let mut b = busy.lock().unwrap();
                if *b {
                    return;
                }
                *b = true;
            }
            let seed_txt = msg["seed"].as_str().unwrap_or("").to_string();
            let world = msg["world"].as_str().filter(|s| !s.is_empty()).map(PathBuf::from);
            let (proxy, engine, busy, gen) = (proxy.clone(), engine.clone(), busy.clone(), gen.clone());
            std::thread::spawn(move || {
                let send = |js: String| {
                    let _ = proxy.send_event(js);
                };
                match (scan::parse_seed(&seed_txt), scan::wg_dir()) {
                    (None, _) => send(format!("app.fail({})", json!("Entre une seed ou choisis un monde."))),
                    (_, None) => send(format!("app.fail({})", json!("Données de génération d'Horizon introuvables. Lance le jeu une fois puis réessaie."))),
                    (Some(seed), Some(wg)) => {
                        let last = Mutex::new(Instant::now() - Duration::from_secs(1));
                        let g = gen.fetch_add(1, Ordering::SeqCst) + 1;
                        let e = Engine::new(&wg, seed, world.as_deref(), g, &|f, label| {
                            let mut l = last.lock().unwrap();
                            if l.elapsed() >= Duration::from_millis(50) || f >= 1.0 {
                                *l = Instant::now();
                                send(format!("app.progress({f},{})", json!(label)));
                            }
                        });
                        *engine.write().unwrap() = Some(Arc::new(e));
                        send("app.ready()".into());
                    }
                }
                *busy.lock().unwrap() = false;
            });
        })
        .with_url("http://app.localhost/")
        .with_background_color((18, 19, 20, 255))
        .with_devtools(cfg!(debug_assertions))
        .build(&window)
        .expect("webview");

    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(js) => {
                let _ = webview.evaluate_script(&js);
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => *flow = ControlFlow::Exit,
            _ => {}
        }
    });
}
