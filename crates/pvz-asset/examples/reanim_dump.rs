//! Dump the first lines of a .reanim file from main.pak.
//!   cargo run -p pvz-asset --example reanim_dump -- main.pak reanim/SunFlower.reanim
use pvz_asset::PakInterface;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let pak_path = args.get(1).cloned().unwrap_or_else(|| "main.pak".into());
    let entry = args
        .get(2)
        .cloned()
        .unwrap_or_else(|| "reanim/SunFlower.reanim".into());
    let mut pi = PakInterface::new();
    pi.add_pak_file(&pak_path).expect("pak");
    let bytes = pi.read(&entry).expect("entry");
    let text = String::from_utf8_lossy(&bytes);
    let limit: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(40);
    for line in text.lines().take(limit) {
        println!("{}", line);
    }
    println!(
        "-- total {} bytes, {} lines",
        bytes.len(),
        text.lines().count()
    );
}
