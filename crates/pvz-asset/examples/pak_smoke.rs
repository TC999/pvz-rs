//! M0 smoke test: load the user's real main.pak, list a few entries,
//! decode the first known image. Run with:
//!   cargo run -p pvz-asset --example pak_smoke -- path/to/main.pak

use pvz_asset::PakInterface;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let pak_path = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| "main.pak".to_string());
    let mut pi = PakInterface::new();
    if let Err(e) = pi.add_pak_file(&pak_path) {
        eprintln!("FAILED to load pak: {e}");
        std::process::exit(1);
    }
    let total = pi.records().count();
    println!("OK: pak loaded, {total} entries");
    // spot-check a few well-known entries
    let probe = [
        "images/reanim/zombie_charred.png",
        "images/interface/boot_screen.png",
        "images/seedbank.png",
        "images/background1.jpg",
        "sounds/evillaugh.ogg",
        "properties/lawnstrings.txt",
    ];
    let mut hit = 0usize;
    for p in probe {
        if let Some(bytes) = pi.read(p) {
            hit += 1;
            println!("  hit: {p} ({} bytes)", bytes.len());
        }
    }
    println!("probe hits: {hit}");
    // decode check: seedbank.png must parse as a real image
    if let Some(bytes) = pi.read("images/seedbank.png") {
        match image::load_from_memory(&bytes) {
            Ok(img) => println!(
                "decode OK: images/seedbank.png -> {}x{}",
                img.width(),
                img.height()
            ),
            Err(e) => {
                eprintln!("FAILED to decode seedbank.png: {e}");
                std::process::exit(1);
            }
        }
    }
    if total == 0 {
        eprintln!("FAILED: no entries parsed");
        std::process::exit(1);
    }
    println!("SMOKE PASS");
}
