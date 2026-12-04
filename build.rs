// Assemble l'interface (ui.src.html + textures + icone) et pose l'icone sur l'exe Windows.
use std::{env, fs, path::Path};

fn b64(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len() * 4 / 3 + 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() { T[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    s
}

fn main() {
    for f in ["src/ui.src.html", "src/tex.js", "assets/icon.png", "assets/icon.ico"] {
        println!("cargo:rerun-if-changed={f}");
    }
    let html = fs::read_to_string("src/ui.src.html").unwrap()
        .replace("/*TEXBLOCK*/", &fs::read_to_string("src/tex.js").unwrap())
        .replace("/*ICON*/", &b64(&fs::read("assets/icon.png").unwrap()));
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("ui.html"), html).unwrap();

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("FileDescription", "Horizon Seed Map");
        res.set("ProductName", "Horizon Seed Map");
        res.compile().unwrap();
    }
}
