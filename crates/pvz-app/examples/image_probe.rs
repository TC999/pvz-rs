//! Inspect a decoded image: size, alpha coverage, a few pixels.
//!
//!   cargo run -q -p pvz-app --example image_probe -- main.pak IMAGE_REANIM_SELECTORSCREEN_BG_CENTER

use std::path::Path;

use pvz_app::assets::AssetStore;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let pak = args.get(1).cloned().unwrap_or_else(|| "main.pak".into());
    let id = args
        .get(2)
        .cloned()
        .unwrap_or_else(|| "IMAGE_REANIM_SELECTORSCREEN_BG_CENTER".into());

    let mut store = AssetStore::open(Some(Path::new(&pak)));
    let Some(index) = store.ensure_resolved(&id) else {
        println!("{id}: not resolved");
        return;
    };
    let Some(tex) = store.texture(index) else {
        println!("{id}: no texture");
        return;
    };
    let total = (tex.width * tex.height) as usize;
    let mut opaque = 0;
    let mut transparent = 0;
    let (pixels, _) = tex.rgba.as_chunks::<4>();
    for px in pixels.iter() {
        if px[3] > 0 {
            opaque += 1;
        } else {
            transparent += 1;
        }
    }
    println!(
        "{id}: {}x{} opaque={} ({:.1}%) transparent={}",
        tex.width,
        tex.height,
        opaque,
        100.0 * opaque as f64 / total as f64,
        transparent
    );
    // a coarse alpha map so the visible region is obvious
    let cols = 24usize;
    let rows = 12usize;
    for ry in 0..rows {
        let mut line = String::new();
        for rx in 0..cols {
            let x = (rx * tex.width as usize / cols).min(tex.width as usize - 1);
            let y = (ry * tex.height as usize / rows).min(tex.height as usize - 1);
            let i = ((y as u32 * tex.width + x as u32) * 4) as usize;
            line.push(if tex.rgba[i + 3] > 8 { '#' } else { '.' });
        }
        println!("  {line}");
    }

    // sample the middle row
    let y = tex.height / 2;
    let mut row = String::new();
    for x in (0..tex.width).step_by((tex.width / 12).max(1) as usize) {
        let i = ((y * tex.width + x) * 4) as usize;
        row.push_str(&format!(
            "({},{},{},{},a{}) ",
            x,
            tex.rgba[i],
            tex.rgba[i + 1],
            tex.rgba[i + 2],
            tex.rgba[i + 3]
        ));
    }
    println!("  row {y}: {row}");
}
