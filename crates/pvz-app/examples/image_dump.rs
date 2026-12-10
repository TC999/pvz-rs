//! Dump one decoded image id to a PNG for inspection.
//!
//!   cargo run -q -p pvz-app --example image_dump -- main.pak IMAGE_SEEDS target/images/seeds.png
//!
//! The decoded pixels (including any alphagrid companion) are written as-is,
//! so the picture is exactly the texture the renderer uploads.
use std::path::Path;

use pvz_app::assets::AssetStore;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let pak = args.get(1).cloned().unwrap_or_else(|| "main.pak".into());
    let id = args.get(2).cloned().unwrap_or_else(|| "IMAGE_SEEDS".into());
    let out = args
        .get(3)
        .cloned()
        .unwrap_or_else(|| "target/IMAGE.png".into());

    let mut store = AssetStore::open(Some(Path::new(&pak)));
    let Some(index) = store.ensure_resolved(&id) else {
        println!("{id}: not resolved");
        return;
    };
    let Some(tex) = store.texture(index) else {
        println!("{id}: no texture");
        return;
    };
    let img =
        image::RgbaImage::from_raw(tex.width, tex.height, tex.rgba.clone()).expect("buffer size");
    let path = Path::new(&out);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    img.save(path).expect("write png");
    println!("{id}: {}x{} -> {out}", tex.width, tex.height);
}
